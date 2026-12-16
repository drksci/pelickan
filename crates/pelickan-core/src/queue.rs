//! The stored download queue: one SQLite file in the data folder, so a
//! stopped run can be resumed without planning it again. The queue holds
//! what to get and how each file ended; the bytes themselves are resumed
//! from `.part` files by [`crate::fetch`].

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};

/// Where a job stands. Interrupted jobs stay `Queued`, which is what makes
/// a resume work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Queued,
    Done,
    Failed,
    /// The portal wants a person to clear a check first.
    NeedsPerson,
    /// The file is on a host the site does not allow yet.
    BlockedHost,
}

impl JobState {
    pub fn as_str(self) -> &'static str {
        match self {
            JobState::Queued => "queued",
            JobState::Done => "done",
            JobState::Failed => "failed",
            JobState::NeedsPerson => "needs_person",
            JobState::BlockedHost => "blocked_host",
        }
    }
    fn parse(s: &str) -> JobState {
        match s {
            "done" => JobState::Done,
            "failed" => JobState::Failed,
            "needs_person" => JobState::NeedsPerson,
            "blocked_host" => JobState::BlockedHost,
            _ => JobState::Queued,
        }
    }
}

/// A file to add to the queue.
#[derive(Debug, Clone)]
pub struct NewJob {
    pub site_id: String,
    pub dataset: String,
    pub label: String,
    pub link: Option<String>,
    pub dest: PathBuf,
    pub size: Option<u64>,
    /// True when `size` was read from text such as `6.25 MB`.
    pub size_estimated: bool,
}

/// A queued file.
#[derive(Debug, Clone)]
pub struct Job {
    pub id: i64,
    pub site_id: String,
    pub dataset: String,
    pub label: String,
    pub link: Option<String>,
    pub dest: PathBuf,
    pub size: Option<u64>,
    pub size_estimated: bool,
    pub state: JobState,
    pub error: Option<String>,
}

#[derive(Debug, thiserror::Error)]
#[error("queue: {0}")]
pub struct QueueError(#[from] rusqlite::Error);

type Result<T> = std::result::Result<T, QueueError>;

pub struct Queue {
    conn: Connection,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS jobs (
  id INTEGER PRIMARY KEY,
  site_id TEXT NOT NULL,
  dataset TEXT NOT NULL,
  label TEXT NOT NULL,
  link TEXT,
  dest TEXT NOT NULL,
  size INTEGER,
  size_estimated INTEGER NOT NULL DEFAULT 0,
  state TEXT NOT NULL DEFAULT 'queued',
  error TEXT,
  created INTEGER NOT NULL,
  updated INTEGER NOT NULL,
  UNIQUE (site_id, dest)
);
CREATE INDEX IF NOT EXISTS jobs_state ON jobs (site_id, state);
";

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

const COLS: &str = "id, site_id, dataset, label, link, dest, size, size_estimated, state, error";

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Job> {
    Ok(Job {
        id: r.get(0)?,
        site_id: r.get(1)?,
        dataset: r.get(2)?,
        label: r.get(3)?,
        link: r.get(4)?,
        dest: PathBuf::from(r.get::<_, String>(5)?),
        size: r.get::<_, Option<i64>>(6)?.map(|n| n as u64),
        size_estimated: r.get::<_, i64>(7)? != 0,
        state: JobState::parse(&r.get::<_, String>(8)?),
        error: r.get(9)?,
    })
}

impl Queue {
    /// Open (or create) `queue.db` in the data folder.
    pub fn open(data_dir: &Path) -> Result<Queue> {
        std::fs::create_dir_all(data_dir).ok();
        Self::init(Connection::open(data_dir.join("queue.db"))?)
    }

    pub fn open_in_memory() -> Result<Queue> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Queue> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch(SCHEMA)?;
        Ok(Queue { conn })
    }

    /// Add a job, or find the one already there for this site and
    /// destination. A finished job whose file is still on disk stays
    /// finished; anything else goes back to `Queued`. Returns the id.
    pub fn enqueue(&self, j: &NewJob) -> Result<i64> {
        let dest = j.dest.to_string_lossy().to_string();
        let t = now();
        let existing: Option<(i64, String)> = self
            .conn
            .query_row(
                "SELECT id, state FROM jobs WHERE site_id = ?1 AND dest = ?2",
                params![j.site_id, dest],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((id, state)) = existing {
            let keep = JobState::parse(&state) == JobState::Done && j.dest.exists();
            if !keep {
                self.conn.execute(
                    "UPDATE jobs SET dataset=?2, label=?3, link=?4, size=?5, size_estimated=?6,
                     state='queued', error=NULL, updated=?7 WHERE id=?1",
                    params![
                        id,
                        j.dataset,
                        j.label,
                        j.link,
                        j.size.map(|n| n as i64),
                        j.size_estimated,
                        t
                    ],
                )?;
            }
            return Ok(id);
        }
        self.conn.execute(
            "INSERT INTO jobs (site_id, dataset, label, link, dest, size, size_estimated, created, updated)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
            params![
                j.site_id,
                j.dataset,
                j.label,
                j.link,
                dest,
                j.size.map(|n| n as i64),
                j.size_estimated,
                t
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Record how a job ended.
    pub fn set_state(&self, id: i64, state: JobState, error: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE jobs SET state=?2, error=?3, updated=?4 WHERE id=?1",
            params![id, state.as_str(), error.map(crate::fetch::redact_urls), now()],
        )?;
        Ok(())
    }

    /// Forget one job (a cancelled download), so a restart does not resume it.
    /// Point a job at a new file path (its library moved). If another job
    /// of the same site already has that path, the one further along stays
    /// and the other goes.
    pub fn set_dest(&self, id: i64, dest: &Path) -> Result<()> {
        let d = dest.to_string_lossy().to_string();
        let r = self.conn.execute(
            "UPDATE jobs SET dest=?2, updated=?3 WHERE id=?1",
            params![id, d, now()],
        );
        match r {
            Ok(_) => Ok(()),
            Err(rusqlite::Error::SqliteFailure(e, _))
                if e.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                let (other, other_state): (i64, String) = self.conn.query_row(
                    "SELECT id, state FROM jobs
                     WHERE site_id = (SELECT site_id FROM jobs WHERE id = ?1) AND dest = ?2",
                    params![id, d],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                if JobState::parse(&other_state) == JobState::Done {
                    self.remove(id)
                } else {
                    self.remove(other)?;
                    self.conn.execute(
                        "UPDATE jobs SET dest=?2, updated=?3 WHERE id=?1",
                        params![id, d, now()],
                    )?;
                    Ok(())
                }
            }
            Err(e) => Err(e.into()),
        }
    }

    pub fn remove(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM jobs WHERE id=?1", params![id])?;
        Ok(())
    }

    /// Jobs in any of `states`, oldest first, for one site or all.
    pub fn list(&self, site_id: Option<&str>, states: &[JobState]) -> Result<Vec<Job>> {
        let sql = format!("SELECT {COLS} FROM jobs WHERE (?1 IS NULL OR site_id = ?1) ORDER BY id");
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![site_id], row)?;
        let mut out = Vec::new();
        for r in rows {
            let j = r?;
            if states.is_empty() || states.contains(&j.state) {
                out.push(j);
            }
        }
        Ok(out)
    }

    /// Counts by state, for `queue` and the status line.
    pub fn counts(&self, site_id: Option<&str>) -> Result<Vec<(JobState, u64)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT state, COUNT(*) FROM jobs WHERE (?1 IS NULL OR site_id = ?1) GROUP BY state")?;
        let rows = stmt.query_map(params![site_id], |r| {
            Ok((
                JobState::parse(&r.get::<_, String>(0)?),
                r.get::<_, i64>(1)? as u64,
            ))
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    /// Forget finished jobs (and, with `all`, everything). Returns how many.
    pub fn clear(&self, site_id: Option<&str>, all: bool) -> Result<usize> {
        let n = if all {
            self.conn.execute(
                "DELETE FROM jobs WHERE (?1 IS NULL OR site_id = ?1)",
                params![site_id],
            )?
        } else {
            self.conn.execute(
                "DELETE FROM jobs WHERE state = 'done' AND (?1 IS NULL OR site_id = ?1)",
                params![site_id],
            )?
        };
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(dest: &Path) -> NewJob {
        NewJob {
            site_id: "gsq".into(),
            dataset: "cr1".into(),
            label: "a.pdf".into(),
            link: Some("https://example.org/a.pdf".into()),
            dest: dest.to_path_buf(),
            size: Some(10),
            size_estimated: false,
        }
    }

    #[test]
    fn enqueue_is_idempotent_and_states_stick() {
        let q = Queue::open_in_memory().unwrap();
        let d = Path::new("/nonexistent/a.pdf");
        let a = q.enqueue(&job(d)).unwrap();
        let b = q.enqueue(&job(d)).unwrap();
        assert_eq!(a, b);
        q.set_state(a, JobState::Failed, Some("HTTP 503")).unwrap();
        let failed = q.list(None, &[JobState::Failed]).unwrap();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].error.as_deref(), Some("HTTP 503"));
        // Asking again puts it back in the queue and clears the error.
        q.enqueue(&job(d)).unwrap();
        let queued = q.list(None, &[JobState::Queued]).unwrap();
        assert_eq!(queued.len(), 1);
        assert!(queued[0].error.is_none());
    }

    #[test]
    fn done_stays_done_only_while_the_file_exists() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.pdf");
        let q = Queue::open_in_memory().unwrap();
        let id = q.enqueue(&job(&f)).unwrap();
        q.set_state(id, JobState::Done, None).unwrap();
        // File missing: the job comes back.
        q.enqueue(&job(&f)).unwrap();
        assert_eq!(q.list(None, &[JobState::Queued]).unwrap().len(), 1);
        // File present: it stays done.
        q.set_state(id, JobState::Done, None).unwrap();
        std::fs::write(&f, b"x").unwrap();
        q.enqueue(&job(&f)).unwrap();
        assert_eq!(q.list(None, &[JobState::Done]).unwrap().len(), 1);
    }

    #[test]
    fn survives_reopen_and_clears_finished() {
        let dir = tempfile::tempdir().unwrap();
        let q = Queue::open(dir.path()).unwrap();
        let a = q.enqueue(&job(Path::new("/x/a.pdf"))).unwrap();
        let mut other = job(Path::new("/x/b.pdf"));
        other.site_id = "data".into();
        q.enqueue(&other).unwrap();
        q.set_state(a, JobState::Done, None).unwrap();
        drop(q);
        let q = Queue::open(dir.path()).unwrap();
        assert_eq!(q.list(None, &[]).unwrap().len(), 2);
        assert_eq!(q.list(Some("data"), &[]).unwrap().len(), 1);
        assert_eq!(q.clear(None, false).unwrap(), 1);
        assert_eq!(q.list(None, &[]).unwrap().len(), 1);
        let counts = q.counts(None).unwrap();
        assert_eq!(counts, vec![(JobState::Queued, 1)]);
    }
}
