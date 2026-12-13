//! A `datapackage.json` beside downloads: where each file came from, its
//! licence, size, SHA-256 and the day it was fetched. A Frictionless Data
//! Package, so a folder explains itself in five years and other tools can read it.
//!
//! One file per folder; every file in that folder is one `resources` entry,
//! whichever dataset it came from. Written after a file lands, best effort:
//! a failure here never fails a download. Read-only against the portal apart
//! from one `package_show` per dataset per run.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::ckan::Dataset;
use crate::fetch::redact_urls;
use crate::ops::FileJob;
use crate::Site;

pub const FILE_NAME: &str = "datapackage.json";

/// Serialises read-modify-write of sidecars (files finish in parallel).
static WRITE: Mutex<()> = Mutex::new(());
/// Datasets already fetched in this run, so a 200-file series asks once each.
static SEEN: Mutex<Option<HashMap<String, Option<Dataset>>>> = Mutex::new(None);

/// `2026-12-13T16:43:47Z` for a unix time.
pub fn iso(secs: u64) -> String {
    let (days, rem) = (secs / 86_400, secs % 86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

fn now_iso() -> String {
    iso(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0))
}

/// Lower-case hex SHA-256 of a file.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// The resource entry for one downloaded file.
pub fn resource_entry(
    site: &Site,
    job: &FileJob,
    dataset: Option<&Dataset>,
    file_name: &str,
    bytes: u64,
    sha256: Option<&str>,
    fetched: &str,
) -> Value {
    let ext = file_name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    let mut sources = Vec::new();
    let mut title = None;
    let mut meta = Map::new();
    meta.insert("site".into(), json!(site.template.id));
    meta.insert("dataset".into(), json!(job.dataset_name));
    meta.insert("fetched".into(), json!(fetched));
    if let Some(d) = dataset {
        title = Some(d.title().to_string());
        sources.push(json!({"title": d.title(), "path": site.dataset_page(d)}));
        if let Some(m) = d.modified() {
            meta.insert("dataset_modified".into(), json!(m));
        }
    }
    if let Some(l) = &job.link {
        sources.push(json!({"title": "File", "path": redact_urls(l.as_str())}));
    }
    let mut r = Map::new();
    r.insert("name".into(), json!(slug(file_name)));
    r.insert("path".into(), json!(file_name));
    if let Some(t) = title {
        r.insert("title".into(), json!(t));
    }
    if let Some(e) = ext {
        r.insert("format".into(), json!(e));
    }
    r.insert("bytes".into(), json!(bytes));
    if let Some(h) = sha256 {
        r.insert("hash".into(), json!(format!("sha256:{h}")));
    }
    if let Some(l) = dataset.and_then(Dataset::licence) {
        r.insert("licenses".into(), json!([{"name": l}]));
    }
    r.insert("sources".into(), Value::Array(sources));
    r.insert("pelickan".into(), Value::Object(meta));
    Value::Object(r)
}

/// A Data Package resource name: lower case letters, digits, `-`, `_`, `.`.
fn slug(s: &str) -> String {
    let t: String = s
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    t.trim_matches('-').to_string()
}

/// Add or replace `entry` (matched on `path`) in the package JSON.
pub fn merge(pkg: Option<Value>, entry: Value, now: &str) -> Value {
    let mut pkg = match pkg {
        Some(Value::Object(m)) => Value::Object(m),
        _ => json!({
            "profile": "data-package",
            "title": "Files downloaded with Pelickan",
            "generator": concat!("Pelickan ", env!("CARGO_PKG_VERSION")),
            "created": now,
            "resources": [],
        }),
    };
    let obj = pkg.as_object_mut().expect("object");
    obj.insert("updated".into(), json!(now));
    let res = obj.entry("resources").or_insert_with(|| json!([])).as_array_mut();
    if let Some(res) = res {
        let path = entry.get("path").cloned();
        match res.iter_mut().find(|r| r.get("path") == path.as_ref()) {
            Some(slot) => *slot = entry,
            None => res.push(entry),
        }
    }
    pkg
}

async fn dataset_of(site: &Site, name: &str) -> Option<Dataset> {
    let key = format!("{}/{name}", site.template.id);
    if let Some(hit) = SEEN.lock().ok()?.get_or_insert_with(HashMap::new).get(&key) {
        return hit.clone();
    }
    let d = site.dataset(name).await.ok();
    SEEN.lock()
        .ok()?
        .get_or_insert_with(HashMap::new)
        .insert(key, d.clone());
    d
}

/// Record a finished download in the folder's `datapackage.json`.
/// Best effort: returns the error text instead of failing the caller.
pub async fn record(site: &Site, job: &FileJob, bytes: u64) -> Result<(), String> {
    let dest = job.dest.clone();
    let (Some(dir), Some(name)) = (dest.parent(), dest.file_name().and_then(|n| n.to_str())) else {
        return Err("no folder".into());
    };
    let dataset = dataset_of(site, &job.dataset_name).await;
    let sum = {
        let p = dest.clone();
        tokio::task::spawn_blocking(move || sha256_file(&p).ok())
            .await
            .map_err(|e| e.to_string())?
    };
    let now = now_iso();
    let entry = resource_entry(site, job, dataset.as_ref(), name, bytes, sum.as_deref(), &now);
    let _g = WRITE.lock().map_err(|_| "lock".to_string())?;
    let file = dir.join(FILE_NAME);
    let existing = std::fs::read(&file)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    let out = merge(existing, entry, &now);
    let tmp = dir.join(format!("{FILE_NAME}.tmp"));
    std::fs::write(&tmp, serde_json::to_vec_pretty(&out).map_err(|e| e.to_string())?)
        .and_then(|_| std::fs::rename(&tmp, &file))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_dates() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(1_781_369_027), "2026-06-13T16:43:47Z");
        assert_eq!(iso(951_782_400), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn merge_adds_then_replaces_by_path() {
        let a = json!({"path": "a.pdf", "bytes": 1});
        let p = merge(None, a, "t1");
        assert_eq!(p["created"], "t1");
        let p = merge(Some(p), json!({"path": "b.pdf", "bytes": 2}), "t2");
        let p = merge(Some(p), json!({"path": "a.pdf", "bytes": 9}), "t3");
        let r = p["resources"].as_array().unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0]["bytes"], 9);
        assert_eq!(p["created"], "t1");
        assert_eq!(p["updated"], "t3");
    }

    #[test]
    fn sha256_known_value() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("x");
        std::fs::write(&f, b"abc").unwrap();
        assert_eq!(
            sha256_file(&f).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn names_are_slugs() {
        assert_eq!(slug("CR 1234 (Final).PDF"), "cr-1234--final-.pdf");
    }
}
