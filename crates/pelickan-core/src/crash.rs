//! Crash capture: a panic hook that saves an anonymous report locally, the
//! next-launch "send it?" flow and the counters behind safe mode.
//!
//! Nothing is ever sent from here. A report is a JSON file under `crashes/` in
//! the data folder; sending means opening a prefilled GitHub issue in the
//! browser that the person reviews and submits. Spec: `docs/specs/crash-reports.md`.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::feedback::{enc_compact, ISSUES_URL};

/// Crashes in a row (without a clean exit between) that trigger safe mode.
pub const SAFE_AFTER: u32 = 2;
const MAX_REPORTS: usize = 10;
const MAX_FRAMES: usize = 15;
const MAX_LOG: usize = 8;
/// Keeps the issue link well under GitHub's URL limit.
const MAX_URL: usize = 7000;

// ── scrubbing ───────────────────────────────────────────────────────────────

/// Removes anything that could identify a person or their data from text taken
/// from a panic or the log: file paths become crate-relative (or `<path>`),
/// URLs become `<url>`, e-mail addresses `<email>`, double-quoted strings
/// `<text>`, and the account name is masked.
pub fn scrub(s: &str) -> String {
    let mut out = s
        .lines()
        .map(|line| {
            redact_quotes(line)
                .split(' ')
                .map(scrub_token)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n");
    for var in ["USER", "USERNAME", "LOGNAME"] {
        if let Ok(u) = std::env::var(var) {
            if u.len() >= 3 {
                out = out.replace(&u, "<user>");
            }
        }
    }
    out
}

/// `"anything"` becomes `"<text>"`: error values often carry file names.
fn redact_quotes(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut inside = false;
    let mut prev = '\0';
    for c in line.chars() {
        if c == '"' && prev != '\\' {
            if !inside {
                out.push_str("\"<text>");
            }
            if inside {
                out.push('"');
            }
            inside = !inside;
        } else if !inside {
            out.push(c);
        }
        prev = c;
    }
    if inside {
        out.push('"');
    }
    out
}

fn scrub_token(tok: &str) -> String {
    let is_wrap = |c: char| matches!(c, '(' | ')' | '[' | ']' | '<' | '>' | '`' | '\'' | ',' | ';');
    let start = tok.len() - tok.trim_start_matches(is_wrap).len();
    let core_end = tok.trim_end_matches(is_wrap).len().max(start);
    let (pre, core, post) = (&tok[..start], &tok[start..core_end], &tok[core_end..]);
    let new = if core.contains("://") {
        "<url>".to_string()
    } else if core.contains('@') && core.rsplit('@').next().is_some_and(|d| d.contains('.')) {
        "<email>".to_string()
    } else if looks_like_path(core) {
        scrub_path(core)
    } else {
        core.to_string()
    };
    format!("{pre}{new}{post}")
}

fn looks_like_path(s: &str) -> bool {
    let b = s.as_bytes();
    s.starts_with('/')
        || s.starts_with("~/")
        || s.starts_with("\\\\")
        || (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/'))
}

/// A path as `crates/...` for our own code, `crate-1.2.3/src/...` for a
/// dependency, `rustc/library/...` for the standard library, else `<path>`.
/// A trailing `:line:col` is kept.
pub fn scrub_path(p: &str) -> String {
    let mut path = p.replace('\\', "/");
    let mut suffix = String::new();
    while let Some(i) = path.rfind(':') {
        let tail = &path[i + 1..];
        if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) {
            suffix.insert_str(0, &path[i..]);
            path.truncate(i);
        } else {
            break;
        }
    }
    let rel = if let Some(i) = path.find("crates/") {
        path[i..].to_string()
    } else if let Some(i) = path.find("apps/") {
        path[i..].to_string()
    } else if let Some(i) = path.find("/rustc/") {
        let rest = &path[i + "/rustc/".len()..];
        format!("rustc/{}", rest.split_once('/').map_or("", |x| x.1))
    } else if let Some(i) = path.find("/registry/src/") {
        let rest = &path[i + "/registry/src/".len()..];
        rest.split_once('/')
            .map_or("<path>".to_string(), |x| x.1.to_string())
    } else {
        "<path>".to_string()
    };
    format!("{rel}{suffix}")
}

// ── the report ──────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Report {
    pub version: String,
    pub os: String,
    pub arch: String,
    /// "tui", "cli" or "desktop".
    pub surface: String,
    pub unix_time: u64,
    pub message: String,
    pub location: Option<String>,
    pub backtrace: Vec<String>,
    pub log: Vec<String>,
}

impl Report {
    /// Builds a scrubbed report. `raw_backtrace` is `Backtrace`'s text.
    pub fn new(
        surface: &str,
        message: &str,
        location: Option<&str>,
        raw_backtrace: &str,
        log: Vec<String>,
    ) -> Report {
        let mut msg = scrub(message);
        if msg.chars().count() > 300 {
            msg = msg.chars().take(300).collect::<String>() + "…";
        }
        Report {
            version: env!("CARGO_PKG_VERSION").to_string(),
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            surface: surface.to_string(),
            unix_time: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            message: msg,
            location: location.map(scrub_path),
            backtrace: scrub_backtrace(raw_backtrace),
            log: log
                .into_iter()
                .rev()
                .take(MAX_LOG)
                .rev()
                .map(|l| scrub(&l))
                .collect(),
        }
    }

    /// The environment line, the same shape as the other issue forms use.
    pub fn environment(&self) -> String {
        format!(
            "Pelickan {} ({}), {} {}",
            self.version, self.surface, self.os, self.arch
        )
    }

    /// Exactly the text that goes into the issue. Shown to the person first.
    pub fn issue_body(&self) -> String {
        let mut s = format!("Panic: {}\n", self.message);
        if let Some(l) = &self.location {
            s.push_str(&format!("Location: {l}\n"));
        }
        s.push_str("\nBacktrace:\n");
        if self.backtrace.is_empty() {
            s.push_str("  (none captured)\n");
        }
        for f in &self.backtrace {
            s.push_str(&format!("  {f}\n"));
        }
        if !self.log.is_empty() {
            s.push_str("\nRecent events:\n");
            for l in &self.log {
                s.push_str(&format!("  {l}\n"));
            }
        }
        s
    }

    /// A prefilled bug issue (with the `crash` label) for the browser.
    pub fn issue_url(&self) -> String {
        let build = |r: &Report| {
            format!(
                "{ISSUES_URL}?template=crash_report.yml&labels=crash&title={}&environment={}&report={}",
                enc_compact(&format!(
                    "[Crash] {}",
                    r.message.lines().next().unwrap_or("panic")
                )),
                enc_compact(&r.environment()),
                enc_compact(&format!("```text\n{}```", r.issue_body())),
            )
        };
        let mut r = self.clone();
        let mut url = build(&r);
        // Drop the oldest context first until the link fits.
        while url.len() > MAX_URL && (!r.log.is_empty() || r.backtrace.len() > 3) {
            if !r.log.is_empty() {
                r.log.remove(0);
            } else {
                r.backtrace.pop();
            }
            url = build(&r);
        }
        url
    }
}

/// Keeps our own and dependency frames, drops runtime plumbing, strips hashes.
fn scrub_backtrace(raw: &str) -> Vec<String> {
    let skip = |sym: &str| {
        [
            "std::",
            "core::",
            "alloc::",
            "<std::",
            "<core::",
            "<alloc::",
            "rust_begin_unwind",
            "__rust",
            "_start",
            "__libc",
            "start_thread",
            "clone",
            "backtrace::",
            "pelickan_core::crash::",
        ]
        .iter()
        .any(|p| sym.starts_with(p))
    };
    let mut frames: Vec<(String, Option<String>)> = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if let Some((n, sym)) = t.split_once(": ") {
            if n.bytes().all(|b| b.is_ascii_digit()) && !n.is_empty() {
                let sym = match sym.rfind("::h") {
                    Some(i) if sym[i + 3..].len() == 16 => &sym[..i],
                    _ => sym,
                };
                frames.push((sym.to_string(), None));
                continue;
            }
        }
        if let Some(loc) = t.strip_prefix("at ") {
            if let Some(last) = frames.last_mut() {
                last.1 = Some(scrub_path(loc));
            }
        }
    }
    frames
        .into_iter()
        .filter(|(s, l)| {
            !skip(s)
                && (s.contains("pelickan")
                    || l.as_deref()
                        .is_some_and(|l| l.starts_with("crates/") || l.starts_with("apps/")))
        })
        .take(MAX_FRAMES)
        .map(|(s, l)| match l {
            Some(l) => format!("{} ({l})", scrub(&s)),
            None => scrub(&s),
        })
        .collect()
}

// ── breadcrumbs ─────────────────────────────────────────────────────────────

static LOG: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static START: Mutex<Option<Instant>> = Mutex::new(None);

/// Records a short, non-identifying event ("open site", "queue resumed") for the
/// "recent events" in a crash report. Never pass a path, URL or file name; the
/// text is scrubbed anyway. Only the last few are kept, in memory.
pub fn note(event: &str) {
    let secs = {
        let mut s = START.lock().unwrap_or_else(|e| e.into_inner());
        s.get_or_insert_with(Instant::now).elapsed().as_secs()
    };
    let mut line: String = scrub(event).chars().take(120).collect();
    line = format!("+{secs}s {line}");
    let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
    if log.len() >= 32 {
        log.pop_front();
    }
    log.push_back(line);
}

fn recent_log() -> Vec<String> {
    LOG.lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .cloned()
        .collect()
}

// ── files: reports and state ────────────────────────────────────────────────

pub fn crashes_dir(data: &Path) -> PathBuf {
    data.join("crashes")
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    /// Crashes since the last clean exit, per surface.
    #[serde(default)]
    streaks: BTreeMap<String, u32>,
    /// "Don't ask again": reports are still saved, never offered.
    #[serde(default)]
    dont_ask: bool,
}

fn read_state(data: &Path) -> State {
    std::fs::read_to_string(crashes_dir(data).join("state.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_state(data: &Path, st: &State) {
    let dir = crashes_dir(data);
    if std::fs::create_dir_all(&dir).is_ok() {
        if let Ok(s) = serde_json::to_string_pretty(st) {
            let _ = std::fs::write(dir.join("state.json"), s);
        }
    }
}

/// Crashes on `surface` since it last exited cleanly.
pub fn streak(data: &Path, surface: &str) -> u32 {
    read_state(data).streaks.get(surface).copied().unwrap_or(0)
}

/// Whether the next start on `surface` should be in safe mode.
pub fn should_start_safe(data: &Path, surface: &str) -> bool {
    streak(data, surface) >= SAFE_AFTER
}

/// Call when the app quits normally: ends a crash streak.
pub fn clean_exit(data: &Path, surface: &str) {
    let mut st = read_state(data);
    if st.streaks.remove(surface).is_some() {
        write_state(data, &st);
    }
}

pub fn dont_ask(data: &Path) -> bool {
    read_state(data).dont_ask
}

pub fn set_dont_ask(data: &Path, v: bool) {
    let mut st = read_state(data);
    st.dont_ask = v;
    write_state(data, &st);
}

/// Saves a report and counts the crash. Returns the file written.
pub fn save(data: &Path, r: &Report) -> std::io::Result<PathBuf> {
    let dir = crashes_dir(data);
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("crash-{}-{}.json", r.unix_time, std::process::id()));
    std::fs::write(
        &path,
        serde_json::to_string_pretty(r).map_err(std::io::Error::other)?,
    )?;
    let mut st = read_state(data);
    *st.streaks.entry(r.surface.clone()).or_insert(0) += 1;
    write_state(data, &st);
    // Keep only the newest few files, of any status.
    let mut files = report_files(&dir, true);
    while files.len() > MAX_REPORTS {
        let _ = std::fs::remove_file(files.remove(0));
    }
    Ok(path)
}

/// Report files oldest first; `all` includes ones already answered.
fn report_files(dir: &Path, all: bool) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            n.starts_with("crash-")
                && (n.ends_with(".json") || (all && (n.ends_with(".sent") || n.ends_with(".dismissed"))))
        })
        .collect();
    v.sort();
    v
}

/// The newest report nobody has answered yet, unless the person said never ask.
pub fn unsent(data: &Path) -> Option<(PathBuf, Report)> {
    if dont_ask(data) {
        return None;
    }
    unsent_any(data)
}

/// Like [`unsent`] but ignores "don't ask again" (for `pelickan crash`).
pub fn unsent_any(data: &Path) -> Option<(PathBuf, Report)> {
    let p = report_files(&crashes_dir(data), false).pop()?;
    let r = serde_json::from_str(&std::fs::read_to_string(&p).ok()?).ok()?;
    Some((p, r))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Sent,
    Dismissed,
}

/// Marks every unanswered report as answered so it is not offered again.
pub fn resolve(data: &Path, answer: Answer) {
    let ext = match answer {
        Answer::Sent => "sent",
        Answer::Dismissed => "dismissed",
    };
    for p in report_files(&crashes_dir(data), false) {
        let _ = std::fs::rename(&p, p.with_extension(format!("json.{ext}")));
    }
}

// ── the panic hook ──────────────────────────────────────────────────────────

static IN_HOOK: AtomicBool = AtomicBool::new(false);

/// Installs the hook (call once, after any earlier hook). On a panic it saves a
/// report and counts the crash. When the panic is on the main thread it also
/// calls `restore` (put the terminal back) and prints a short notice; a panic in
/// a background task just saves the report, as the app may carry on.
pub fn install_hook(surface: &'static str, data: PathBuf, restore: fn()) {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = panic_message(info);
        if msg.contains("Broken pipe") || IN_HOOK.swap(true, Ordering::SeqCst) {
            prev(info);
            return;
        }
        let main = std::thread::current().name() == Some("main");
        if main {
            restore();
        }
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()));
        let bt = std::backtrace::Backtrace::force_capture().to_string();
        let report = Report::new(surface, &msg, loc.as_deref(), &bt, recent_log());
        let saved = save(&data, &report);
        if main {
            eprintln!("\nPelickan closed unexpectedly: {}", report.message);
            match saved {
                Ok(p) => eprintln!(
                    "A crash report was saved to {}.\nNothing has been sent. Start Pelickan again to review it and choose whether to send it.",
                    p.display()
                ),
                Err(_) => eprintln!("The crash report could not be saved."),
            }
        }
        IN_HOOK.store(false, Ordering::SeqCst);
    }));
}

fn panic_message(info: &std::panic::PanicHookInfo<'_>) -> String {
    let p = info.payload();
    p.downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panic".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_become_crate_relative() {
        assert_eq!(
            scrub_path("/home/alice/work/pelickan/crates/pelickan-core/src/queue.rs:12:5"),
            "crates/pelickan-core/src/queue.rs:12:5"
        );
        assert_eq!(
            scrub_path("/rustc/abc123def/library/std/src/panic.rs:1:2"),
            "rustc/library/std/src/panic.rs:1:2"
        );
        assert_eq!(
            scrub_path("/home/alice/.cargo/registry/src/index.crates.io-1949/tokio-1.40.0/src/rt.rs:9:1"),
            "tokio-1.40.0/src/rt.rs:9:1"
        );
        assert_eq!(
            scrub_path("C:\\Users\\alice\\Documents\\Pelickan\\report.pdf"),
            "<path>"
        );
        assert_eq!(
            scrub_path("/home/alice/Documents/Pelickan/gsq/cr047885.pdf"),
            "<path>"
        );
    }

    #[test]
    fn text_is_scrubbed() {
        let s = scrub(
            "failed for https://portal.example.org/dl?key=SECRET&f=a.pdf at /home/bob/x.pdf: \"cr047885.pdf\" mail me@x.org",
        );
        assert!(!s.contains("SECRET") && !s.contains("portal.example") && !s.contains("bob"));
        assert!(!s.contains("cr047885") && !s.contains("me@x.org"));
        assert!(
            s.contains("<url>") && s.contains("<path>") && s.contains("\"<text>\"") && s.contains("<email>")
        );
    }

    #[test]
    fn code_names_survive() {
        let s = scrub("called `Option::unwrap()` on a `None` value");
        assert_eq!(s, "called `Option::unwrap()` on a `None` value");
    }

    #[test]
    fn backtrace_drops_runtime_and_hashes() {
        let raw = "   0: std::panicking::begin_panic\n             at /rustc/abc/library/std/src/panicking.rs:1:1\n   1: pelickan::tui::run::h0123456789abcdef\n             at /home/alice/p/crates/pelickan-cli/src/tui/mod.rs:10:3\n   2: core::ops::function::FnOnce::call_once\n";
        let f = scrub_backtrace(raw);
        assert_eq!(
            f,
            vec!["pelickan::tui::run (crates/pelickan-cli/src/tui/mod.rs:10:3)"]
        );
    }

    #[test]
    fn report_has_no_leaks_and_url_fits() {
        let long = "x".repeat(400);
        let r = Report::new(
            "tui",
            &format!("oops {long} /home/alice/secret.pdf"),
            Some("/home/alice/p/crates/pelickan-cli/src/main.rs:5:1"),
            "",
            (0..20).map(|i| format!("event {i} https://a.b/c?d=e")).collect(),
        );
        let body = r.issue_body();
        assert!(!body.contains("alice") && !body.contains("a.b/c?d=e"));
        assert_eq!(r.log.len(), MAX_LOG);
        let u = r.issue_url();
        assert!(u.len() <= MAX_URL && u.contains("labels=crash") && u.contains("template=crash_report.yml"));
    }

    #[test]
    fn save_offer_resolve_and_safe_mode() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let mk = |t| {
            let mut r = Report::new("tui", "boom", None, "", vec![]);
            r.unix_time = t;
            r
        };
        assert!(unsent(d).is_none() && !should_start_safe(d, "tui"));
        save(d, &mk(100)).unwrap();
        assert!(!should_start_safe(d, "tui"));
        save(d, &mk(101)).unwrap();
        assert!(should_start_safe(d, "tui") && !should_start_safe(d, "cli"));
        assert_eq!(unsent(d).unwrap().1.unix_time, 101);
        resolve(d, Answer::Dismissed);
        assert!(unsent(d).is_none());
        clean_exit(d, "tui");
        assert!(!should_start_safe(d, "tui"));
        save(d, &mk(102)).unwrap();
        set_dont_ask(d, true);
        assert!(unsent(d).is_none() && unsent_any(d).is_some());
    }

    #[test]
    fn old_reports_are_pruned() {
        let dir = tempfile::tempdir().unwrap();
        for t in 0..15 {
            let mut r = Report::new("cli", "boom", None, "", vec![]);
            r.unix_time = 1000 + t;
            save(dir.path(), &r).unwrap();
        }
        assert_eq!(report_files(&crashes_dir(dir.path()), true).len(), MAX_REPORTS);
    }
}
