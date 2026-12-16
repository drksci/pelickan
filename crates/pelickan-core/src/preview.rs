//! Look inside a file without downloading it.
//!
//! A preview reads as little as it can: the first 64 KiB of a text, table
//! or PDF, the directory at the end of a ZIP (by range request), and whole
//! images up to 8 MiB. Nothing is written to disk and nothing is queued.
//! Every request goes through [`fetch::resolve`], so the same host rules,
//! challenge checks and redirect checks apply as for a download.
//!
//! Front ends render the [`Peek`] model; they do not parse files. See
//! `docs/architecture.md#previews`.

use std::path::Path;
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::{header, Client, StatusCode};
use serde::Serialize;
use url::Url;

use crate::fetch::{self, FetchError, PortalSession, Resolution, SitePolicy};
use crate::{Dataset, Site};

/// How much of a text, table or PDF is read.
pub const HEAD_BYTES: u64 = 64 * 1024;
/// Largest image shown whole.
pub const IMAGE_BYTES: u64 = 8 * 1024 * 1024;
/// Largest ZIP directory read (it lists the files in the archive).
pub const DIRECTORY_BYTES: u64 = 8 * 1024 * 1024;
/// Bytes read from the end of a ZIP to find its directory.
const TAIL_BYTES: u64 = 64 * 1024;
/// Lines of text, rows of a table and files of an archive shown.
pub const TEXT_LINES: usize = 60;
pub const TABLE_ROWS: usize = 25;
pub const ARCHIVE_ENTRIES: usize = 300;
/// A preview gives up after this long.
pub const TIMEOUT: Duration = Duration::from_secs(45);

/// One file of a dataset, as a preview list shows it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FileInfo {
    /// Position in the dataset's resources: what [`peek_resource`] takes.
    pub index: usize,
    /// The name it would be saved under.
    pub name: String,
    /// Lower-case extension, or the portal's format when the name has none.
    pub ext: String,
    /// The portal's format label, as listed.
    pub format: Option<String>,
    pub size: Option<u64>,
    /// The site the file is on (host only, never a path or query).
    pub host: Option<String>,
    /// False when the file is on a site the portal does not list and the
    /// person has not allowed: it can't be previewed or got until they do.
    pub allowed: bool,
    /// False when the resource has no web link at all.
    pub linked: bool,
}

/// The files of a dataset, in the portal's order.
pub fn files(site: &Site, d: &Dataset, policy: &SitePolicy) -> Vec<FileInfo> {
    let size_field = site.template.size_field();
    d.resources()
        .iter()
        .enumerate()
        .map(|(index, r)| {
            let name = crate::paths::file_name(r);
            let format = r
                .format()
                .map(str::trim)
                .filter(|f| !f.is_empty())
                .map(str::to_string);
            let link = site.file_link(r);
            FileInfo {
                index,
                ext: hint(&name, format.as_deref()),
                format,
                size: r.size(size_field).map(|s| s.bytes()),
                host: link
                    .as_ref()
                    .and_then(|u| u.host_str().map(str::to_ascii_lowercase)),
                allowed: link.as_ref().is_some_and(|u| policy.allows(u)),
                linked: link.is_some(),
                name,
            }
        })
        .collect()
}

/// The extension to go by: the file name's, else the portal's format.
pub fn hint(name: &str, format: Option<&str>) -> String {
    let e = crate::runner::ext_of(name);
    if e != "other" {
        return e;
    }
    format
        .map(|f| f.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|f| !f.is_empty() && f.len() <= 8 && f.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or_else(|| "other".into())
}

/// One file inside an archive.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Entry {
    pub name: String,
    /// Uncompressed size.
    pub size: u64,
    pub dir: bool,
}

/// What a preview found. Tagged `kind` in JSON.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Peek {
    /// A ZIP's file list. `total` counts every entry, `entries` holds the
    /// first [`ARCHIVE_ENTRIES`]; `bytes` is the uncompressed size of every
    /// entry, or 0 when the directory was too big to read whole.
    Archive {
        entries: Vec<Entry>,
        total: usize,
        bytes: u64,
    },
    /// The first rows of a CSV or TSV. `more` when the file goes on.
    Table {
        header: Vec<String>,
        rows: Vec<Vec<String>>,
        more: bool,
    },
    /// The start of a text file.
    Text { text: String, more: bool },
    /// An image. `data` is empty when it is bigger than [`IMAGE_BYTES`].
    Image {
        mime: String,
        width: Option<u32>,
        height: Option<u32>,
        #[serde(skip)]
        data: Vec<u8>,
    },
    /// A PDF: pages are not drawn yet, only what its first bytes say.
    Pdf {
        version: Option<String>,
        pages: Option<u32>,
    },
    /// Something Pelickan can't show yet.
    Other { what: String },
}

#[derive(Debug)]
pub enum PeekError {
    Fetch(FetchError),
    /// The file answered, but not with something readable.
    Unreadable(String),
    /// The host sends only whole files, and this one is too big to read.
    NoRanges {
        size: Option<u64>,
    },
    TimedOut,
}

impl std::fmt::Display for PeekError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PeekError::Fetch(FetchError::NotResolved(Resolution::HostNotAllowed(u))) => write!(
                f,
                "this file is on {}, a site the portal doesn't list. Allow it to preview or get it",
                fetch::host_rule_for(u)
            ),
            PeekError::Fetch(FetchError::NotResolved(Resolution::Challenge { .. })) => {
                f.write_str("the site wants to check you are a person, so Pelickan left it alone")
            }
            PeekError::Fetch(FetchError::NotResolved(Resolution::Unavailable { status, .. })) => {
                write!(f, "the site refused this file (HTTP {status})")
            }
            PeekError::Fetch(e) => write!(f, "{}", fetch::redact_urls(&e.to_string())),
            PeekError::Unreadable(why) => write!(f, "couldn't read it: {why}"),
            PeekError::NoRanges { size } => write!(
                f,
                "this site only sends whole files{}, too big to look inside without getting it",
                size.map(|s| format!(" ({})", crate::space::human(s)))
                    .unwrap_or_default()
            ),
            PeekError::TimedOut => f.write_str("the site took too long to answer"),
        }
    }
}
impl std::error::Error for PeekError {}
impl From<FetchError> for PeekError {
    fn from(e: FetchError) -> Self {
        PeekError::Fetch(e)
    }
}
impl From<reqwest::Error> for PeekError {
    fn from(e: reqwest::Error) -> Self {
        PeekError::Fetch(FetchError::Http(e))
    }
}

/// Preview resource `index` of a dataset.
pub async fn peek_resource(
    client: &Client,
    site: &Site,
    d: &Dataset,
    index: usize,
    policy: &SitePolicy,
    session: Option<&PortalSession>,
) -> Result<Peek, PeekError> {
    let res = d.resources();
    let r = res
        .get(index)
        .ok_or_else(|| PeekError::Unreadable("no such file in this dataset".into()))?;
    let link = site
        .file_link(r)
        .ok_or_else(|| PeekError::Unreadable("the portal gives no web link for it".into()))?;
    let name = crate::paths::file_name(r);
    peek(client, policy, &link, session, &hint(&name, r.format())).await
}

/// Preview the file at `link`. `hint` is its extension or format.
pub async fn peek(
    client: &Client,
    policy: &SitePolicy,
    link: &Url,
    session: Option<&PortalSession>,
    hint: &str,
) -> Result<Peek, PeekError> {
    match tokio::time::timeout(TIMEOUT, peek_inner(client, policy, link, session, hint)).await {
        Ok(r) => r,
        Err(_) => Err(PeekError::TimedOut),
    }
}

async fn peek_inner(
    client: &Client,
    policy: &SitePolicy,
    link: &Url,
    session: Option<&PortalSession>,
    hint: &str,
) -> Result<Peek, PeekError> {
    let url = match fetch::resolve(client, policy, link, session).await? {
        Resolution::Ready(u) => u,
        other => return Err(FetchError::NotResolved(other).into()),
    };
    look(&Source::Web(client, url), hint).await
}

/// Preview a file already on this computer, such as one Pelickan downloaded.
/// It reads the same few parts of the file a web preview would.
pub async fn peek_file(path: &Path) -> Result<Peek, PeekError> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let hint = hint(&name, None);
    match tokio::time::timeout(TIMEOUT, look(&Source::Disk(path), &hint)).await {
        Ok(r) => r,
        Err(_) => Err(PeekError::TimedOut),
    }
}

/// Where a preview reads from.
enum Source<'a> {
    Web(&'a Client, Url),
    Disk(&'a Path),
}

async fn look(src: &Source<'_>, hint: &str) -> Result<Peek, PeekError> {
    let hint = hint.to_ascii_lowercase();
    if is_archive(&hint) {
        return archive(src).await;
    }
    let head = read(src, Some((0, HEAD_BYTES - 1)), HEAD_BYTES).await?;
    let sniffed = sniff(&head.bytes);
    match sniffed {
        Sniff::Zip => archive(src).await,
        Sniff::Pdf => Ok(pdf(&head.bytes)),
        Sniff::Image(mime) => {
            let (width, height) = dimensions(&head.bytes).unzip();
            let complete = head.total.is_some_and(|t| t <= head.bytes.len() as u64);
            let data = if complete {
                head.bytes
            } else if head.total.is_some_and(|t| t <= IMAGE_BYTES) {
                let all = read(src, None, IMAGE_BYTES).await?;
                if all.truncated {
                    Vec::new()
                } else {
                    all.bytes
                }
            } else {
                Vec::new()
            };
            Ok(Peek::Image {
                mime: mime.into(),
                width,
                height,
                data,
            })
        }
        Sniff::Text => {
            let more = head.truncated || head.total.is_some_and(|t| t > head.bytes.len() as u64);
            let text = decode(&head.bytes, more);
            Ok(match delimiter(&hint, &text) {
                Some(sep) => table(&text, sep, more),
                None => lines(&text, more),
            })
        }
        Sniff::Binary => Ok(Peek::Other {
            what: if hint == "other" {
                "a file Pelickan can't show yet".into()
            } else {
                format!(
                    "a {} file, which Pelickan can't show yet",
                    hint.to_ascii_uppercase()
                )
            },
        }),
    }
}

fn is_archive(hint: &str) -> bool {
    matches!(
        hint,
        "zip" | "kmz" | "docx" | "xlsx" | "pptx" | "odt" | "ods" | "jar"
    )
}

/// Bytes read from a URL, and the file's whole length if the server said.
struct Read {
    bytes: Vec<u8>,
    total: Option<u64>,
    /// Stopped at the cap before the body ended.
    truncated: bool,
    /// The server honoured the range.
    ranged: bool,
}

/// Read `range` (inclusive), or the last `n` bytes when the start is
/// `u64::MAX`, or the whole file; at most `cap` bytes.
async fn read(src: &Source<'_>, range: Option<(u64, u64)>, cap: u64) -> Result<Read, PeekError> {
    match src {
        Source::Web(client, url) => get(client, url, range, cap).await,
        Source::Disk(path) => read_disk(path, range, cap),
    }
}

fn read_disk(path: &Path, range: Option<(u64, u64)>, cap: u64) -> Result<Read, PeekError> {
    use std::io::{Read as _, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).map_err(FetchError::Io)?;
    let len = f.metadata().map_err(FetchError::Io)?.len();
    let (start, want) = match range {
        Some((a, n)) if a == u64::MAX => (len.saturating_sub(n), n.min(len)),
        Some((a, b)) => (a.min(len), (b + 1).min(len).saturating_sub(a)),
        None => (0, len),
    };
    let take = want.min(cap);
    f.seek(SeekFrom::Start(start)).map_err(FetchError::Io)?;
    let mut bytes = Vec::with_capacity(take as usize);
    f.take(take).read_to_end(&mut bytes).map_err(FetchError::Io)?;
    Ok(Read {
        bytes,
        total: Some(len),
        truncated: want > take,
        ranged: true,
    })
}

/// GET `url`, asking for `range` (inclusive) or the suffix `-n` when the
/// start is `u64::MAX`, and read at most `cap` bytes.
async fn get(client: &Client, url: &Url, range: Option<(u64, u64)>, cap: u64) -> Result<Read, PeekError> {
    let mut req = client
        .get(url.clone())
        .header(header::ACCEPT_ENCODING, "identity");
    if let Some((a, b)) = range {
        let v = if a == u64::MAX {
            format!("bytes=-{b}")
        } else {
            format!("bytes={a}-{b}")
        };
        req = req.header(header::RANGE, v);
    }
    let resp = req.send().await?;
    let status = resp.status();
    if !(status.is_success()) {
        if status == StatusCode::RANGE_NOT_SATISFIABLE {
            return Ok(Read {
                bytes: Vec::new(),
                total: Some(0),
                truncated: false,
                ranged: true,
            });
        }
        return Err(FetchError::Status {
            status: status.as_u16(),
            at: url.clone(),
        }
        .into());
    }
    let ranged = status == StatusCode::PARTIAL_CONTENT;
    let total = if ranged {
        resp.headers()
            .get(header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('/').next())
            .and_then(|t| t.parse().ok())
    } else {
        resp.content_length()
    };
    let mut bytes = Vec::new();
    let mut truncated = false;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        let room = (cap as usize).saturating_sub(bytes.len());
        if chunk.len() > room {
            bytes.extend_from_slice(&chunk[..room]);
            truncated = true;
            break;
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Read {
        bytes,
        total,
        truncated,
        ranged,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sniff {
    Zip,
    Pdf,
    Image(&'static str),
    Text,
    Binary,
}

fn sniff(b: &[u8]) -> Sniff {
    if b.starts_with(b"PK\x03\x04") || b.starts_with(b"PK\x05\x06") {
        return Sniff::Zip;
    }
    if b.starts_with(b"%PDF-") {
        return Sniff::Pdf;
    }
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Sniff::Image("image/png");
    }
    if b.starts_with(b"\xff\xd8\xff") {
        return Sniff::Image("image/jpeg");
    }
    if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        return Sniff::Image("image/gif");
    }
    if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        return Sniff::Image("image/webp");
    }
    let probe = &b[..b.len().min(4096)];
    if probe.contains(&0) {
        // UTF-16 text has NULs; treat it as binary rather than guess.
        return Sniff::Binary;
    }
    // Mostly printable, and valid UTF-8 apart from a cut at the end.
    let s = String::from_utf8_lossy(probe);
    let bad = s
        .chars()
        .filter(|c| *c == '\u{fffd}' || (c.is_control() && !c.is_whitespace()))
        .count();
    if bad * 50 <= s.chars().count().max(1) {
        Sniff::Text
    } else {
        Sniff::Binary
    }
}

/// Decode text, dropping a byte order mark and, when the file goes on, the
/// last line (it is probably cut).
fn decode(b: &[u8], more: bool) -> String {
    let b = b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b);
    let mut s = String::from_utf8_lossy(b).into_owned();
    if more {
        if let Some(i) = s.rfind('\n') {
            s.truncate(i);
        }
    }
    s
}

fn lines(text: &str, more: bool) -> Peek {
    let all: Vec<&str> = text.lines().collect();
    let more = more || all.len() > TEXT_LINES;
    let text = all
        .iter()
        .take(TEXT_LINES)
        .map(|l| {
            let mut l: String = l.chars().take(400).collect();
            l.truncate(l.trim_end().len());
            l
        })
        .collect::<Vec<_>>()
        .join("\n");
    Peek::Text { text, more }
}

/// The separator of a table, or None for plain text.
fn delimiter(hint: &str, text: &str) -> Option<char> {
    match hint {
        "csv" => Some(','),
        "tsv" | "tab" => Some('\t'),
        "txt" | "other" => {
            // A text file whose first lines split the same way on tabs.
            let first: Vec<&str> = text.lines().take(5).collect();
            let n = first.first()?.matches('\t').count();
            (n >= 1 && first.len() >= 2 && first.iter().all(|l| l.matches('\t').count() == n)).then_some('\t')
        }
        _ => None,
    }
}

fn table(text: &str, sep: char, more: bool) -> Peek {
    let mut rows = parse_rows(text, sep, TABLE_ROWS + 2);
    let more = more || rows.len() > TABLE_ROWS + 1;
    rows.truncate(TABLE_ROWS + 1);
    let header = if rows.is_empty() {
        Vec::new()
    } else {
        rows.remove(0)
    };
    let clip = |v: Vec<String>| v.into_iter().map(|c| c.chars().take(200).collect()).collect();
    Peek::Table {
        header: clip(header),
        rows: rows.into_iter().map(clip).collect(),
        more,
    }
}

/// Split delimited text into rows, honouring double quotes.
fn parse_rows(text: &str, sep: char, max: usize) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    cell.push('"');
                    chars.next();
                }
                '"' => quoted = false,
                c => cell.push(c),
            }
            continue;
        }
        match c {
            '"' if cell.is_empty() => quoted = true,
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
                if rows.len() >= max {
                    return rows;
                }
            }
            c if c == sep => row.push(std::mem::take(&mut cell)),
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

fn pdf(b: &[u8]) -> Peek {
    let s = String::from_utf8_lossy(b);
    let version = s
        .strip_prefix("%PDF-")
        .map(|r| {
            r.chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect::<String>()
        })
        .filter(|v| !v.is_empty());
    // A linearised PDF says its page count up front: << /Linearized 1 ... /N 38 ...
    let pages = s.find("/Linearized").and_then(|i| {
        let dict = &s[i..s.len().min(i + 400)];
        let end = dict.find(">>").unwrap_or(dict.len());
        let dict = &dict[..end];
        let j = dict.find("/N ").or_else(|| dict.find("/N\n"))?;
        dict[j + 3..]
            .trim_start()
            .split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse()
            .ok()
    });
    Peek::Pdf { version, pages }
}

/// Width and height from the first bytes of a PNG, GIF or JPEG.
fn dimensions(b: &[u8]) -> Option<(u32, u32)> {
    let be16 = |i: usize| Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]) as u32);
    let be32 = |i: usize| Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?));
    if b.starts_with(b"\x89PNG") {
        return Some((be32(16)?, be32(20)?));
    }
    if b.starts_with(b"GIF8") {
        let le = |i: usize| Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]) as u32);
        return Some((le(6)?, le(8)?));
    }
    if b.starts_with(b"\xff\xd8") {
        let mut i = 2;
        while i + 9 < b.len() {
            if b[i] != 0xff {
                return None;
            }
            let marker = b[i + 1];
            let len = be16(i + 2)? as usize;
            // SOF0..SOF15, except DHT (C4), JPG (C8) and DAC (CC).
            if (0xc0..=0xcf).contains(&marker) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
                return Some((be16(i + 7)?, be16(i + 5)?));
            }
            i += 2 + len;
        }
    }
    None
}

// ── ZIP ──────────────────────────────────────────────────────────────────

const EOCD: u32 = 0x0605_4b50;
const EOCD64: u32 = 0x0606_4b50;
const EOCD64_LOCATOR: u32 = 0x0706_4b50;
const CENTRAL: u32 = 0x0201_4b50;

fn le16(b: &[u8], i: usize) -> Option<u64> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as u64)
}
fn le32(b: &[u8], i: usize) -> Option<u64> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as u64)
}
fn le64(b: &[u8], i: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?))
}

/// Read a ZIP's directory from the end of the file.
async fn archive(src: &Source<'_>) -> Result<Peek, PeekError> {
    let tail = read(src, Some((u64::MAX, TAIL_BYTES)), DIRECTORY_BYTES).await?;
    if !tail.ranged {
        // The whole file came back. Fine if it fit under the cap.
        if tail.truncated {
            return Err(PeekError::NoRanges { size: tail.total });
        }
        return list_zip(&tail.bytes);
    }
    let total = tail
        .total
        .ok_or_else(|| PeekError::Unreadable("the site didn't say how long the file is".into()))?;
    let tail_start = total.saturating_sub(tail.bytes.len() as u64);
    let found = locate(&tail.bytes, tail_start)?;
    // The directory, from the tail if it is there, else one more range.
    let len = found.dir_size.min(DIRECTORY_BYTES);
    if found.dir_offset >= tail_start && found.dir_offset + len <= total {
        let at = (found.dir_offset - tail_start) as usize;
        let dir = &tail.bytes[at..(at + len as usize).min(tail.bytes.len())];
        return finish(dir, found.entries);
    }
    if len == 0 {
        return finish(&[], 0);
    }
    let dir = read(src, Some((found.dir_offset, found.dir_offset + len - 1)), len).await?;
    finish(&dir.bytes, found.entries)
}

#[derive(Debug, PartialEq)]
struct Located {
    entries: u64,
    dir_size: u64,
    dir_offset: u64,
}

/// Find the end-of-directory record in the last bytes of a ZIP. `base` is
/// where `tail` starts in the file.
fn locate(tail: &[u8], base: u64) -> Result<Located, PeekError> {
    let not_zip = || PeekError::Unreadable("it isn't a ZIP archive, or it is damaged".into());
    let pos = (0..tail.len().saturating_sub(21))
        .rev()
        .find(|&i| le32(tail, i) == Some(EOCD as u64))
        .ok_or_else(not_zip)?;
    let mut entries = le16(tail, pos + 10).ok_or_else(not_zip)?;
    let mut dir_size = le32(tail, pos + 12).ok_or_else(not_zip)?;
    let mut dir_offset = le32(tail, pos + 16).ok_or_else(not_zip)?;
    if entries == 0xffff || dir_size == 0xffff_ffff || dir_offset == 0xffff_ffff {
        // ZIP64: a locator just before points at the bigger record.
        let loc = pos.checked_sub(20).ok_or_else(not_zip)?;
        if le32(tail, loc) != Some(EOCD64_LOCATOR as u64) {
            return Err(not_zip());
        }
        let at = le64(tail, loc + 8).ok_or_else(not_zip)?;
        let rel = at
            .checked_sub(base)
            .map(|r| r as usize)
            .filter(|r| r + 56 <= tail.len())
            .ok_or_else(|| {
                PeekError::Unreadable("its directory is in a place Pelickan can't reach".into())
            })?;
        if le32(tail, rel) != Some(EOCD64 as u64) {
            return Err(not_zip());
        }
        entries = le64(tail, rel + 32).ok_or_else(not_zip)?;
        dir_size = le64(tail, rel + 40).ok_or_else(not_zip)?;
        dir_offset = le64(tail, rel + 48).ok_or_else(not_zip)?;
    }
    Ok(Located {
        entries,
        dir_size,
        dir_offset,
    })
}

/// List a ZIP held whole in memory.
fn list_zip(all: &[u8]) -> Result<Peek, PeekError> {
    let found = locate(all, 0)?;
    let start = found.dir_offset as usize;
    let end = (start + found.dir_size as usize).min(all.len());
    let dir = all
        .get(start..end)
        .ok_or_else(|| PeekError::Unreadable("its directory is cut short".into()))?;
    finish(dir, found.entries)
}

fn finish(dir: &[u8], declared: u64) -> Result<Peek, PeekError> {
    let (mut entries, read_all) = parse_directory(dir);
    let counted = entries.len();
    // Only a whole directory gives the whole unpacked size; 0 means unknown.
    let bytes = if read_all {
        entries.iter().map(|e| e.size).sum()
    } else {
        0
    };
    entries.truncate(ARCHIVE_ENTRIES);
    let total = if read_all {
        counted
    } else {
        declared.max(counted as u64) as usize
    };
    Ok(Peek::Archive {
        entries,
        total,
        bytes,
    })
}

/// Entries of a ZIP central directory, and whether it was read to the end.
fn parse_directory(dir: &[u8]) -> (Vec<Entry>, bool) {
    let mut out = Vec::new();
    let mut i = 0;
    while le32(dir, i) == Some(CENTRAL as u64) {
        let (Some(mut size), Some(nlen), Some(xlen), Some(clen)) = (
            le32(dir, i + 24),
            le16(dir, i + 28),
            le16(dir, i + 30),
            le16(dir, i + 32),
        ) else {
            return (out, false);
        };
        let (nlen, xlen, clen) = (nlen as usize, xlen as usize, clen as usize);
        let Some(raw) = dir.get(i + 46..i + 46 + nlen) else {
            return (out, false);
        };
        if size == 0xffff_ffff {
            // The real size is in the ZIP64 extra field (id 1), first.
            let extra = dir.get(i + 46 + nlen..i + 46 + nlen + xlen).unwrap_or(&[]);
            let mut j = 0;
            while j + 4 <= extra.len() {
                let id = le16(extra, j).unwrap_or(0);
                let n = le16(extra, j + 2).unwrap_or(0) as usize;
                if id == 1 {
                    size = le64(extra, j + 4).unwrap_or(size);
                    break;
                }
                j += 4 + n;
            }
        }
        let name = String::from_utf8_lossy(raw).replace('\\', "/");
        out.push(Entry {
            dir: name.ends_with('/'),
            name,
            size,
        });
        i += 46 + nlen + xlen + clen;
    }
    (out, i >= dir.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stored (uncompressed) ZIP with these files, built by hand.
    pub(crate) fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut body = Vec::new();
        let mut dir = Vec::new();
        for (name, data) in files {
            let off = body.len() as u32;
            let n = name.len() as u16;
            let sz = data.len() as u32;
            body.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            body.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            body.extend_from_slice(&0u32.to_le_bytes()); // crc (unchecked here)
            body.extend_from_slice(&sz.to_le_bytes());
            body.extend_from_slice(&sz.to_le_bytes());
            body.extend_from_slice(&n.to_le_bytes());
            body.extend_from_slice(&0u16.to_le_bytes());
            body.extend_from_slice(name.as_bytes());
            body.extend_from_slice(data);
            dir.extend_from_slice(&CENTRAL.to_le_bytes());
            dir.extend_from_slice(&[20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            dir.extend_from_slice(&0u32.to_le_bytes());
            dir.extend_from_slice(&sz.to_le_bytes());
            dir.extend_from_slice(&sz.to_le_bytes());
            dir.extend_from_slice(&n.to_le_bytes());
            dir.extend_from_slice(&[0; 12]); // extra, comment, disk, attrs
            dir.extend_from_slice(&off.to_le_bytes());
            dir.extend_from_slice(name.as_bytes());
        }
        let dir_off = body.len() as u32;
        let dir_len = dir.len() as u32;
        body.extend_from_slice(&dir);
        body.extend_from_slice(&EOCD.to_le_bytes());
        body.extend_from_slice(&[0, 0, 0, 0]);
        body.extend_from_slice(&(files.len() as u16).to_le_bytes());
        body.extend_from_slice(&(files.len() as u16).to_le_bytes());
        body.extend_from_slice(&dir_len.to_le_bytes());
        body.extend_from_slice(&dir_off.to_le_bytes());
        body.extend_from_slice(&0u16.to_le_bytes());
        body
    }

    #[test]
    fn zip_directory_lists_files() {
        let z = zip(&[("a/", b""), ("a/one.shp", b"12345"), ("readme.txt", b"hi")]);
        let found = locate(&z, 0).unwrap();
        assert_eq!(found.entries, 3);
        match list_zip(&z).unwrap() {
            Peek::Archive {
                entries,
                total,
                bytes,
            } => {
                assert_eq!(total, 3);
                assert_eq!(bytes, 7);
                assert!(entries[0].dir);
                assert_eq!(entries[1].name, "a/one.shp");
                assert_eq!(entries[1].size, 5);
            }
            p => panic!("{p:?}"),
        }
        // Only the tail: the directory is found relative to where it starts.
        let base = 10;
        let found = locate(&z[base..], base as u64).unwrap();
        assert_eq!(found.dir_offset as usize, z.len() - 22 - found.dir_size as usize);
    }

    #[test]
    fn sniffs_and_reads_headers() {
        assert_eq!(sniff(b"PK\x03\x04rest"), Sniff::Zip);
        assert_eq!(sniff(b"%PDF-1.7\n"), Sniff::Pdf);
        assert_eq!(sniff(b"name,value\na,1\n"), Sniff::Text);
        assert_eq!(sniff(&[0, 1, 2, 3, 0xff]), Sniff::Binary);
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&640u32.to_be_bytes());
        png.extend_from_slice(&480u32.to_be_bytes());
        assert_eq!(dimensions(&png), Some((640, 480)));
        let p = pdf(b"%PDF-1.5\n%\xe2\xe3\n1 0 obj << /Linearized 1 /L 12345 /N 38 /T 999 >> endobj");
        assert_eq!(
            p,
            Peek::Pdf {
                version: Some("1.5".into()),
                pages: Some(38)
            }
        );
    }

    #[test]
    fn tables_honour_quotes_and_cut_lines() {
        let text = decode(
            b"\xef\xbb\xbfname,note\n\"Smith, J\",\"said \"\"hi\"\"\"\nlast,cut-o",
            true,
        );
        match table(&text, ',', true) {
            Peek::Table { header, rows, more } => {
                assert_eq!(header, vec!["name", "note"]);
                assert_eq!(
                    rows,
                    vec![vec!["Smith, J".to_string(), "said \"hi\"".to_string()]]
                );
                assert!(more);
            }
            p => panic!("{p:?}"),
        }
        assert_eq!(delimiter("txt", "a\tb\n1\t2\n"), Some('\t'));
        assert_eq!(delimiter("txt", "hello there\nfriend\n"), None);
        assert_eq!(hint("Geofabric Surface Network - V2.1.1", Some("ZIP")), "zip");
        assert_eq!(hint("report.PDF", Some("zip")), "pdf");
    }
}
