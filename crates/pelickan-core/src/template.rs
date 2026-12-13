//! Site templates: load, validate, and read with defaults.
//!
//! A template is one strict JSON file checked against
//! `schema/template.v1.json`, then against rules a JSON Schema cannot
//! express (placeholders and filters in the closed lists, the site's host
//! in `hosts.api`). Every optional field has the default the bare-URL
//! probe would pick. Reference: `docs/template-schema.md`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;
use url::Url;

use crate::pattern::Pattern;

/// The JSON Schema for schema version 1, as shipped in the repository.
pub const SCHEMA_V1: &str = include_str!("../../../schema/template.v1.json");

/// Largest template file accepted.
pub const MAX_TEMPLATE_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Template {
    pub schema: u32,
    pub id: String,
    pub version: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<Publisher>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
    pub site: SiteSection,
    pub hosts: Hosts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http: Option<HttpSection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth: Option<AuthSection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nouns: Option<Nouns>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collections: Option<Collections>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datasets: Option<Datasets>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facets: Vec<Facet>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Files>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datastore: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spatial: Option<Spatial>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub citation: Option<Citation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branding: Option<Branding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Publisher {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub official: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SiteSection {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Hosts {
    pub api: Vec<String>,
    #[serde(default)]
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct HttpSection {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_concurrent: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_interval_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct AuthSection {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Nouns {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<[String; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dataset: Option<[String; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<[String; 2]>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CollectionSource {
    Facet,
    Organizations,
    Groups,
    Tags,
    All,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Collections {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<CollectionSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<CollectionSource>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Datasets {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_fields: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Facet {
    pub field: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FieldSpec {
    pub field: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum FileLink {
    #[default]
    Url,
    DownloadUrl,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SessionMode {
    /// Plain HTTP only. A challenge is reported with "Open in browser".
    #[default]
    None,
    /// The person may clear the portal's check in a visible browser and the
    /// core reuses that session for resolve hops to `hosts.api`.
    Browser,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum DownloadUrlMode {
    Prefer,
    Fallback,
    #[default]
    Off,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Files {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<FileLink>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<SessionMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub download_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub download_url_mode: Option<DownloadUrlMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formats: Option<BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Spatial {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geometry_field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Citation {
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub institution: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Branding {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tagline: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub motd: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
}

/// One problem found by validation. `path` is a JSON pointer into the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Issue {
    pub path: String,
    pub message: String,
}

impl std::fmt::Display for Issue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.path.is_empty() {
            write!(f, "{}", self.message)
        } else {
            write!(f, "{}: {}", self.path, self.message)
        }
    }
}

/// Result of linting a template offline.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Lint {
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

impl Lint {
    pub fn ok(&self) -> bool {
        self.errors.is_empty()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum TemplateError {
    #[error("template is larger than {MAX_TEMPLATE_BYTES} bytes")]
    TooLarge,
    #[error("not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("template is invalid:\n{}", .0.iter().map(|i| format!("  - {i}")).collect::<Vec<_>>().join("\n"))]
    Invalid(Vec<Issue>),
}

fn validator() -> &'static jsonschema::Validator {
    static V: OnceLock<jsonschema::Validator> = OnceLock::new();
    V.get_or_init(|| {
        let schema: Value = serde_json::from_str(SCHEMA_V1).expect("schema is JSON");
        jsonschema::validator_for(&schema).expect("schema compiles")
    })
}

/// Validate a parsed JSON value: JSON Schema, then the rules it cannot express.
pub fn lint_value(v: &Value) -> Lint {
    let mut lint = Lint::default();
    for e in validator().iter_errors(v) {
        lint.errors.push(Issue {
            path: e.instance_path().to_string(),
            message: e.to_string(),
        });
    }
    if !lint.errors.is_empty() {
        return lint;
    }
    let t: Template = match serde_json::from_value(v.clone()) {
        Ok(t) => t,
        Err(e) => {
            lint.errors.push(Issue {
                path: String::new(),
                message: e.to_string(),
            });
            return lint;
        }
    };
    semantic_checks(&t, &mut lint);
    lint
}

/// Validate template source text. Size, JSON syntax, schema and semantics.
pub fn lint_str(src: &str) -> Lint {
    if src.len() > MAX_TEMPLATE_BYTES {
        return Lint {
            errors: vec![Issue {
                path: String::new(),
                message: TemplateError::TooLarge.to_string(),
            }],
            warnings: vec![],
        };
    }
    match serde_json::from_str::<Value>(src) {
        Ok(v) => lint_value(&v),
        Err(e) => Lint {
            errors: vec![Issue {
                path: String::new(),
                message: format!("not valid JSON: {e}"),
            }],
            warnings: vec![],
        },
    }
}

fn check_pattern(lint: &mut Lint, path: &str, src: &str, allowed: &[&str]) {
    match Pattern::parse(src) {
        Ok(p) => {
            for name in p.placeholders() {
                if !allowed.contains(&name) {
                    lint.errors.push(Issue {
                        path: path.into(),
                        message: format!("placeholder `{{{name}}}` is not available here"),
                    });
                }
            }
        }
        Err(e) => lint.errors.push(Issue {
            path: path.into(),
            message: e.to_string(),
        }),
    }
}

fn semantic_checks(t: &Template, lint: &mut Lint) {
    // site.url host must be an API host.
    match Url::parse(&t.site.url) {
        Ok(u) => {
            let host = u.host_str().unwrap_or_default().to_ascii_lowercase();
            if !t.hosts.api.iter().any(|h| h.eq_ignore_ascii_case(&host)) {
                lint.errors.push(Issue {
                    path: "/hosts/api".into(),
                    message: format!("must include the host of site.url (`{host}`)"),
                });
            }
        }
        Err(e) => lint.errors.push(Issue {
            path: "/site/url".into(),
            message: e.to_string(),
        }),
    }

    const COLLECTION: &[&str] = &["value", "field", "site.url"];
    const DATASET: &[&str] = &["site.url", "dataset.id", "dataset.name", "collection.slug"];
    const FILE: &[&str] = &[
        "site.url",
        "collection.slug",
        "dataset.id",
        "dataset.name",
        "resource.id",
        "resource.url",
        "file.name",
    ];
    if let Some(c) = &t.collections {
        for (i, l) in c.label.iter().flatten().enumerate() {
            if l.contains('{') || l.contains('}') {
                check_pattern(lint, &format!("/collections/label/{i}"), l, COLLECTION);
            }
        }
        if let Some(s) = &c.slug {
            check_pattern(lint, "/collections/slug", s, COLLECTION);
        }
        if let Some(s) = &c.filter {
            check_pattern(lint, "/collections/filter", s, COLLECTION);
        }
        if c.source == Some(CollectionSource::Facet) && c.fallback == Some(CollectionSource::Facet) {
            lint.errors.push(Issue {
                path: "/collections/fallback".into(),
                message: "cannot be `facet`".into(),
            });
        }
    }
    if let Some(f) = &t.files {
        if let Some(s) = &f.layout {
            check_pattern(lint, "/files/layout", s, FILE);
            if s.starts_with('/') || s.split('/').any(|seg| seg == ".." || seg == ".") {
                lint.errors.push(Issue {
                    path: "/files/layout".into(),
                    message: "must be a relative path without `.` or `..` segments".into(),
                });
            }
        }
        if let Some(s) = &f.download_url {
            check_pattern(lint, "/files/downloadUrl", s, FILE);
            if f.download_url_mode.unwrap_or_default() == DownloadUrlMode::Off {
                lint.warnings.push(Issue {
                    path: "/files/downloadUrlMode".into(),
                    message: "downloadUrl is set but downloadUrlMode is `off`, so it is never used".into(),
                });
            }
        }
    }
    if let Some(c) = &t.citation {
        if let Some(s) = &c.url {
            check_pattern(lint, "/citation/url", s, DATASET);
        }
    }
    for (i, f) in t.fields.iter().enumerate() {
        if f.label.is_none() {
            lint.warnings.push(Issue {
                path: format!("/fields/{i}"),
                message: format!("`{}` has no label", f.field),
            });
        }
    }
}

impl Template {
    /// Parse and fully validate. Fails on any lint error.
    pub fn from_json(src: &str) -> Result<Template, TemplateError> {
        if src.len() > MAX_TEMPLATE_BYTES {
            return Err(TemplateError::TooLarge);
        }
        let v: Value = serde_json::from_str(src)?;
        Self::from_value(v)
    }

    pub fn from_value(v: Value) -> Result<Template, TemplateError> {
        let lint = lint_value(&v);
        if !lint.ok() {
            return Err(TemplateError::Invalid(lint.errors));
        }
        Ok(serde_json::from_value(v)?)
    }

    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).expect("template serialises")
    }

    /// `site.url` without a trailing slash.
    pub fn site_url(&self) -> &str {
        self.site.url.trim_end_matches('/')
    }

    pub fn api_path(&self) -> &str {
        self.site.api_path.as_deref().unwrap_or("/api/3/action/")
    }

    /// Base URL for Action API calls, ending in `/`.
    pub fn api_base(&self) -> Url {
        let mut s = format!("{}{}", self.site_url(), self.api_path());
        if !s.ends_with('/') {
            s.push('/');
        }
        Url::parse(&s).expect("validated site url")
    }

    pub fn page_size(&self) -> u32 {
        self.http
            .as_ref()
            .and_then(|h| h.page_size)
            .unwrap_or(100)
            .clamp(1, 1000)
    }

    pub fn max_concurrent(&self) -> u32 {
        self.http
            .as_ref()
            .and_then(|h| h.max_concurrent)
            .unwrap_or(4)
            .clamp(1, 8)
    }

    pub fn min_interval_ms(&self) -> u64 {
        self.http.as_ref().and_then(|h| h.min_interval_ms).unwrap_or(0)
    }

    pub fn auth_header(&self) -> &str {
        self.auth
            .as_ref()
            .and_then(|a| a.header.as_deref())
            .unwrap_or("Authorization")
    }

    fn noun(&self, pick: fn(&Nouns) -> &Option<[String; 2]>, default: [&str; 2]) -> [String; 2] {
        self.nouns
            .as_ref()
            .and_then(|n| pick(n).clone())
            .unwrap_or_else(|| [default[0].to_string(), default[1].to_string()])
    }

    pub fn collection_noun(&self) -> [String; 2] {
        self.noun(|n| &n.collection, ["collection", "collections"])
    }

    pub fn dataset_noun(&self) -> [String; 2] {
        self.noun(|n| &n.dataset, ["dataset", "datasets"])
    }

    pub fn resource_noun(&self) -> [String; 2] {
        self.noun(|n| &n.resource, ["file", "files"])
    }

    pub fn collections_or_default(&self) -> Collections {
        self.collections.clone().unwrap_or_default()
    }

    pub fn dataset_sort(&self) -> &str {
        self.datasets
            .as_ref()
            .and_then(|d| d.sort.as_deref())
            .unwrap_or("metadata_modified desc")
    }

    pub fn files_or_default(&self) -> Files {
        self.files.clone().unwrap_or_default()
    }

    pub fn file_link(&self) -> FileLink {
        self.files.as_ref().and_then(|f| f.link).unwrap_or_default()
    }

    pub fn session_mode(&self) -> SessionMode {
        self.files.as_ref().and_then(|f| f.session).unwrap_or_default()
    }

    pub fn size_field(&self) -> &str {
        self.files
            .as_ref()
            .and_then(|f| f.size_field.as_deref())
            .unwrap_or("size")
    }

    pub fn layout(&self) -> &str {
        self.files
            .as_ref()
            .and_then(|f| f.layout.as_deref())
            .unwrap_or("{collection.slug}/{dataset.name}/{file.name}")
    }

    pub fn accent(&self) -> Option<(u8, u8, u8)> {
        let hex = self.branding.as_ref()?.accent.as_deref()?.trim_start_matches('#');
        let n = u32::from_str_radix(hex, 16).ok()?;
        Some(((n >> 16) as u8, (n >> 8) as u8, n as u8))
    }

    /// Label for a dataset field: template label, else the key.
    pub fn field_label<'a>(&'a self, key: &'a str) -> &'a str {
        self.fields
            .iter()
            .find(|f| f.field == key)
            .and_then(|f| f.label.as_deref())
            .unwrap_or(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn minimal() -> Value {
        json!({
            "schema": 1,
            "id": "org.example.portal",
            "version": "0.1.0",
            "name": "Example",
            "site": { "url": "https://data.example.org" },
            "hosts": { "api": ["data.example.org"] }
        })
    }

    #[test]
    fn minimal_template_is_valid_with_defaults() {
        let t = Template::from_value(minimal()).unwrap();
        assert_eq!(t.api_base().as_str(), "https://data.example.org/api/3/action/");
        assert_eq!(t.page_size(), 100);
        assert_eq!(t.max_concurrent(), 4);
        assert_eq!(t.file_link(), FileLink::Url);
        assert_eq!(t.session_mode(), SessionMode::None);
        assert_eq!(t.layout(), "{collection.slug}/{dataset.name}/{file.name}");
        assert_eq!(t.dataset_noun()[1], "datasets");
    }

    #[test]
    fn unknown_top_level_key_fails_but_x_keys_pass() {
        let mut v = minimal();
        v["x-note"] = json!("fine");
        assert!(lint_value(&v).ok());
        v["colections"] = json!({});
        let lint = lint_value(&v);
        assert!(!lint.ok());
    }

    #[test]
    fn missing_required_fails() {
        let mut v = minimal();
        v.as_object_mut().unwrap().remove("hosts");
        assert!(!lint_value(&v).ok());
    }

    #[test]
    fn http_site_url_is_rejected() {
        let mut v = minimal();
        v["site"]["url"] = json!("http://data.example.org");
        assert!(!lint_value(&v).ok());
        v["site"]["url"] = json!("https://data.example.org/");
        assert!(!lint_value(&v).ok(), "trailing slash");
    }

    #[test]
    fn site_host_must_be_api_host() {
        let mut v = minimal();
        v["hosts"]["api"] = json!(["other.example.org"]);
        let lint = lint_value(&v);
        assert_eq!(lint.errors[0].path, "/hosts/api");
    }

    #[test]
    fn wildcard_hosts_and_ips_are_rejected() {
        let mut v = minimal();
        v["hosts"]["files"] = json!(["*.example.org"]);
        assert!(!lint_value(&v).ok());
        v["hosts"]["files"] = json!(["10.0.0.1"]);
        assert!(!lint_value(&v).ok(), "IPv4 address");
        v["hosts"]["files"] = json!(["s3.example.com/bucket/", "files.example.org:8443"]);
        assert!(lint_value(&v).ok());
    }

    #[test]
    fn unknown_placeholder_or_filter_fails() {
        let mut v = minimal();
        v["files"] = json!({ "layout": "{dataset.title}/{file.name}" });
        assert!(!lint_value(&v).ok());
        v["files"] = json!({ "layout": "{dataset.name|upper}/{file.name}" });
        assert!(!lint_value(&v).ok());
        v["files"] = json!({ "layout": "{dataset.name|slug}/{file.name}" });
        assert!(lint_value(&v).ok());
    }

    #[test]
    fn placeholder_out_of_context_fails() {
        let mut v = minimal();
        v["collections"] = json!({ "source": "facet", "field": "f", "slug": "{file.name}" });
        let lint = lint_value(&v);
        assert!(lint
            .errors
            .iter()
            .any(|e| e.message.contains("not available here")));
    }

    #[test]
    fn layout_cannot_escape() {
        let mut v = minimal();
        v["files"] = json!({ "layout": "../{file.name}" });
        assert!(!lint_value(&v).ok());
        v["files"] = json!({ "layout": "/abs/{file.name}" });
        assert!(!lint_value(&v).ok());
    }

    #[test]
    fn facet_source_needs_field() {
        let mut v = minimal();
        v["collections"] = json!({ "source": "facet" });
        assert!(!lint_value(&v).ok());
    }

    #[test]
    fn unlabelled_field_is_a_warning() {
        let mut v = minimal();
        v["fields"] = json!([{ "field": "extra:x" }]);
        let lint = lint_value(&v);
        assert!(lint.ok());
        assert_eq!(lint.warnings.len(), 1);
    }

    #[test]
    fn round_trips() {
        let t = Template::from_value(minimal()).unwrap();
        let again = Template::from_json(&t.to_json_pretty()).unwrap();
        assert_eq!(t, again);
    }

    #[test]
    fn too_large_is_rejected() {
        let big = format!("{{\"x\":\"{}\"}}", "a".repeat(MAX_TEMPLATE_BYTES));
        assert!(matches!(Template::from_json(&big), Err(TemplateError::TooLarge)));
    }
}
