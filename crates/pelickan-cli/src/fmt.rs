//! Small formatting helpers shared by the CLI and the TUI.

use std::time::{SystemTime, UNIX_EPOCH};

use pelickan_core::Size;

/// Bytes in binary units: `4.2 MiB`.
pub fn bytes(n: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    if n < 1024 {
        return format!("{n} B");
    }
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if v >= 100.0 {
        format!("{v:.0} {}", UNITS[i])
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

/// A size for display; estimates get a `~`.
pub fn size(s: Option<Size>) -> String {
    match s {
        Some(Size::Exact(b)) => bytes(b),
        Some(Size::Estimate(b)) => format!("~{}", bytes(b)),
        None => "—".into(),
    }
}

/// Thousands separators: `107,676`.
pub fn count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Unix seconds from an ISO 8601 timestamp as CKAN writes it (UTC, no zone).
pub fn parse_iso(s: &str) -> Option<i64> {
    let s = s.trim();
    let num = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (h, mi, se) = if s.len() >= 19 {
        (num(11, 13)?, num(14, 16)?, num(17, 19)?)
    } else {
        (0, 0, 0)
    };
    Some(days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + se)
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// `3h`, `2d`, `5w`, or the date for anything older than a year.
pub fn ago(iso: Option<&str>) -> String {
    let Some(iso) = iso else { return "—".into() };
    let Some(t) = parse_iso(iso) else {
        return iso.chars().take(10).collect();
    };
    let secs = (now() - t).max(0);
    match secs {
        s if s < 60 => "now".into(),
        s if s < 3600 => format!("{}m", s / 60),
        s if s < 86_400 => format!("{}h", s / 3600),
        s if s < 14 * 86_400 => format!("{}d", s / 86_400),
        s if s < 365 * 86_400 => format!("{}w", s / (7 * 86_400)),
        _ => iso.chars().take(10).collect(),
    }
}

/// Shorten to `max` characters with an ellipsis.
pub fn truncate(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Shorten to `max` characters keeping both ends (`Annual Rep…for 1905.pdf`),
/// so names that differ only near the end stay distinguishable.
pub fn truncate_middle(s: &str, max: usize) -> String {
    let s = s.trim();
    let n = s.chars().count();
    if n <= max {
        return s.to_string();
    }
    let keep = max.saturating_sub(1);
    let tail = keep / 2;
    let head = keep - tail;
    let a: String = s.chars().take(head).collect();
    let b: String = s.chars().skip(n - tail).collect();
    format!("{a}…{b}")
}

/// Collapse whitespace and drop Markdown-ish noise for one-line display.
pub fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(bytes(512), "512 B");
        assert_eq!(bytes(4_404_019), "4.2 MiB");
        assert_eq!(bytes(310 * 1024 * 1024 * 1024), "310 GiB");
        assert_eq!(count(107_676), "107,676");
        assert_eq!(count(12), "12");
        assert_eq!(truncate("abcdef", 4), "abc…");
        assert_eq!(truncate_middle("abcdefgh", 5), "ab…gh");
        assert_eq!(truncate_middle("abc", 5), "abc");
        let a = truncate_middle("Annual Report of the Department of Mines for 1905.pdf", 24);
        let b = truncate_middle("Annual Report of the Department of Mines for 1906.pdf", 24);
        assert_ne!(a, b);
        assert_eq!(parse_iso("1970-01-02T00:00:01.123"), Some(86_401));
        assert_eq!(parse_iso("2000-03-01"), Some(951_868_800));
        assert_eq!(size(Some(Size::Estimate(3_670_016))), "~3.5 MiB");
    }
}
