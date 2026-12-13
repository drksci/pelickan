//! Run queued downloads in the background and report live progress, for
//! front ends that poll (the desktop app). The terminal app drives
//! [`crate::ops::run_job`] itself.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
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
        Some((stem, e)) if !stem.is_empty() && !e.is_empty() && e.len() <= 5 => e.to_ascii_lowercase(),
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

/// Run every queued job of one site, `parallel` at a time, recording how each
/// ends. Returns how many did not finish well.
pub async fn run_queue(
    site: Site,
    approved_hosts: Vec<String>,
    data: PathBuf,
    live: Live,
    parallel: usize,
) -> Result<usize, String> {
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
    let mut tasks = Vec::new();
    for (id, job) in items {
        let (client, policy, session, sem, live, queue) = (
            client.clone(),
            policy.clone(),
            session.clone(),
            sem.clone(),
            live.clone(),
            queue.clone(),
        );
        tasks.push(tokio::spawn(async move {
            let _p = sem.acquire().await.expect("open");
            let l = live.clone();
            let mut cb = move |p: Progress| {
                l.lock().expect("live lock").insert(id, p);
            };
            let outcome = ops::run_job(&client, &policy, session.as_ref(), &job, &mut cb).await;
            live.lock().expect("live lock").remove(&id);
            let (state, err) = ops::state_of(&outcome);
            let _ = queue
                .lock()
                .expect("queue lock")
                .set_state(id, state, err.as_deref());
            state != JobState::Done
        }));
    }
    let mut bad = 0;
    for t in tasks {
        if t.await.unwrap_or(true) {
            bad += 1;
        }
    }
    Ok(bad)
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
