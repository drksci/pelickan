//! Generic file fetch: resolve a resource link hop by hop, report a
//! firewall challenge instead of passing it, and download with resume.
//!
//! Promoted from `prototypes/fetch`. The flow is the same for every portal:
//!
//! 1. **Resolve** the resource link (the CKAN `url`, or `download_url` when a
//!    site template says so). Follow redirects one hop at a time, checking
//!    every hop against the site's allowed hosts. A portal session, if the
//!    person has cleared one, is sent only to the portal host it came from.
//! 2. If a hop answers with a **bot challenge**, stop and report it. Nothing
//!    here tries to pass a challenge.
//! 3. **Download** the resolved URL without cookies: stream to `.part`,
//!    resume with `Range` + `If-Range`, check the length, and re-resolve once
//!    if a short-lived signed link has expired.
//!
//! See `docs/architecture.md#file-fetch`.

use std::path::{Path, PathBuf};

use futures_util::StreamExt;
use reqwest::{header, Client, StatusCode};
use tokio::io::AsyncWriteExt;
use url::Url;

use crate::template::{SessionMode, Template};
use crate::USER_AGENT;

/// The HTTP client type used for file fetches (see [`client`]).
pub type FetchClient = Client;

const MAX_HOPS: usize = 5;

/// One allowed location: an authority (`host` or `host:port`) and an
/// optional path prefix, written `host[:port][/prefix/]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostRule {
    authority: String,
    path_prefix: String,
}

impl HostRule {
    pub fn parse(rule: &str) -> Self {
        let (authority, path) = match rule.find('/') {
            Some(i) => (&rule[..i], &rule[i..]),
            None => (rule, "/"),
        };
        HostRule {
            authority: authority.to_ascii_lowercase(),
            path_prefix: path.to_string(),
        }
    }

    pub fn matches(&self, url: &Url) -> bool {
        // HTTPS only; plain HTTP is accepted for loopback so tests can run.
        let scheme_ok = url.scheme() == "https" || (url.scheme() == "http" && is_loopback(url));
        scheme_ok && self.authority == authority(url) && url.path().starts_with(&self.path_prefix)
    }
}

fn is_loopback(url: &Url) -> bool {
    matches!(
        url.host_str(),
        Some("127.0.0.1") | Some("localhost") | Some("[::1]")
    )
}

fn authority(url: &Url) -> String {
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    match url.port() {
        Some(p) => format!("{host}:{p}"),
        None => host,
    }
}

/// What a site template declares about file access. Generic: GSQ is one
/// set of values, not a code path.
#[derive(Debug, Clone)]
pub struct SitePolicy {
    /// `hosts.api`: the portal itself. A session cookie may go only here.
    pub api_hosts: Vec<HostRule>,
    /// `hosts.files`: where file bytes may come from, including the targets
    /// of a portal's redirect (for example a signed S3 link).
    pub file_hosts: Vec<HostRule>,
    /// `files.session`: whether the portal may ask the person to clear a
    /// check in a visible browser window.
    pub session: SessionMode,
}

/// A session the person cleared in a visible window: the `Cookie` header
/// value for one portal host, as read from the webview's cookie store.
impl SitePolicy {
    /// The policy a template declares, plus file hosts the person approved
    /// for this site (a resource on an unlisted host asks once per host).
    pub fn from_template(t: &Template, approved_file_hosts: &[String]) -> SitePolicy {
        SitePolicy {
            api_hosts: t.hosts.api.iter().map(|h| HostRule::parse(h)).collect(),
            file_hosts: t
                .hosts
                .files
                .iter()
                .chain(approved_file_hosts)
                .map(|h| HostRule::parse(h))
                .collect(),
            session: t.session_mode(),
        }
    }

    /// True if this URL may be contacted for this site.
    pub fn allows(&self, url: &Url) -> bool {
        allowed(self, url)
    }
}

#[derive(Debug, Clone)]
pub struct PortalSession {
    pub authority: String,
    pub cookie_header: String,
}

impl PortalSession {
    pub fn new(host_or_authority: &str, cookie_header: impl Into<String>) -> Self {
        PortalSession {
            authority: host_or_authority.to_ascii_lowercase(),
            cookie_header: cookie_header.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChallengeKind {
    /// `x-amzn-waf-action: challenge` or `captcha` (AWS WAF).
    AwsWaf,
    /// `cf-mitigated: challenge` (Cloudflare).
    Cloudflare,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// Fetch this URL, without cookies.
    Ready(Url),
    /// A firewall wants a person. `at` is the URL to open in the visible
    /// window so the person can clear it.
    Challenge { kind: ChallengeKind, at: Url },
    /// The link (or a hop) points somewhere the template does not allow.
    HostNotAllowed(Url),
    /// The portal refused the file (401, 403, 404, 410). Not available
    /// through the API; offer "View on portal".
    Unavailable { status: u16, at: Url },
}

#[derive(Debug)]
pub enum FetchError {
    Http(reqwest::Error),
    Io(std::io::Error),
    Status {
        status: u16,
        at: Url,
    },
    /// A signed link stopped working mid-download (expired). Re-resolve.
    LinkExpired,
    LengthMismatch {
        expected: u64,
        got: u64,
    },
    BadRedirect(String),
    NotResolved(Resolution),
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::Http(e) => write!(f, "network error: {}", redact_urls(&e.to_string())),
            FetchError::Io(e) => write!(f, "file error: {e}"),
            FetchError::Status { status, at } => {
                write!(f, "HTTP {status} from {}", at.host_str().unwrap_or("?"))
            }
            FetchError::LinkExpired => write!(f, "the signed download link expired"),
            FetchError::LengthMismatch { expected, got } => {
                write!(f, "size check failed: expected {expected} bytes, got {got}")
            }
            FetchError::BadRedirect(m) => write!(f, "bad redirect: {}", redact_urls(m)),
            FetchError::NotResolved(r) => write!(f, "{r}"),
        }
    }
}

impl std::fmt::Display for Resolution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Resolution::Ready(u) => write!(f, "ready at {}", u.host_str().unwrap_or("?")),
            Resolution::Challenge { kind, .. } => write!(
                f,
                "the portal's firewall ({}) wants a person to confirm",
                match kind {
                    ChallengeKind::AwsWaf => "AWS WAF",
                    ChallengeKind::Cloudflare => "Cloudflare",
                }
            ),
            Resolution::HostNotAllowed(u) => write!(
                f,
                "this file is on a host this site does not list ({})",
                host_rule_for(u)
            ),
            Resolution::Unavailable { status, .. } => {
                write!(
                    f,
                    "not available through the API (HTTP {status}); view it on the portal"
                )
            }
        }
    }
}

/// The host rule a person would approve for this URL: `host` or `host:port`.
pub fn host_rule_for(url: &Url) -> String {
    authority(url)
}
impl std::error::Error for FetchError {}
impl From<reqwest::Error> for FetchError {
    fn from(e: reqwest::Error) -> Self {
        FetchError::Http(e)
    }
}
impl From<std::io::Error> for FetchError {
    fn from(e: std::io::Error) -> Self {
        FetchError::Io(e)
    }
}

/// HTTP client with Pelickan's own user agent and no automatic redirects:
/// every hop is checked by `resolve`.
pub fn client() -> Client {
    Client::builder()
        .user_agent(USER_AGENT)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(std::time::Duration::from_secs(20))
        .read_timeout(std::time::Duration::from_secs(60))
        .build()
        .expect("client builds")
}

fn detect_challenge(resp: &reqwest::Response) -> Option<ChallengeKind> {
    let h = resp.headers();
    if let Some(v) = h.get("x-amzn-waf-action").and_then(|v| v.to_str().ok()) {
        let v = v.to_ascii_lowercase();
        if v == "challenge" || v == "captcha" {
            return Some(ChallengeKind::AwsWaf);
        }
    }
    if let Some(v) = h.get("cf-mitigated").and_then(|v| v.to_str().ok()) {
        if v.eq_ignore_ascii_case("challenge") {
            return Some(ChallengeKind::Cloudflare);
        }
    }
    None
}

fn allowed(policy: &SitePolicy, url: &Url) -> bool {
    policy
        .api_hosts
        .iter()
        .chain(&policy.file_hosts)
        .any(|r| r.matches(url))
}

/// Follow a resource link hop by hop until it reaches bytes, a challenge,
/// a refusal or a host the template does not allow.
pub async fn resolve(
    client: &Client,
    policy: &SitePolicy,
    link: &Url,
    session: Option<&PortalSession>,
) -> Result<Resolution, FetchError> {
    let mut at = link.clone();
    for _ in 0..=MAX_HOPS {
        if !allowed(policy, &at) {
            return Ok(Resolution::HostNotAllowed(at));
        }
        // Ask for one byte: enough to see status and headers.
        let mut req = client.get(at.clone()).header(header::RANGE, "bytes=0-0");
        if let Some(s) = session {
            let is_portal = policy.api_hosts.iter().any(|r| r.matches(&at));
            if is_portal && s.authority == authority(&at) {
                req = req.header(header::COOKIE, &s.cookie_header);
            }
        }
        let resp = req.send().await?;
        if let Some(kind) = detect_challenge(&resp) {
            return Ok(Resolution::Challenge { kind, at });
        }
        let status = resp.status();
        if status.is_redirection() {
            let loc = resp
                .headers()
                .get(header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| FetchError::BadRedirect(format!("{status} without Location")))?;
            at = at
                .join(loc)
                .map_err(|e| FetchError::BadRedirect(format!("{loc}: {e}")))?;
            continue;
        }
        return Ok(match status.as_u16() {
            200 | 206 => Resolution::Ready(at),
            401 | 403 | 404 | 410 => Resolution::Unavailable {
                status: status.as_u16(),
                at,
            },
            s => return Err(FetchError::Status { status: s, at }),
        });
    }
    Err(FetchError::BadRedirect(format!("more than {MAX_HOPS} redirects")))
}

pub fn part_path(dest: &Path) -> PathBuf {
    let mut p = dest.as_os_str().to_owned();
    p.push(".part");
    PathBuf::from(p)
}

fn etag_path(dest: &Path) -> PathBuf {
    let mut p = dest.as_os_str().to_owned();
    p.push(".part.etag");
    PathBuf::from(p)
}

/// What a finished download reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Downloaded {
    pub bytes: u64,
    pub etag: Option<String>,
    pub resumed_from: u64,
}

/// Download a resolved URL to `dest`, resuming a `.part` file if one exists.
/// No cookies are sent: the resolved URL is either public or carries its
/// own signature.
pub async fn download(client: &Client, url: &Url, dest: &Path) -> Result<Downloaded, FetchError> {
    download_with_progress(client, url, dest, &mut |_| {}).await
}

/// Progress of one download: bytes on disk and the total when known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub written: u64,
    pub total: Option<u64>,
}

/// [`download`], calling `on_progress` as bytes arrive.
pub async fn download_with_progress(
    client: &Client,
    url: &Url,
    dest: &Path,
    on_progress: &mut (dyn FnMut(Progress) + Send),
) -> Result<Downloaded, FetchError> {
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let part = part_path(dest);
    let etag_file = etag_path(dest);
    let have = tokio::fs::metadata(&part).await.map(|m| m.len()).unwrap_or(0);
    let old_etag = tokio::fs::read_to_string(&etag_file).await.ok();

    let mut req = client.get(url.clone());
    if have > 0 {
        req = req.header(header::RANGE, format!("bytes={have}-"));
        if let Some(e) = &old_etag {
            // Only resume if it is still the same object.
            req = req.header(header::IF_RANGE, e.trim());
        }
    }
    let resp = req.send().await?;
    let status = resp.status();
    if status == StatusCode::FORBIDDEN || status == StatusCode::UNAUTHORIZED {
        // A signed link that worked during resolve and is now refused has
        // expired. The caller re-resolves; the .part is kept.
        return Err(FetchError::LinkExpired);
    }
    if status == StatusCode::RANGE_NOT_SATISFIABLE && have > 0 {
        // Already complete on a previous run.
        tokio::fs::rename(&part, dest).await?;
        let _ = tokio::fs::remove_file(&etag_file).await;
        return Ok(Downloaded {
            bytes: have,
            etag: old_etag,
            resumed_from: have,
        });
    }
    let (start, append) = match status {
        StatusCode::PARTIAL_CONTENT if have > 0 => (have, true),
        StatusCode::OK | StatusCode::PARTIAL_CONTENT => (0, false),
        s => {
            return Err(FetchError::Status {
                status: s.as_u16(),
                at: url.clone(),
            })
        }
    };
    let etag = resp
        .headers()
        .get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let total = total_length(&resp, start);
    if let Some(e) = &etag {
        tokio::fs::write(&etag_file, e).await?;
    }

    let mut file = if append {
        tokio::fs::OpenOptions::new().append(true).open(&part).await?
    } else {
        tokio::fs::File::create(&part).await?
    };
    let mut written = start;
    on_progress(Progress { written, total });
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        file.write_all(&chunk).await?;
        written += chunk.len() as u64;
        on_progress(Progress { written, total });
    }
    file.flush().await?;
    drop(file);

    if let Some(expected) = total {
        if expected != written {
            return Err(FetchError::LengthMismatch {
                expected,
                got: written,
            });
        }
    }
    tokio::fs::rename(&part, dest).await?;
    let _ = tokio::fs::remove_file(&etag_file).await;
    Ok(Downloaded {
        bytes: written,
        etag,
        resumed_from: if append { start } else { 0 },
    })
}

fn total_length(resp: &reqwest::Response, start: u64) -> Option<u64> {
    let h = resp.headers();
    if let Some(cr) = h.get(header::CONTENT_RANGE).and_then(|v| v.to_str().ok()) {
        // bytes a-b/total
        return cr.rsplit('/').next().and_then(|t| t.parse().ok());
    }
    h.get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .map(|len| len + start)
}

/// Resolve and download, re-resolving once if a signed link expires.
/// Returns `NotResolved` for a challenge, a refusal or a disallowed host,
/// so the caller can ask the person or offer "View on portal".
pub async fn get(
    client: &Client,
    policy: &SitePolicy,
    link: &Url,
    session: Option<&PortalSession>,
    dest: &Path,
) -> Result<Downloaded, FetchError> {
    get_with_progress(client, policy, link, session, dest, &mut |_| {}).await
}

/// [`get`] with a progress callback.
pub async fn get_with_progress(
    client: &Client,
    policy: &SitePolicy,
    link: &Url,
    session: Option<&PortalSession>,
    dest: &Path,
    on_progress: &mut (dyn FnMut(Progress) + Send),
) -> Result<Downloaded, FetchError> {
    for attempt in 0..2 {
        match resolve(client, policy, link, session).await? {
            Resolution::Ready(url) => match download_with_progress(client, &url, dest, on_progress).await {
                Err(FetchError::LinkExpired) if attempt == 0 => continue,
                // Fresh link refused again: the file itself is refused.
                Err(FetchError::LinkExpired) => {
                    return Err(FetchError::NotResolved(Resolution::Unavailable {
                        status: 403,
                        at: url,
                    }))
                }
                other => return other,
            },
            other => return Err(FetchError::NotResolved(other)),
        }
    }
    Err(FetchError::LinkExpired)
}

/// Remove query strings and fragments from every http(s) URL in `s`.
/// Signed storage links carry their credentials there, so nothing that is
/// logged, stored or shown may include them.
pub fn redact_urls(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = ["https://", "http://"].iter().filter_map(|p| rest.find(p)).min() {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let end = tail
            .find(|c: char| c.is_whitespace() || matches!(c, ')' | '"' | '\'' | '>' | '<' | ','))
            .unwrap_or(tail.len());
        let url = &tail[..end];
        match url.find(['?', '#']) {
            Some(q) => {
                out.push_str(&url[..q]);
                out.push_str("?…");
            }
            None => out.push_str(url),
        }
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

/// How hard to retry transient failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Total tries, including the first.
    pub attempts: u32,
    /// Wait before the second try; doubles each time.
    pub base: std::time::Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        RetryPolicy {
            attempts: 4,
            base: std::time::Duration::from_secs(2),
        }
    }
}

/// True for failures that often clear on their own: dropped connections,
/// timeouts, short bodies, 408/425/429 and 5xx. Refusals (401/403/404/410),
/// challenges and disk errors are not retried.
pub fn is_transient(e: &FetchError) -> bool {
    match e {
        FetchError::Http(_) | FetchError::LengthMismatch { .. } => true,
        FetchError::Status { status, .. } => matches!(status, 408 | 425 | 429 | 500 | 502 | 503 | 504),
        _ => false,
    }
}

/// [`get_with_progress`], retrying transient failures with doubling
/// backoff. A `.part` file is kept between tries, so each one resumes.
pub async fn get_with_retry(
    client: &Client,
    policy: &SitePolicy,
    link: &Url,
    session: Option<&PortalSession>,
    dest: &Path,
    on_progress: &mut (dyn FnMut(Progress) + Send),
    retry: &RetryPolicy,
) -> Result<Downloaded, FetchError> {
    let mut attempt = 0;
    loop {
        match get_with_progress(client, policy, link, session, dest, on_progress).await {
            Err(e) if is_transient(&e) && attempt + 1 < retry.attempts => {
                tokio::time::sleep(retry.base * 2u32.saturating_pow(attempt)).await;
                attempt += 1;
            }
            other => return other,
        }
    }
}

#[cfg(test)]
mod redact_tests {
    use super::*;

    #[test]
    fn signed_links_lose_their_query() {
        let s = "network error: error sending request for url (https://b.s3.amazonaws.com/a/doc.pdf?X-Amz-Signature=abc&X-Amz-Credential=k): timed out";
        let r = redact_urls(s);
        assert!(!r.contains("Signature") && !r.contains("Credential"));
        assert!(r.contains("https://b.s3.amazonaws.com/a/doc.pdf?…"));
        assert!(r.ends_with("): timed out"));
        assert_eq!(redact_urls("no url here"), "no url here");
        assert_eq!(
            redact_urls("see https://x.org/p#frag now"),
            "see https://x.org/p?… now"
        );
    }

    #[test]
    fn only_transient_errors_retry() {
        let u = Url::parse("https://x.org/").unwrap();
        assert!(is_transient(&FetchError::Status {
            status: 503,
            at: u.clone()
        }));
        assert!(is_transient(&FetchError::LengthMismatch { expected: 2, got: 1 }));
        assert!(!is_transient(&FetchError::Status { status: 404, at: u }));
        assert!(!is_transient(&FetchError::LinkExpired));
    }
}
