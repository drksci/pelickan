//! A plain-text log of every request Pelickan makes to a portal, kept on this
//! computer for the person to read. It backs the privacy promise: you can see
//! exactly what was asked, and nothing else leaves.
//!
//! Levels (`PELICKAN_REQUEST_LOG`): `minimal` (default: time, host, which API
//! action, result), `full` (adds the address without its query string, so
//! search words and tokens are never written) or `off`. The file is
//! `requests.log` in the data folder and is trimmed to its newest half when
//! it passes 1 MB.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use url::Url;

pub const FILE_NAME: &str = "requests.log";
const MAX_BYTES: u64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Off,
    Minimal,
    Full,
}

impl Level {
    pub fn parse(s: &str) -> Option<Level> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "none" | "0" => Some(Level::Off),
            "minimal" | "min" | "on" | "" => Some(Level::Minimal),
            "full" | "all" => Some(Level::Full),
            _ => None,
        }
    }
}

struct State {
    path: PathBuf,
    level: Level,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Start logging into `data_dir`. The level comes from `PELICKAN_REQUEST_LOG`
/// (default `minimal`). Safe to call more than once.
pub fn init(data_dir: &Path) {
    let level = std::env::var("PELICKAN_REQUEST_LOG")
        .ok()
        .and_then(|v| Level::parse(&v))
        .unwrap_or(Level::Minimal);
    if let Ok(mut s) = STATE.lock() {
        *s = Some(State {
            path: data_dir.join(FILE_NAME),
            level,
        });
    }
}

/// Where the log is, once [`init`] has run.
pub fn path() -> Option<PathBuf> {
    STATE.lock().ok()?.as_ref().map(|s| s.path.clone())
}

fn iso_now() -> String {
    crate::provenance::iso(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    )
}

/// The line for one request (no newline). `what` is the API action or "file".
pub fn line(level: Level, when: &str, url: &Url, what: &str, result: &str, ms: u128) -> Option<String> {
    let host = url.host_str().unwrap_or("?");
    match level {
        Level::Off => None,
        Level::Minimal => Some(format!("{when} {host} {what} {result} {ms}ms")),
        Level::Full => {
            let mut u = url.clone();
            u.set_query(None);
            u.set_fragment(None);
            let _ = u.set_username("");
            let _ = u.set_password(None);
            Some(format!("{when} {what} {result} {ms}ms {u}"))
        }
    }
}

/// Record one request. Never fails the caller.
pub fn log(url: &Url, what: &str, result: &str, ms: u128) {
    let Ok(guard) = STATE.lock() else { return };
    let Some(st) = guard.as_ref() else { return };
    let Some(text) = line(st.level, &iso_now(), url, what, result, ms) else {
        return;
    };
    trim_if_big(&st.path);
    if let Some(dir) = st.path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&st.path)
    {
        let _ = writeln!(f, "{text}");
    }
}

/// Keep the newest half of the file once it is over the limit.
fn trim_if_big(path: &Path) {
    let Ok(meta) = std::fs::metadata(path) else { return };
    if meta.len() <= MAX_BYTES {
        return;
    }
    if let Ok(text) = std::fs::read_to_string(path) {
        let mut cut = text.len() / 2;
        while !text.is_char_boundary(cut) {
            cut += 1;
        }
        let rest = text[cut..].split_once('\n').map(|(_, r)| r).unwrap_or("");
        let _ = std::fs::write(path, rest);
    }
}

/// The last `n` lines of the log.
pub fn tail(path: &Path, n: usize) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_parse() {
        assert_eq!(Level::parse("OFF"), Some(Level::Off));
        assert_eq!(Level::parse("full"), Some(Level::Full));
        assert_eq!(Level::parse("nonsense"), None);
    }

    #[test]
    fn minimal_has_no_path_and_full_has_no_query() {
        let u = Url::parse(
            "https://user:pw@data.example.org/api/3/action/package_search?q=secret+words&token=abc",
        )
        .unwrap();
        let m = line(Level::Minimal, "T", &u, "package_search", "ok", 12).unwrap();
        assert_eq!(m, "T data.example.org package_search ok 12ms");
        let f = line(Level::Full, "T", &u, "package_search", "ok", 12).unwrap();
        assert!(
            f.ends_with("https://data.example.org/api/3/action/package_search"),
            "{f}"
        );
        assert!(!f.contains("secret") && !f.contains("pw") && !f.contains("abc"));
        assert_eq!(line(Level::Off, "T", &u, "x", "ok", 1), None);
    }

    #[test]
    fn trims_to_newest_half() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("l");
        let row = "x".repeat(99) + "\n";
        std::fs::write(&p, row.repeat(11_000)).unwrap();
        trim_if_big(&p);
        let n = std::fs::metadata(&p).unwrap().len();
        assert!(n < 600_000 && n > 400_000, "{n}");
        assert!(std::fs::read_to_string(&p)
            .unwrap()
            .lines()
            .all(|l| l.len() == 99));
    }
}
