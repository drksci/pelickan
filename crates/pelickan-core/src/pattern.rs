//! Placeholder patterns: `{name}` and `{name|filter|filter}` in strings.
//!
//! The set of placeholders and filters is closed ([`PLACEHOLDERS`],
//! [`FILTERS`]). There are no conditionals, loops or expressions, so a
//! template stays data. See `docs/template-schema.md#placeholders-and-filters`.

use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use std::collections::HashMap;

/// Every placeholder a pattern may use.
pub const PLACEHOLDERS: &[&str] = &[
    "value",
    "field",
    "site.url",
    "collection.slug",
    "dataset.id",
    "dataset.name",
    "resource.id",
    "resource.url",
    "file.name",
    "file.stem",
    "file.ext",
    "resource.format",
];

/// Every filter a pattern may use.
pub const FILTERS: &[&str] = &["basename", "urlencode", "uriTail", "slug", "solrQuote", "year"];

/// Characters left alone when encoding one URL path segment (RFC 3986 unreserved).
const SEGMENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PatternError {
    #[error("unclosed `{{` at byte {0}")]
    Unclosed(usize),
    #[error("stray `}}` at byte {0}")]
    Stray(usize),
    #[error("unknown placeholder `{{{0}}}`")]
    UnknownPlaceholder(String),
    #[error("unknown filter `{0}`")]
    UnknownFilter(String),
    #[error("placeholder `{{{0}}}` has no value here")]
    Missing(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Text(String),
    Var { name: String, filters: Vec<String> },
}

/// A parsed, validated pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    parts: Vec<Part>,
}

impl Pattern {
    /// Parse and check every placeholder and filter against the closed lists.
    pub fn parse(src: &str) -> Result<Pattern, PatternError> {
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut i = 0;
        while i < src.len() {
            let c = src[i..].chars().next().expect("in bounds");
            match c {
                '{' => {
                    let rest = &src[i + 1..];
                    let end = rest.find('}').ok_or(PatternError::Unclosed(i))?;
                    let inner = &rest[..end];
                    if inner.contains('{') {
                        return Err(PatternError::Unclosed(i));
                    }
                    let mut pieces = inner.split('|').map(str::trim);
                    let name = pieces.next().unwrap_or_default().to_string();
                    if !PLACEHOLDERS.contains(&name.as_str()) {
                        return Err(PatternError::UnknownPlaceholder(name));
                    }
                    let filters: Vec<String> = pieces.map(str::to_string).collect();
                    if let Some(f) = filters.iter().find(|f| !FILTERS.contains(&f.as_str())) {
                        return Err(PatternError::UnknownFilter(f.clone()));
                    }
                    if !text.is_empty() {
                        parts.push(Part::Text(std::mem::take(&mut text)));
                    }
                    parts.push(Part::Var { name, filters });
                    i += 1 + end + 1;
                }
                '}' => return Err(PatternError::Stray(i)),
                c => {
                    text.push(c);
                    i += c.len_utf8();
                }
            }
        }
        if !text.is_empty() {
            parts.push(Part::Text(text));
        }
        Ok(Pattern { parts })
    }

    /// True if the pattern holds at least one placeholder.
    pub fn has_placeholders(&self) -> bool {
        self.parts.iter().any(|p| matches!(p, Part::Var { .. }))
    }

    /// Placeholder names used, in order.
    pub fn placeholders(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().filter_map(|p| match p {
            Part::Var { name, .. } => Some(name.as_str()),
            Part::Text(_) => None,
        })
    }

    /// Render with the given values. A placeholder with no value is an error,
    /// so a template never produces a half-filled URL.
    pub fn render(&self, ctx: &Context) -> Result<String, PatternError> {
        let mut out = String::new();
        for p in &self.parts {
            match p {
                Part::Text(t) => out.push_str(t),
                Part::Var { name, filters } => {
                    let mut v = ctx
                        .get(name)
                        .ok_or_else(|| PatternError::Missing(name.clone()))?
                        .to_string();
                    for f in filters {
                        v = apply_filter(f, &v);
                    }
                    out.push_str(&v);
                }
            }
        }
        Ok(out)
    }
}

/// Values available to a pattern, by placeholder name.
#[derive(Debug, Clone, Default)]
pub struct Context {
    values: HashMap<&'static str, String>,
}

impl Context {
    pub fn new() -> Self {
        Self::default()
    }

    /// Set a value. Names outside [`PLACEHOLDERS`] are ignored.
    pub fn set(mut self, name: &str, value: impl Into<String>) -> Self {
        if let Some(key) = PLACEHOLDERS.iter().find(|p| **p == name) {
            self.values.insert(key, value.into());
        }
        self
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }
}

/// Apply one filter by name. Unknown names are rejected at parse time, so
/// here they pass the value through unchanged.
pub fn apply_filter(name: &str, v: &str) -> String {
    match name {
        "basename" => basename(v),
        "urlencode" => utf8_percent_encode(v, SEGMENT).to_string(),
        "uriTail" => uri_tail(v),
        "slug" => slug(v),
        "solrQuote" => v.replace('\\', "\\\\").replace('"', "\\\""),
        "year" => year(v),
        _ => v.to_string(),
    }
}

/// Last path segment of a URL or path, URL-decoded. Query and fragment are dropped.
pub fn basename(v: &str) -> String {
    let no_query = v.split(['?', '#']).next().unwrap_or_default();
    let seg = no_query
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default();
    let decoded = percent_decode_str(seg).decode_utf8_lossy().to_string();
    // A decoded `%2f` can still hold a slash (GSQ's S3 keys do); keep the tail.
    decoded.rsplit(['/', '\\']).next().unwrap_or_default().to_string()
}

/// Last segment of a URI after `/` or `#`.
pub fn uri_tail(v: &str) -> String {
    v.trim_end_matches(['/', '#'])
        .rsplit(['/', '#'])
        .next()
        .unwrap_or_default()
        .to_string()
}

/// Lower case ASCII words joined by `-`.
pub fn slug(v: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for c in v.chars() {
        if c.is_ascii_alphanumeric() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            pending_dash = false;
            out.push(c.to_ascii_lowercase());
        } else {
            pending_dash = true;
        }
    }
    out
}

/// Four-digit year from an ISO date, or the empty string.
pub fn year(v: &str) -> String {
    let y: String = v.trim().chars().take(4).collect();
    if y.len() == 4 && y.chars().all(|c| c.is_ascii_digit()) {
        y
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(p: &str, ctx: &Context) -> String {
        Pattern::parse(p).unwrap().render(ctx).unwrap()
    }

    #[test]
    fn plain_text_and_values() {
        let ctx = Context::new()
            .set("site.url", "https://x.org")
            .set("dataset.id", "abc");
        assert_eq!(
            render("{site.url}/dataset/{dataset.id}", &ctx),
            "https://x.org/dataset/abc"
        );
        assert_eq!(render("no placeholders", &ctx), "no placeholders");
    }

    #[test]
    fn filters_chain_left_to_right() {
        let ctx = Context::new().set("resource.url", "https://h/a/b/My%20File.pdf?x=1");
        assert_eq!(render("{resource.url|basename}", &ctx), "My File.pdf");
        assert_eq!(render("{resource.url|basename|urlencode}", &ctx), "My%20File.pdf");
        assert_eq!(render("{resource.url | basename | slug}", &ctx), "my-file-pdf");
    }

    #[test]
    fn every_filter() {
        assert_eq!(basename("https://s3/Report%2f1%2fDoc%2fa.pdf"), "a.pdf");
        assert_eq!(basename("dir/sub/"), "sub");
        assert_eq!(apply_filter("urlencode", "a b/c"), "a%20b%2Fc");
        assert_eq!(
            uri_tail("http://linked.data.gov.au/def/georesource-report/well-proposal"),
            "well-proposal"
        );
        assert_eq!(uri_tail("http://x.org/vocab#term"), "term");
        assert_eq!(uri_tail("http://x.org/a/b/"), "b");
        assert_eq!(
            slug("Well or Bore — Completion Report!"),
            "well-or-bore-completion-report"
        );
        assert_eq!(slug("  "), "");
        assert_eq!(apply_filter("solrQuote", r#"a "b" \c"#), r#"a \"b\" \\c"#);
        assert_eq!(year("2021-01-12T00:00:00"), "2021");
        assert_eq!(year("n/a"), "");
    }

    #[test]
    fn unknown_names_fail_to_parse() {
        assert_eq!(
            Pattern::parse("{dataset.title}"),
            Err(PatternError::UnknownPlaceholder("dataset.title".into()))
        );
        assert_eq!(
            Pattern::parse("{value|upper}"),
            Err(PatternError::UnknownFilter("upper".into()))
        );
        assert!(matches!(Pattern::parse("{value"), Err(PatternError::Unclosed(0))));
        assert!(matches!(Pattern::parse("a}"), Err(PatternError::Stray(1))));
        assert!(matches!(
            Pattern::parse("{{value}}"),
            Err(PatternError::Unclosed(0))
        ));
    }

    #[test]
    fn missing_value_is_an_error() {
        let p = Pattern::parse("{dataset.name}/{file.name}").unwrap();
        let ctx = Context::new().set("dataset.name", "d");
        assert_eq!(p.render(&ctx), Err(PatternError::Missing("file.name".into())));
    }

    #[test]
    fn unicode_text_survives() {
        let ctx = Context::new().set("value", "é");
        assert_eq!(render("café {value} ✓", &ctx), "café é ✓");
    }
}
