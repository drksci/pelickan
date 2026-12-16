//! Free space on the drive a download goes to, and when to stop for it.
//!
//! Pelickan keeps a little room spare on every drive it writes to, so a long
//! download never fills a drive to the last byte (which breaks mail, the
//! operating system and Pelickan's own queue). When a file would eat into
//! that spare room the run pauses, says how much is free, and carries on by
//! itself once there is room again.

use std::path::{Path, PathBuf};

const GIB: u64 = 1024 * 1024 * 1024;

/// For tests only: pretend every drive has this many bytes free.
pub const FAKE_FREE_ENV: &str = "PELICKAN_TEST_FREE_BYTES";

/// The nearest folder of `path` that exists (the drive may not have the
/// download's folders yet).
fn existing(path: &Path) -> Option<&Path> {
    path.ancestors().find(|p| p.exists())
}

/// Bytes free for this user on the drive that holds `path`.
pub fn free(path: &Path) -> Option<u64> {
    if let Some(n) = std::env::var(FAKE_FREE_ENV).ok().and_then(|v| v.parse().ok()) {
        return Some(n);
    }
    fs4::available_space(existing(path)?).ok()
}

/// The size of the drive that holds `path`.
pub fn total(path: &Path) -> Option<u64> {
    if std::env::var(FAKE_FREE_ENV).is_ok() {
        return Some(500 * GIB);
    }
    fs4::total_space(existing(path)?).ok()
}

/// Room Pelickan leaves spare on a drive of this size: 2%, at least 1 GB and
/// at most 10 GB.
pub fn reserve(total: u64) -> u64 {
    (total / 50).clamp(GIB, 10 * GIB)
}

/// A file that would not leave the spare room free.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Short {
    /// Bytes the file still needs.
    pub need: u64,
    /// Bytes free now.
    pub free: u64,
    /// Bytes Pelickan keeps spare on this drive.
    pub reserve: u64,
    /// The folder the file goes to (the nearest one that exists).
    pub at: PathBuf,
}

impl std::fmt::Display for Short {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "not enough space: {} free, {} needed, {} kept spare",
            human(self.free),
            human(self.need),
            human(self.reserve)
        )
    }
}

/// Is there room for `need` more bytes at `dest`, keeping the spare room?
/// Unknown free space counts as room (a network drive may not say).
pub fn check(dest: &Path, need: u64) -> Result<(), Short> {
    let Some(free) = free(dest) else { return Ok(()) };
    let reserve = total(dest).map(reserve).unwrap_or(GIB);
    if free >= need.saturating_add(reserve) {
        return Ok(());
    }
    Err(Short {
        need,
        free,
        reserve,
        at: existing(dest).unwrap_or(dest).to_path_buf(),
    })
}

/// How a plan of `need` bytes fits a drive.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Fit {
    pub need: u64,
    pub free: Option<u64>,
    pub reserve: u64,
    /// The whole plan fits and leaves the spare room.
    pub fits: bool,
}

pub fn fit(dest: &Path, need: u64) -> Fit {
    let free = free(dest);
    let reserve = total(dest).map(reserve).unwrap_or(GIB);
    Fit {
        need,
        free,
        reserve,
        fits: free.is_none_or(|f| f >= need.saturating_add(reserve)),
    }
}

/// Did writing fail because the drive is full (or over quota)?
pub fn is_disk_full(e: &std::io::Error) -> bool {
    if e.kind() == std::io::ErrorKind::StorageFull || e.kind() == std::io::ErrorKind::QuotaExceeded {
        return true;
    }
    match e.raw_os_error() {
        // ENOSPC, EDQUOT on Linux and macOS.
        #[cfg(unix)]
        Some(28) | Some(122) | Some(69) => true,
        // ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL.
        #[cfg(windows)]
        Some(112) | Some(39) => true,
        _ => false,
    }
}

/// Bytes for people: "3.2 GB".
pub fn human(b: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut u = 0;
    while v >= 1000.0 && u < UNITS.len() - 1 {
        v /= 1000.0;
        u += 1;
    }
    if u == 0 {
        format!("{b} B")
    } else if v < 10.0 {
        format!("{v:.1} {}", UNITS[u])
    } else {
        format!("{v:.0} {}", UNITS[u])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserve_is_two_percent_within_bounds() {
        assert_eq!(reserve(10 * GIB), GIB);
        assert_eq!(reserve(250 * GIB), 5 * GIB);
        assert_eq!(reserve(4000 * GIB), 10 * GIB);
    }

    #[test]
    fn disk_full_errors_are_recognised() {
        assert!(is_disk_full(&std::io::Error::from(
            std::io::ErrorKind::StorageFull
        )));
        #[cfg(unix)]
        assert!(is_disk_full(&std::io::Error::from_raw_os_error(28)));
        assert!(!is_disk_full(&std::io::Error::from(std::io::ErrorKind::NotFound)));
    }

    #[test]
    fn human_sizes() {
        assert_eq!(human(999), "999 B");
        assert_eq!(human(3_200_000_000), "3.2 GB");
        assert_eq!(human(17_000_000_000), "17 GB");
    }

    #[test]
    fn the_real_drive_answers() {
        let d = tempfile::tempdir().unwrap();
        assert!(free(&d.path().join("not/yet/here.pdf")).is_some() || std::env::var(FAKE_FREE_ENV).is_ok());
    }
}
