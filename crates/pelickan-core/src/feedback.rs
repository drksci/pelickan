//! In-app feedback: builds a prefilled GitHub "new issue" URL and opens it in the
//! system browser. No tokens and no API calls; the person reviews and submits the
//! issue on GitHub themselves. Only the app version, OS, architecture and the
//! portal id are included. Never paths, hostnames of private portals, or personal data.

use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};

pub const ISSUES_URL: &str = "https://github.com/drksci/pelickan/issues/new";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bug,
    Idea,
    Portal,
    Feedback,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        match s.to_ascii_lowercase().as_str() {
            "bug" => Some(Kind::Bug),
            "idea" | "feature" => Some(Kind::Idea),
            "portal" => Some(Kind::Portal),
            "feedback" | "general" => Some(Kind::Feedback),
            _ => None,
        }
    }
    /// Issue form file name under `.github/ISSUE_TEMPLATE/`.
    pub fn template(self) -> &'static str {
        match self {
            Kind::Bug => "bug_report.yml",
            Kind::Idea => "idea.yml",
            Kind::Portal => "portal_request.yml",
            Kind::Feedback => "feedback.yml",
        }
    }
    fn title(self) -> &'static str {
        match self {
            Kind::Bug => "[Bug] ",
            Kind::Idea => "[Idea] ",
            Kind::Portal => "[Portal] ",
            Kind::Feedback => "[Feedback] ",
        }
    }
}

fn enc(s: &str) -> String {
    utf8_percent_encode(s, NON_ALPHANUMERIC).to_string()
}

/// Like `enc` but leaves `- . _ ~` alone, so long text stays short in a link.
pub(crate) fn enc_compact(s: &str) -> String {
    use percent_encoding::AsciiSet;
    const KEEP: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'.')
        .remove(b'_')
        .remove(b'~');
    utf8_percent_encode(s, KEEP).to_string()
}

/// The environment line the issue forms ask for. `surface` is "cli", "tui",
/// "desktop" or "site"; `portal` is a portal id such as "gsq", if one is open.
pub fn environment(surface: &str, portal: Option<&str>) -> String {
    let mut s = format!(
        "Pelickan {} ({surface}), {} {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    if let Some(p) = portal.filter(|p| !p.is_empty()) {
        s.push_str(&format!(", portal: {p}"));
    }
    s
}

/// A prefilled `issues/new` URL. The issue forms read the `environment` field.
pub fn url(kind: Kind, surface: &str, portal: Option<&str>) -> String {
    format!(
        "{ISSUES_URL}?template={}&title={}&environment={}",
        enc(kind.template()),
        enc(kind.title().trim_end()),
        enc(&environment(surface, portal)),
    )
}

/// Opens `url` in the system browser. Returns an error message if no opener ran.
pub fn open_in_browser(url: &str) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let mut cmd = if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(url);
        c
    } else if cfg!(target_os = "windows") {
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler").arg(url);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("could not open a browser: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_is_prefilled_and_encoded() {
        let u = url(Kind::Bug, "tui", Some("gsq"));
        assert!(u.starts_with("https://github.com/drksci/pelickan/issues/new?template=bug%5Freport%2Eyml"));
        assert!(u.contains("environment=Pelickan%20"));
        assert!(u.contains("portal%3A%20gsq"));
        assert!(!u.contains(' '));
    }

    #[test]
    fn kinds_parse() {
        assert_eq!(Kind::parse("Bug"), Some(Kind::Bug));
        assert_eq!(Kind::parse("nope"), None);
    }
}
