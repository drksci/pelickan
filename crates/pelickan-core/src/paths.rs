//! Where downloaded files go: render `files.layout` safely.
//!
//! The layout is split on `/` first and each segment rendered and sanitised
//! on its own, so a value holding a slash cannot add directories, and the
//! result always stays under the download root. Rules are the strictest of
//! Windows, macOS and Linux so a folder copied between them still works.

use std::path::{Path, PathBuf};

use crate::ckan::{Dataset, Resource};
use crate::pattern::{basename, Context, Pattern, PatternError};
use crate::template::Template;

/// Longest segment kept, in bytes (most file systems allow 255).
pub const MAX_SEGMENT_BYTES: usize = 150;

const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9",
    "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Make one path segment safe on every desktop OS.
pub fn sanitize_segment(raw: &str) -> String {
    let mut s: String = raw
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    // Trailing dots and spaces are stripped by Windows; leading spaces confuse people.
    s = s.trim_start_matches(' ').trim_end_matches(['.', ' ']).to_string();
    if s.is_empty() || s == "." || s == ".." {
        return "_".to_string();
    }
    let stem = s.split('.').next().unwrap_or_default().to_ascii_uppercase();
    if RESERVED.contains(&stem.as_str()) {
        s.insert(0, '_');
    }
    truncate_keeping_extension(&s, MAX_SEGMENT_BYTES)
}

fn truncate_keeping_extension(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let (stem, ext) = match s.rfind('.') {
        Some(i) if s.len() - i <= 12 && i > 0 => (&s[..i], &s[i..]),
        _ => (s, ""),
    };
    let mut cut = max.saturating_sub(ext.len());
    while !stem.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}{}", stem[..cut].trim_end_matches([' ', '.']), ext)
}

fn has_extension(name: &str) -> bool {
    match name.rsplit_once('.') {
        Some((stem, ext)) => {
            !stem.is_empty() && (1..=8).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric())
        }
        None => false,
    }
}

/// The saved file name for a resource: its `name`, else the last segment of
/// its URL. If the name has no extension, one is taken from the URL, else
/// from the format, so a PDF is saved as `.pdf`.
pub fn file_name(r: &Resource) -> String {
    let from_url = r.url().map(basename).filter(|s| !s.is_empty());
    let mut name = r
        .name()
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .or_else(|| from_url.clone())
        .unwrap_or_else(|| r.id().to_string());
    if !has_extension(&name) {
        let ext = from_url
            .as_deref()
            .filter(|u| has_extension(u))
            .and_then(|u| u.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()))
            .or_else(|| {
                r.format()
                    .map(|f| f.trim().to_ascii_lowercase())
                    .filter(|f| (1..=8).contains(&f.len()) && f.chars().all(|c| c.is_ascii_alphanumeric()))
            });
        if let Some(ext) = ext {
            name = format!("{name}.{ext}");
        }
    }
    sanitize_segment(&name)
}

/// Values for file patterns (layout, download URL rewrite).
pub fn file_context(t: &Template, collection_slug: &str, d: &Dataset, r: &Resource) -> Context {
    Context::new()
        .set("site.url", t.site_url())
        .set("collection.slug", collection_slug)
        .set("dataset.id", d.id())
        .set("dataset.name", d.name())
        .set("resource.id", r.id())
        .set("resource.url", r.url().unwrap_or_default())
        .set("file.name", file_name(r))
        .set("file.stem", file_stem(&file_name(r)))
        .set("file.ext", file_ext(&file_name(r)))
        .set("resource.format", r.format().unwrap_or_default())
}

/// A saved name without its extension.
pub fn file_stem(name: &str) -> String {
    if has_extension(name) {
        name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name).to_string()
    } else {
        name.to_string()
    }
}

/// A saved name's extension, lower case, without the dot; empty if none.
pub fn file_ext(name: &str) -> String {
    if has_extension(name) {
        name.rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default()
    } else {
        String::new()
    }
}

/// Render a person's own destination pattern (`get --to`) for one file.
///
/// Relative patterns go under `default_root`. An absolute pattern's leading
/// segments with no `{` are the literal root the person typed; later segments
/// are rendered and sanitised, so values can never add folders or climb out.
/// A trailing `/`, or a last segment with no `{file.name}` or `{file.stem}`, appends `{file.name}`.
pub fn override_path(layout: &str, default_root: &Path, ctx: &Context) -> Result<PathBuf, LayoutError> {
    let absolute = layout.starts_with('/');
    let mut segs: Vec<&str> = layout.split('/').filter(|s| !s.is_empty()).collect();
    let mut out;
    if absolute {
        out = PathBuf::from("/");
        while segs.first().is_some_and(|s| !s.contains('{')) {
            out.push(segs.remove(0));
        }
    } else {
        out = default_root.to_path_buf();
    }
    let mut parsed = Vec::new();
    for seg in &segs {
        parsed.push(Pattern::parse(seg)?);
    }
    let has_file = !layout.ends_with('/')
        && parsed
            .last()
            .is_some_and(|p| p.placeholders().any(|n| n == "file.name" || n == "file.stem"));
    if !has_file {
        parsed.push(Pattern::parse("{file.name}")?);
    }
    for p in &parsed {
        out.push(sanitize_segment(&p.render(ctx)?));
    }
    Ok(out)
}

/// Give a path that is already taken in a plan a `-2`, `-3` suffix before its
/// extension. `taken` collects the paths used so far.
pub fn unique_path(p: PathBuf, taken: &mut std::collections::HashSet<PathBuf>) -> PathBuf {
    if taken.insert(p.clone()) {
        return p;
    }
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if has_extension(&name) => (s.to_string(), format!(".{e}")),
        _ => (name.clone(), String::new()),
    };
    for n in 2.. {
        let cand = p.with_file_name(format!("{stem}-{n}{ext}"));
        if taken.insert(cand.clone()) {
            return cand;
        }
    }
    unreachable!()
}

#[derive(Debug, thiserror::Error)]
pub enum LayoutError {
    #[error("files.layout: {0}")]
    Pattern(#[from] PatternError),
    #[error("files.layout must be a relative path")]
    Escapes,
}

/// Render the layout for one file and join it under `root`.
pub fn layout_path(
    t: &Template,
    root: &Path,
    collection_slug: &str,
    d: &Dataset,
    r: &Resource,
) -> Result<PathBuf, LayoutError> {
    let ctx = file_context(t, collection_slug, d, r);
    let layout = t.layout();
    if layout.starts_with('/') {
        return Err(LayoutError::Escapes);
    }
    let mut out = root.to_path_buf();
    for seg in layout.split('/').filter(|s| !s.is_empty()) {
        let rendered = Pattern::parse(seg)?.render(&ctx)?;
        out.push(sanitize_segment(&rendered));
    }
    debug_assert!(out.starts_with(root));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn segments_are_safe() {
        assert_eq!(sanitize_segment("a/b\\c:d*e?f\"g<h>i|j"), "a_b_c_d_e_f_g_h_i_j");
        assert_eq!(sanitize_segment(".."), "_");
        assert_eq!(sanitize_segment("."), "_");
        assert_eq!(sanitize_segment(""), "_");
        assert_eq!(sanitize_segment("name. . "), "name");
        assert_eq!(sanitize_segment("CON"), "_CON");
        assert_eq!(sanitize_segment("con.txt"), "_con.txt");
        assert_eq!(sanitize_segment("tab\there"), "tab_here");
        let long = format!("{}.pdf", "é".repeat(200));
        let s = sanitize_segment(&long);
        assert!(s.len() <= MAX_SEGMENT_BYTES);
        assert!(s.ends_with(".pdf"));
    }

    #[test]
    fn file_names_gain_an_extension() {
        // GSQ shape: a long human name with no extension; the URL has one.
        let r = Resource(json!({
            "id": "geo-doc1",
            "name": "EPM11152, Pajingo JV, Partial relinquishment report",
            "url": "https://bucket.s3/Report%2f169600%2fDocument%2f1%2fPRO+EPM11152.pdf",
            "format": "PDF"
        }));
        assert_eq!(
            file_name(&r),
            "EPM11152, Pajingo JV, Partial relinquishment report.pdf"
        );
        let r = Resource(json!({"id": "x", "name": "Readme", "format": "TXT"}));
        assert_eq!(file_name(&r), "Readme.txt");
        let r = Resource(json!({"id": "x", "url": "https://h/a/data.csv"}));
        assert_eq!(file_name(&r), "data.csv");
        let r = Resource(json!({"id": "x", "name": "map.v2.zip"}));
        assert_eq!(file_name(&r), "map.v2.zip");
        let r = Resource(json!({"id": "x", "name": "Determinations GeoJSON", "format": "GeoJSON"}));
        assert_eq!(file_name(&r), "Determinations GeoJSON.geojson");
        let r = Resource(json!({"id": "x", "name": "NTD_SHP.zip ", "url": "https://h/NTD_SHP.zip"}));
        assert_eq!(file_name(&r), "NTD_SHP.zip");
        let r = Resource(json!({"id": "only-id"}));
        assert_eq!(file_name(&r), "only-id");
    }

    #[test]
    fn destination_override() {
        let t = Template::from_value(json!({
            "schema": 1, "id": "org.example.x", "version": "1.0.0", "name": "X",
            "site": {"url": "https://x.org"}, "hosts": {"api": ["x.org"]}
        }))
        .unwrap();
        let d = Dataset(json!({"id": "1", "name": "mines"}));
        let r = Resource(json!({"id": "r", "name": "Annual report 1901.pdf", "format": "PDF"}));
        let ctx = file_context(&t, "col", &d, &r);
        let root = Path::new("/dl/x");
        let p = |l: &str| override_path(l, root, &ctx).unwrap();
        assert_eq!(
            p("{resource.format}/"),
            Path::new("/dl/x/PDF/Annual report 1901.pdf")
        );
        assert_eq!(
            p("by-type/{file.ext}"),
            Path::new("/dl/x/by-type/pdf/Annual report 1901.pdf")
        );
        assert_eq!(
            p("{dataset.name}/{file.stem}.copy.{file.ext}"),
            Path::new("/dl/x/mines/Annual report 1901.copy.pdf")
        );
        assert_eq!(
            p("/data/mines/{dataset.name}/"),
            Path::new("/data/mines/mines/Annual report 1901.pdf")
        );
        let mut taken = std::collections::HashSet::new();
        let a = unique_path(PathBuf::from("/a/f.pdf"), &mut taken);
        let b = unique_path(PathBuf::from("/a/f.pdf"), &mut taken);
        let c = unique_path(PathBuf::from("/a/f.pdf"), &mut taken);
        assert_eq!(
            (a, b, c),
            (
                PathBuf::from("/a/f.pdf"),
                PathBuf::from("/a/f-2.pdf"),
                PathBuf::from("/a/f-3.pdf")
            )
        );
    }

    #[test]
    fn layout_cannot_leave_the_root() {
        let t = Template::from_value(json!({
            "schema": 1, "id": "org.example.x", "version": "1.0.0", "name": "X",
            "site": {"url": "https://x.org"}, "hosts": {"api": ["x.org"]},
            "files": {"layout": "{collection.slug}/{dataset.name}/{file.name}"}
        }))
        .unwrap();
        let d = Dataset(json!({"id": "1", "name": "../../etc"}));
        let r = Resource(json!({"id": "r", "name": "../passwd"}));
        let root = Path::new("/downloads");
        let p = layout_path(&t, root, "a/b", &d, &r).unwrap();
        assert!(p.starts_with(root));
        assert_eq!(p, Path::new("/downloads/a_b/.._.._etc/.._passwd"));
    }
}
