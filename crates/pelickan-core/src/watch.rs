//! Follow and sync: a **watch** is a saved search (text, filters or a
//! collection) on one site. A scan walks it, compares the files it finds with
//! the ones already seen and reports the new ones. With **get new files** on,
//! new files are queued with the watch's own type and destination rules.
//! Design: `docs/specs/smart-bulk-and-viewers.md` section I.
//!
//! State lives in the data folder: `watches.json` (the watches) and
//! `watch-seen-<id>.json` (keys of files already seen, `dataset/file`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::ops::{self, BulkQuery, FileJob};
use crate::queue::Queue;
use crate::runner;
use crate::Site;

/// How often a watch is scanned unless it says otherwise: a day.
pub const DEFAULT_EVERY_SECS: u64 = 24 * 60 * 60;
/// Datasets a scan walks at most.
const MAX_DATASETS: u64 = 5000;
/// New file names kept in the inbox for display.
const INBOX_CAP: usize = 50;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Watch {
    pub id: String,
    pub name: String,
    pub site_id: String,
    #[serde(default)]
    pub text: Option<String>,
    /// Collection slug (resolved when scanning).
    #[serde(default)]
    pub collection: Option<String>,
    #[serde(default)]
    pub filters: Vec<(String, String)>,
    /// File types to take (lower-case extensions); empty means all.
    #[serde(default)]
    pub exts: Vec<String>,
    /// Folder new files go under (the site's folder is added, as for any get).
    pub dest: PathBuf,
    /// Tell the person when new files turn up.
    #[serde(default = "yes")]
    pub notify: bool,
    /// Queue new files for download without asking again.
    #[serde(default)]
    pub get_new: bool,
    #[serde(default)]
    pub paused: bool,
    #[serde(default = "every")]
    pub every_secs: u64,
    /// Unix seconds of the last finished scan.
    #[serde(default)]
    pub last_scan: Option<u64>,
    /// New files found and not yet looked at.
    #[serde(default)]
    pub new_count: u64,
    /// Names of the newest of them.
    #[serde(default)]
    pub inbox: Vec<String>,
    /// Set when the last scan failed.
    #[serde(default)]
    pub last_error: Option<String>,
}

fn yes() -> bool {
    true
}
fn every() -> u64 {
    DEFAULT_EVERY_SECS
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl Watch {
    pub fn new(site_id: &str, name: &str, text: Option<String>, dest: PathBuf) -> Watch {
        Watch {
            id: id_for(name),
            name: name.to_string(),
            site_id: site_id.to_string(),
            text,
            collection: None,
            filters: vec![],
            exts: vec![],
            dest,
            notify: true,
            get_new: false,
            paused: false,
            every_secs: DEFAULT_EVERY_SECS,
            last_scan: None,
            new_count: 0,
            inbox: vec![],
            last_error: None,
        }
    }

    /// True when a scan is due at `now` (unix seconds).
    pub fn due(&self, now: u64) -> bool {
        !self.paused
            && self
                .last_scan
                .is_none_or(|t| now.saturating_sub(t) >= self.every_secs)
    }
}

fn id_for(name: &str) -> String {
    let s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let s = s
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if s.is_empty() {
        "watch".into()
    } else {
        s
    }
}

/// The stored watches.
pub struct Watches {
    dir: PathBuf,
    pub list: Vec<Watch>,
}

impl Watches {
    pub fn open(data: &Path) -> Result<Watches, String> {
        let p = data.join("watches.json");
        let list = match std::fs::read_to_string(&p) {
            Ok(s) => serde_json::from_str(&s).map_err(|e| format!("watches.json: {e}"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
            Err(e) => return Err(format!("watches.json: {e}")),
        };
        Ok(Watches {
            dir: data.to_path_buf(),
            list,
        })
    }

    pub fn save(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let tmp = self.dir.join("watches.json.tmp");
        let body = serde_json::to_string_pretty(&self.list).expect("serialises");
        std::fs::write(&tmp, body).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, self.dir.join("watches.json")).map_err(|e| e.to_string())
    }

    /// Add a watch (its id made unique) and return its id.
    pub fn add(&mut self, mut w: Watch) -> String {
        let base = w.id.clone();
        let mut n = 2;
        while self.list.iter().any(|x| x.id == w.id) {
            w.id = format!("{base}-{n}");
            n += 1;
        }
        let id = w.id.clone();
        self.list.push(w);
        id
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Watch> {
        self.list.iter_mut().find(|w| w.id == id)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let n = self.list.len();
        self.list.retain(|w| w.id != id);
        let _ = std::fs::remove_file(seen_path(&self.dir, id));
        self.list.len() != n
    }
}

fn seen_path(data: &Path, id: &str) -> PathBuf {
    data.join(format!("watch-seen-{id}.json"))
}

fn load_seen(data: &Path, id: &str) -> Option<HashSet<String>> {
    let s = std::fs::read_to_string(seen_path(data, id)).ok()?;
    serde_json::from_str::<Vec<String>>(&s)
        .ok()
        .map(|v| v.into_iter().collect())
}

fn save_seen(data: &Path, id: &str, seen: &HashSet<String>) -> Result<(), String> {
    let mut v: Vec<&String> = seen.iter().collect();
    v.sort();
    std::fs::write(
        seen_path(data, id),
        serde_json::to_string(&v).expect("serialises"),
    )
    .map_err(|e| e.to_string())
}

fn key(j: &FileJob) -> String {
    format!("{}/{}", j.dataset_name, j.label)
}

/// What a scan found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScanResult {
    /// Matching files the watch has now seen, in all.
    pub matches: usize,
    /// New files since the last scan (zero on the first scan, which only
    /// records what is already there).
    pub new_files: usize,
    /// Of those, how many were added to the download queue.
    pub queued: usize,
    pub first_scan: bool,
}

/// Scan one watch against `site`, update the watch and its seen list, and
/// queue new files when `get_new` is on. The caller saves `watch` and runs
/// the queue.
pub async fn scan(data: &Path, site: &Site, w: &mut Watch) -> Result<ScanResult, String> {
    let col = match &w.collection {
        Some(slug) => Some(
            site.collections()
                .await
                .map_err(|e| e.to_string())?
                .into_iter()
                .find(|c| &c.slug == slug)
                .ok_or_else(|| format!("collection `{slug}` not found"))?,
        ),
        None => None,
    };
    let root = w.dest.join(ops::site_dir(&site.template));
    let q = BulkQuery {
        collection: col.as_ref(),
        text: w.text.as_deref(),
        filters: w.filters.clone(),
        since: None,
        to: None,
    };
    let exts = w.exts.clone();
    let (jobs, _) = ops::plan_bulk(site, &root, &q, MAX_DATASETS, &|_| true, |_, _| {})
        .await
        .map_err(|e| e.to_string())?;
    let jobs = runner::keep_types(jobs, &exts);

    let previous = load_seen(data, &w.id);
    let first = previous.is_none();
    let mut seen = previous.unwrap_or_default();
    let fresh: Vec<FileJob> = if first {
        vec![]
    } else {
        let mut once = HashSet::new();
        jobs.iter()
            .filter(|j| !seen.contains(&key(j)) && once.insert(key(j)))
            .cloned()
            .collect()
    };
    let mut queued = 0;
    if w.get_new && !fresh.is_empty() {
        let q = Queue::open(data).map_err(|e| e.to_string())?;
        for j in &fresh {
            q.enqueue(&ops::new_queue_job(&site.template.id, j))
                .map_err(|e| e.to_string())?;
            queued += 1;
        }
    }
    seen.extend(jobs.iter().map(key));
    save_seen(data, &w.id, &seen)?;

    w.last_scan = Some(now());
    w.last_error = None;
    if !fresh.is_empty() {
        w.new_count += fresh.len() as u64;
        let mut names: Vec<String> = fresh.iter().map(|j| j.label.clone()).collect();
        names.extend(std::mem::take(&mut w.inbox));
        names.truncate(INBOX_CAP);
        w.inbox = names;
    }
    Ok(ScanResult {
        matches: jobs.len(),
        new_files: fresh.len(),
        queued,
        first_scan: first,
    })
}

/// Scan every watch that is due, saving as it goes. Returns the ids of the
/// sites that now have queued files to run, and the number of new files found.
pub async fn scan_due(data: &Path) -> Result<(Vec<String>, usize), String> {
    let mut all = Watches::open(data)?;
    let t = now();
    let mut sites = Vec::new();
    let mut found = 0;
    for i in 0..all.list.len() {
        if !all.list[i].due(t) {
            continue;
        }
        let mut w = all.list[i].clone();
        match runner::site_for(data, &w.site_id) {
            Ok((site, _)) => match scan(data, &site, &mut w).await {
                Ok(r) => {
                    found += r.new_files;
                    if r.queued > 0 && !sites.contains(&w.site_id) {
                        sites.push(w.site_id.clone());
                    }
                }
                Err(e) => {
                    w.last_error = Some(e);
                    w.last_scan = Some(t);
                }
            },
            Err(e) => w.last_error = Some(e),
        }
        all.list[i] = w;
        all.save()?;
    }
    Ok((sites, found))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_slugs_and_unique() {
        let mut ws = Watches {
            dir: std::env::temp_dir(),
            list: vec![],
        };
        let a = ws.add(Watch::new("s", "Annual Reports!", None, "/d".into()));
        let b = ws.add(Watch::new("s", "annual reports", None, "/d".into()));
        assert_eq!((a.as_str(), b.as_str()), ("annual-reports", "annual-reports-2"));
    }

    #[test]
    fn due_follows_the_schedule() {
        let mut w = Watch::new("s", "x", None, "/d".into());
        assert!(w.due(100));
        w.last_scan = Some(100);
        assert!(!w.due(100 + 60));
        assert!(w.due(100 + DEFAULT_EVERY_SECS));
        w.paused = true;
        assert!(!w.due(100 + DEFAULT_EVERY_SECS));
    }

    #[test]
    fn watches_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Watches::open(dir.path()).unwrap();
        let mut w = Watch::new("s", "x", Some("annual".into()), "/d".into());
        w.get_new = true;
        ws.add(w);
        ws.save().unwrap();
        let back = Watches::open(dir.path()).unwrap();
        assert_eq!(back.list, ws.list);
    }
}
