//! Choosing files in a bulk get: name globs, exclusions and extensions.
//!
//! Matching is against the name a file would be saved as
//! ([`crate::paths::file_name`]), so what the plan shows is what a pattern
//! sees. See `docs/specs/smart-bulk-and-viewers.md`.

/// Case-insensitive glob: `*` matches any run of characters (including none),
/// `?` matches exactly one. Everything else matches itself.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().flat_map(char::to_lowercase).collect();
    let t: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut mark) = (None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) && p[pi] != '*' {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|c| *c == '*')
}

/// Which files of a plan to keep. An empty filter keeps everything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileFilter {
    /// Keep files matching any of these globs (none given: keep all).
    pub names: Vec<String>,
    /// Drop files matching any of these globs. Wins over `names`.
    pub exclude: Vec<String>,
    /// Keep files ending in one of these extensions (leading dot optional).
    pub exts: Vec<String>,
}

impl FileFilter {
    pub fn new(names: &[String], exclude: &[String], exts: &[String]) -> FileFilter {
        let clean = |v: &[String]| -> Vec<String> {
            v.iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        };
        FileFilter {
            names: clean(names),
            exclude: clean(exclude),
            exts: clean(exts)
                .into_iter()
                .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
                .collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty() && self.exclude.is_empty() && self.exts.is_empty()
    }

    /// Whether a file saved as `saved_name` is kept.
    pub fn matches(&self, saved_name: &str) -> bool {
        if self.exclude.iter().any(|g| glob_match(g, saved_name)) {
            return false;
        }
        if !self.names.is_empty() && !self.names.iter().any(|g| glob_match(g, saved_name)) {
            return false;
        }
        if !self.exts.is_empty() {
            let ext = saved_name
                .rsplit_once('.')
                .map(|(_, e)| e.to_ascii_lowercase())
                .unwrap_or_default();
            if !self.exts.contains(&ext) {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn globs() {
        assert!(glob_match("*.pdf", "Report 1.PDF"));
        assert!(glob_match("report-????.csv", "report-2019.csv"));
        assert!(!glob_match("report-????.csv", "report-19.csv"));
        assert!(glob_match(
            "*annual*report*",
            "Dept of Mines Annual Report 1901.pdf"
        ));
        assert!(glob_match("*", ""));
        assert!(!glob_match("a*b", "acbc"));
        assert!(glob_match("a*b*c", "aXbYbZc"));
        assert!(glob_match("é*", "École.txt"));
    }

    #[test]
    fn filter_combines() {
        let f = FileFilter::new(&v(&["*annual*"]), &v(&["*draft*"]), &v(&[".PDF", "txt"]));
        assert!(f.matches("Annual report 1901.pdf"));
        assert!(!f.matches("Annual report draft.pdf"));
        assert!(!f.matches("Annual report 1901.csv"));
        assert!(!f.matches("Mining journal.pdf"));
        assert!(FileFilter::default().matches("anything"));
        assert!(FileFilter::new(&v(&[" "]), &[], &[]).is_empty());
        let e = FileFilter::new(&[], &[], &v(&["pdf"]));
        assert!(!e.matches("noext"));
    }
}
