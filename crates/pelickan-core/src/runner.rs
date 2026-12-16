//! Run queued downloads in the background and report live progress, for
//! front ends that poll (the desktop app). The terminal app drives
//! [`crate::ops::run_job`] itself.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tokio::sync::Semaphore;

use crate::fetch::{self, Progress, SitePolicy};
use crate::ops::{self, FileJob};
use crate::queue::{JobState, Queue};
use crate::store::{Sessions, Store};
use crate::Site;

/// Bytes on disk and total (when known) for each running job, by queue id.
pub type Live = Arc<Mutex<HashMap<i64, Progress>>>;

/// How many files of a plan have each extension, biggest group first.
/// Files with no extension count under `other`.
pub fn types_of(jobs: &[FileJob]) -> Vec<(String, u64)> {
    let mut m: HashMap<String, u64> = HashMap::new();
    for j in jobs {
        *m.entry(ext_of(&j.label)).or_default() += 1;
    }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

/// Lower-case extension of a file name, or `other`.
pub fn ext_of(label: &str) -> String {
    match label.rsplit_once('.') {
        Some((stem, e))
            if !stem.is_empty()
                && e.len() <= 5
                && e.starts_with(|c: char| c.is_ascii_alphabetic())
                && e.chars().all(|c| c.is_ascii_alphanumeric()) =>
        {
            e.to_ascii_lowercase()
        }
        _ => "other".to_string(),
    }
}

/// Keep only files whose extension is in `exts` (all when it is empty).
pub fn keep_types(jobs: Vec<FileJob>, exts: &[String]) -> Vec<FileJob> {
    if exts.is_empty() {
        return jobs;
    }
    jobs.into_iter()
        .filter(|j| exts.contains(&ext_of(&j.label)))
        .collect()
}

/// Move a plan made under `old` so its files land under `new`.
pub fn rebase(jobs: &mut [FileJob], old: &Path, new: &Path) {
    for j in jobs {
        if let Ok(rest) = j.dest.strip_prefix(old) {
            j.dest = new.join(rest);
        }
    }
}

/// Add jobs to the queue, skipping none; returns the number added.
pub fn enqueue(data: &Path, site_id: &str, jobs: &[FileJob]) -> Result<usize, String> {
    let q = Queue::open(data).map_err(|e| e.to_string())?;
    for j in jobs {
        q.enqueue(&ops::new_queue_job(site_id, j))
            .map_err(|e| e.to_string())?;
    }
    Ok(jobs.len())
}

/// Put failed and waiting-on-a-person jobs back in the queue.
pub fn requeue_failed(data: &Path, site_id: Option<&str>) -> Result<usize, String> {
    let q = Queue::open(data).map_err(|e| e.to_string())?;
    let jobs = q
        .list(site_id, &[JobState::Failed, JobState::NeedsPerson])
        .map_err(|e| e.to_string())?;
    for j in &jobs {
        q.set_state(j.id, JobState::Queued, None)
            .map_err(|e| e.to_string())?;
    }
    Ok(jobs.len())
}

/// Site ids that still have queued jobs (what to resume at start-up).
pub fn sites_with_queued(data: &Path) -> Vec<String> {
    let Ok(q) = Queue::open(data) else { return vec![] };
    let mut ids: Vec<String> = q
        .list(None, &[JobState::Queued])
        .map(|v| v.into_iter().map(|j| j.site_id).collect())
        .unwrap_or_default();
    ids.sort();
    ids.dedup();
    ids
}

/// Why a run stopped early with files still to get. Both clear on their
/// own, so the front end waits ([`pause_wait`]) and runs the queue again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pause {
    /// The portal itself answered with a firewall check. From a home
    /// connection this is the portal saying "slow down"; it lifts after a
    /// while. Pelickan never tries to pass it.
    Check,
    /// Several files in a row could not be fetched because the server was
    /// busy (429, 5xx) or the connection dropped (Wi-Fi, sleep, offline).
    Busy,
    /// The drive is nearly full: a file would not leave the spare room
    /// Pelickan keeps (see [`crate::space`]). Carries on when there is room.
    Space,
}

/// How a run ended.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunEnd {
    /// Files that did not finish well (files put back in the queue included).
    pub bad: usize,
    /// Files tried (not skipped by a pause).
    pub tried: usize,
    /// Files that finished, or were already on disk.
    pub done: usize,
    /// The run stopped early; the rest are still queued.
    pub paused: bool,
    /// Why it stopped early.
    pub pause: Option<Pause>,
    /// When it stopped for space: the numbers.
    pub space: Option<crate::space::Short>,
}

/// Busy files in a row, with no success between them, that stop a run.
/// One busy file alone is marked failed as before; a streak means the
/// server or the connection is the problem, not the files.
pub const BUSY_STREAK: usize = 3;

/// How often a run paused for space looks again: a minute, so it carries on
/// soon after room is made (checking free space costs nothing).
pub const SPACE_RECHECK: std::time::Duration = std::time::Duration::from_secs(60);

/// How long to wait before running a paused queue again: 1, 2, 5, 10 and 15
/// minutes, then every 30 minutes. `n` counts the waits since the last run
/// that got a file.
pub fn pause_wait(n: u32) -> std::time::Duration {
    const MINUTES: [u64; 6] = [1, 2, 5, 10, 15, 30];
    std::time::Duration::from_secs(60 * MINUTES[(n as usize).min(MINUTES.len() - 1)])
}

/// Run every queued job of one site, `parallel` at a time, recording how each
/// ends. When the portal asks for a person (a check), or [`BUSY_STREAK`]
/// files in a row find the server busy or the connection down, no further
/// files are tried: those files go back in the queue with the rest, so a
/// later run picks them up and nothing already on disk is fetched again.
pub async fn run_queue(
    site: Site,
    approved_hosts: Vec<String>,
    data: PathBuf,
    live: Live,
    parallel: usize,
) -> Result<RunEnd, String> {
    let queue = Arc::new(Mutex::new(Queue::open(&data).map_err(|e| e.to_string())?));
    let items: Vec<(i64, FileJob)> = queue
        .lock()
        .expect("queue lock")
        .list(Some(&site.template.id), &[JobState::Queued])
        .map_err(|e| e.to_string())?
        .iter()
        .map(|j| (j.id, FileJob::from_queue(j)))
        .collect();
    let policy = Arc::new(SitePolicy::from_template(&site.template, &approved_hosts));
    let session = ops::session_for(&site, &Sessions::new(&data));
    let client = fetch::client();
    let sem = Arc::new(Semaphore::new(
        parallel.clamp(1, site.template.max_concurrent() as usize),
    ));
    let stop = Arc::new(AtomicBool::new(false));
    let why: Arc<Mutex<Option<Pause>>> = Arc::new(Mutex::new(None));
    let short: Arc<Mutex<Option<crate::space::Short>>> = Arc::new(Mutex::new(None));
    crate::library::Libraries::open(&data);
    let streak: Arc<Mutex<Vec<i64>>> = Arc::new(Mutex::new(Vec::new()));
    let site = Arc::new(site);
    let portal_host: Option<String> = url::Url::parse(site.template.site_url())
        .ok()
        .and_then(|u| u.host_str().map(str::to_ascii_lowercase));
    let mut tasks = Vec::new();
    for (id, job) in items {
        let short = short.clone();
        let (client, policy, session, sem, live, queue, stop, why, streak, portal_host, site) = (
            client.clone(),
            policy.clone(),
            session.clone(),
            sem.clone(),
            live.clone(),
            queue.clone(),
            stop.clone(),
            why.clone(),
            streak.clone(),
            portal_host.clone(),
            site.clone(),
        );
        tasks.push(tokio::spawn(async move {
            let _p = sem.acquire().await.expect("open");
            if stop.load(Ordering::SeqCst) {
                return None;
            }
            let l = live.clone();
            let mut cb = move |p: Progress| {
                l.lock().expect("live lock").insert(id, p);
            };
            let outcome = ops::run_job(&client, &policy, session.as_ref(), &job, &mut cb).await;
            live.lock().expect("live lock").remove(&id);
            if let ops::Outcome::Done { bytes, .. } = &outcome {
                let _ = crate::provenance::record(&site, &job, *bytes).await;
            }
            let (mut state, mut err) = ops::state_of(&outcome);
            let pause_for = |p: Pause| {
                stop.store(true, Ordering::SeqCst);
                why.lock().expect("why lock").get_or_insert(p);
            };
            match &outcome {
                ops::Outcome::Done { .. } | ops::Outcome::AlreadyThere => {
                    streak.lock().expect("streak lock").clear();
                }
                // A check on the portal itself pauses the whole run, and this
                // file waits in the queue with the rest. A check on some other
                // site that hosts one file only holds back that file.
                ops::Outcome::NeedsPerson { at }
                    if at.host_str().map(str::to_ascii_lowercase).as_deref() == portal_host.as_deref() =>
                {
                    pause_for(Pause::Check);
                    (state, err) = (JobState::Queued, None);
                }
                // A full drive stops the run: every other file would hit it
                // too. The file waits with the rest.
                ops::Outcome::NoSpace(s) => {
                    pause_for(Pause::Space);
                    short.lock().expect("short lock").get_or_insert(s.clone());
                }
                // Moving, or its drive is gone: not tried, waits.
                ops::Outcome::Held(_) => return None,
                ops::Outcome::Busy(_) => {
                    if stop.load(Ordering::SeqCst) {
                        // Already paused: this one waits with the rest.
                        (state, err) = (JobState::Queued, None);
                    } else {
                        let mut s = streak.lock().expect("streak lock");
                        s.push(id);
                        if s.len() >= BUSY_STREAK {
                            pause_for(Pause::Busy);
                            let q = queue.lock().expect("queue lock");
                            for earlier in s.drain(..).filter(|e| *e != id) {
                                let _ = q.set_state(earlier, JobState::Queued, None);
                            }
                            (state, err) = (JobState::Queued, None);
                        }
                    }
                }
                _ => {}
            }
            let _ = queue
                .lock()
                .expect("queue lock")
                .set_state(id, state, err.as_deref());
            Some(state == JobState::Done)
        }));
    }
    let mut end = RunEnd::default();
    for t in tasks {
        match t.await {
            Ok(Some(ok)) => {
                end.tried += 1;
                if ok {
                    end.done += 1;
                } else {
                    end.bad += 1;
                }
            }
            Ok(None) => {}
            Err(_) => end.bad += 1,
        }
    }
    end.paused = stop.load(Ordering::SeqCst);
    end.pause = *why.lock().expect("why lock");
    end.space = short.lock().expect("short lock").take();
    Ok(end)
}

/// Failed error texts that only meant "try again later": a busy server or a
/// dropped connection. Matches what [`crate::fetch::FetchError`] prints.
fn looks_transient(error: &str) -> bool {
    error.starts_with("network error")
        || ["408", "425", "429", "500", "502", "503", "504"]
            .iter()
            .any(|s| error.starts_with(&format!("HTTP {s} from")))
}

/// Put back in the queue what an older version, or a run cut short, left
/// marked as needing a person or as failed only because the server was busy
/// or the connection dropped. Files that are done stay done. Returns how
/// many were put back. Run at start-up, before resuming the queue.
pub fn requeue_paused(data: &Path) -> Result<usize, String> {
    let q = Queue::open(data).map_err(|e| e.to_string())?;
    let jobs = q
        .list(None, &[JobState::Failed, JobState::NeedsPerson])
        .map_err(|e| e.to_string())?;
    let mut n = 0;
    for j in jobs
        .iter()
        .filter(|j| j.state == JobState::NeedsPerson || j.error.as_deref().is_some_and(looks_transient))
    {
        q.set_state(j.id, JobState::Queued, None)
            .map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

/// The installed site for an id, with the file hosts the person approved.
pub fn site_for(data: &Path, id: &str) -> Result<(Site, Vec<String>), String> {
    let store = Store::open(data).map_err(|e| e.to_string())?;
    let s = store.find(id).map_err(|e| e.to_string())?;
    Ok((Site::new(s.template.clone()), s.approved_file_hosts.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use url::Url;

    #[test]
    fn waits_grow_then_level_off() {
        let m = |n| pause_wait(n).as_secs() / 60;
        assert_eq!((m(0), m(1), m(2), m(5), m(50)), (1, 2, 5, 30, 30));
    }

    #[test]
    fn only_try_again_errors_count_as_transient() {
        assert!(looks_transient("network error: error sending request: timed out"));
        assert!(looks_transient("HTTP 429 from geoscience.data.qld.gov.au"));
        assert!(looks_transient("HTTP 503 from s3.ap-southeast-2.amazonaws.com"));
        assert!(!looks_transient("HTTP 404 from x.org"));
        assert!(!looks_transient("size check failed: expected 2 bytes, got 1"));
        assert!(!looks_transient("no link"));
    }

    fn job(label: &str, dest: &str) -> FileJob {
        FileJob {
            dataset_name: "d".into(),
            label: label.into(),
            link: Url::parse("https://example.org/x").ok(),
            dest: PathBuf::from(dest),
            size: None,
        }
    }

    #[test]
    fn groups_and_filters_by_extension() {
        let jobs = vec![
            job("a.PDF", "/r/a.PDF"),
            job("b.pdf", "/r/b.pdf"),
            job("c.zip", "/r/c.zip"),
            job("README", "/r/README"),
        ];
        assert_eq!(
            types_of(&jobs),
            vec![("pdf".into(), 2), ("other".into(), 1), ("zip".into(), 1)]
        );
        let kept = keep_types(jobs, &["pdf".into()]);
        assert_eq!(kept.len(), 2);
    }

    #[test]
    fn rebase_moves_the_root() {
        let mut jobs = vec![job("a.pdf", "/old/gsq/a.pdf")];
        rebase(&mut jobs, Path::new("/old"), Path::new("/new/here"));
        assert_eq!(jobs[0].dest, PathBuf::from("/new/here/gsq/a.pdf"));
    }

    #[test]
    fn failed_jobs_go_back_in_the_queue() {
        let dir = tempfile::tempdir().unwrap();
        enqueue(dir.path(), "s", &[job("a.pdf", "/r/a.pdf")]).unwrap();
        let q = Queue::open(dir.path()).unwrap();
        let id = q.list(None, &[]).unwrap()[0].id;
        q.set_state(id, JobState::Failed, Some("boom")).unwrap();
        drop(q);
        assert_eq!(requeue_failed(dir.path(), None).unwrap(), 1);
        assert_eq!(sites_with_queued(dir.path()), vec!["s".to_string()]);
    }
}
