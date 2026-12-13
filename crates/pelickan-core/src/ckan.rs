//! CKAN Action API client and the records it returns.
//!
//! Reads only, by GET, on the template's API path (default
//! `/api/3/action/`), with Pelickan's own user agent. Honours the template's
//! page size, concurrency and minimum interval, and retries 429 and 503
//! with `Retry-After`. See `docs/ckan-compatibility.md`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::{header, Client as Http, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tokio::sync::{Mutex, Semaphore};
use url::Url;

use crate::USER_AGENT;

/// What went wrong talking to a portal.
#[derive(Debug, thiserror::Error)]
pub enum CkanError {
    #[error("network error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("this portal is refusing automated clients (HTTP {status} from {url})")]
    Refused { status: u16, url: String },
    #[error("the portal's firewall wants a person to confirm (HTTP {status} from {url})")]
    Challenge { status: u16, url: String },
    #[error("not found: {0}")]
    NotFound(String),
    #[error("the portal answered HTTP {status} from {url}")]
    Status { status: u16, url: String },
    #[error("the portal reported an error: {0}")]
    Api(String),
    #[error("unexpected answer from the portal: {0}")]
    Decode(String),
}

/// Most datasets one page may ask for. Portals cap this themselves; asking for
/// more only slows a small machine or a local model down.
pub const MAX_ROWS: u32 = 1000;

/// Cap text handed to an AI model or a small screen. Returns the text (cut at
/// a character boundary) and whether anything was left out, so callers can
/// say "truncated" instead of silently dropping the rest.
pub fn cap_text(s: &str, max_chars: usize) -> (String, bool) {
    match s.char_indices().nth(max_chars) {
        Some((i, _)) => (s[..i].to_string(), true),
        None => (s.to_string(), false),
    }
}

/// One page of `package_search`.
#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    pub count: u64,
    pub results: Vec<Dataset>,
    /// Facet field → items, in the portal's order.
    pub facets: Vec<(String, Vec<FacetItem>)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FacetItem {
    pub name: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub count: u64,
}

impl FacetItem {
    pub fn label(&self) -> &str {
        self.display_name
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.name)
    }
}

/// An organisation or group.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Group {
    pub name: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub package_count: Option<u64>,
}

impl Group {
    pub fn label(&self) -> &str {
        self.display_name
            .as_deref()
            .or(self.title.as_deref())
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.name)
    }
}

/// Search parameters for `package_search`.
#[derive(Debug, Clone, Default)]
pub struct Search {
    pub q: Option<String>,
    pub fq: Vec<String>,
    pub sort: Option<String>,
    pub rows: u32,
    pub start: u64,
    pub facet_fields: Vec<String>,
    pub facet_limit: Option<i32>,
    /// `minx,miny,maxx,maxy` for ckanext-spatial.
    pub bbox: Option<String>,
}

/// A dataset (CKAN "package"). The raw JSON is kept; accessors read the
/// common keys and the template's custom fields from it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(transparent)]
pub struct Dataset(pub Value);

impl Dataset {
    fn str(&self, k: &str) -> Option<&str> {
        self.0.get(k).and_then(Value::as_str).filter(|s| !s.is_empty())
    }
    pub fn id(&self) -> &str {
        self.str("id").unwrap_or_default()
    }
    pub fn name(&self) -> &str {
        self.str("name").unwrap_or_else(|| self.id())
    }
    pub fn title(&self) -> &str {
        self.str("title").unwrap_or_else(|| self.name())
    }
    pub fn notes(&self) -> Option<&str> {
        self.str("notes")
    }
    pub fn modified(&self) -> Option<&str> {
        self.str("metadata_modified")
    }
    pub fn created(&self) -> Option<&str> {
        self.str("metadata_created")
    }
    pub fn licence(&self) -> Option<&str> {
        self.str("license_title").or(self.str("license_id"))
    }
    pub fn organization(&self) -> Option<&str> {
        let o = self.0.get("organization")?;
        o.get("title")
            .or(o.get("display_name"))
            .or(o.get("name"))
            .and_then(Value::as_str)
    }
    pub fn tags(&self) -> Vec<&str> {
        self.0
            .get("tags")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|t| t.get("display_name").or(t.get("name")).and_then(Value::as_str))
                    .collect()
            })
            .unwrap_or_default()
    }
    pub fn resources(&self) -> Vec<Resource> {
        self.0
            .get("resources")
            .and_then(Value::as_array)
            .map(|a| a.iter().cloned().map(Resource).collect())
            .unwrap_or_default()
    }
    /// Distinct file formats, upper case, in first-seen order.
    pub fn formats(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for r in self.resources() {
            if let Some(f) = r.format() {
                let f = f.to_ascii_uppercase();
                if !out.contains(&f) {
                    out.push(f);
                }
            }
        }
        out
    }
    /// A field by key: top level first, then CKAN `extras` (`[{key, value}]`).
    pub fn field(&self, key: &str) -> Option<&Value> {
        if let Some(v) = self.0.get(key).filter(|v| !v.is_null()) {
            return Some(v);
        }
        self.0.get("extras")?.as_array()?.iter().find_map(|e| {
            (e.get("key").and_then(Value::as_str) == Some(key))
                .then(|| e.get("value"))
                .flatten()
        })
    }
    pub fn raw(&self) -> &Map<String, Value> {
        static EMPTY: std::sync::OnceLock<Map<String, Value>> = std::sync::OnceLock::new();
        self.0.as_object().unwrap_or_else(|| EMPTY.get_or_init(Map::new))
    }
}

/// How big a file is, if anyone says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Size {
    Exact(u64),
    /// Parsed from text such as `6.25 MB`.
    Estimate(u64),
}

impl Size {
    pub fn bytes(&self) -> u64 {
        match *self {
            Size::Exact(b) | Size::Estimate(b) => b,
        }
    }
}

/// Read a size: a number, a numeric string, or text like `6.25 MB` (an estimate).
pub fn parse_size(v: &Value) -> Option<Size> {
    match v {
        Value::Number(n) => n.as_u64().map(Size::Exact),
        Value::String(s) => {
            let s = s.trim();
            if s.is_empty() {
                return None;
            }
            if let Ok(n) = s.parse::<u64>() {
                return Some(Size::Exact(n));
            }
            let split = s
                .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
                .unwrap_or(s.len());
            let num: f64 = s[..split].replace(',', "").parse().ok()?;
            let unit = s[split..].trim().to_ascii_lowercase();
            // Portals write "MB" for binary megabytes: GSQ's "3.5 MB" PDF is
            // 3,667,519 bytes (checked 13 Dec 2026). So KB/MB/GB are read as 1024-based.
            let mult: f64 = match unit.as_str() {
                "" | "b" | "bytes" => 1.0,
                "kb" | "k" | "kib" => 1024.0,
                "mb" | "m" | "mib" => 1024.0 * 1024.0,
                "gb" | "g" | "gib" => 1024f64.powi(3),
                "tb" | "tib" => 1024f64.powi(4),
                _ => return None,
            };
            Some(Size::Estimate((num * mult).round() as u64))
        }
        _ => None,
    }
}

/// A resource (file) of a dataset.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(transparent)]
pub struct Resource(pub Value);

impl Resource {
    fn str(&self, k: &str) -> Option<&str> {
        self.0
            .get(k)
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
    }
    pub fn id(&self) -> &str {
        self.str("id").unwrap_or_default()
    }
    pub fn name(&self) -> Option<&str> {
        self.str("name")
    }
    pub fn url(&self) -> Option<&str> {
        self.str("url")
    }
    pub fn download_url(&self) -> Option<&str> {
        self.str("download_url")
    }
    pub fn format(&self) -> Option<&str> {
        self.str("format").or(self.str("resource:format"))
    }
    pub fn description(&self) -> Option<&str> {
        self.str("description").or(self.str("resource:description"))
    }
    pub fn datastore_active(&self) -> bool {
        self.0
            .get("datastore_active")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }
    /// Size from `size_field`, falling back to `size`.
    pub fn size(&self, size_field: &str) -> Option<Size> {
        self.0
            .get(size_field)
            .and_then(parse_size)
            .or_else(|| self.0.get("size").and_then(parse_size))
    }
    /// A label for lists: the name, else the last part of the URL.
    pub fn label(&self) -> String {
        self.name()
            .map(str::to_string)
            .or_else(|| self.url().map(crate::pattern::basename))
            .unwrap_or_else(|| self.id().to_string())
    }
}

/// Action API client for one site.
#[derive(Clone)]
pub struct Client {
    http: Http,
    base: Url,
    limits: Arc<Limits>,
    token: Option<(String, String)>,
}

struct Limits {
    permits: Semaphore,
    min_interval: Duration,
    last: Mutex<Option<Instant>>,
}

/// How many times a 429 or 503 is retried, and the longest wait honoured.
const RETRIES: u32 = 3;
const MAX_RETRY_WAIT: Duration = Duration::from_secs(30);

impl Client {
    /// `base` is the Action API root ending in `/`, e.g.
    /// `https://data.gov.au/data/api/3/action/`.
    pub fn new(base: Url, max_concurrent: u32, min_interval_ms: u64) -> Client {
        let http = Http::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(60))
            .connect_timeout(Duration::from_secs(15))
            .build()
            .expect("http client builds");
        Client {
            http,
            base,
            limits: Arc::new(Limits {
                permits: Semaphore::new(max_concurrent.clamp(1, 8) as usize),
                min_interval: Duration::from_millis(min_interval_ms),
                last: Mutex::new(None),
            }),
            token: None,
        }
    }

    /// Send a user's API token in `header` on every API call.
    pub fn with_token(mut self, header: &str, token: &str) -> Client {
        self.token = Some((header.to_string(), token.to_string()));
        self
    }

    pub fn base(&self) -> &Url {
        &self.base
    }

    /// Call an action with query parameters and return its `result`.
    pub async fn action(&self, name: &str, params: &[(&str, String)]) -> Result<Value, CkanError> {
        let started = Instant::now();
        let r = self.action_inner(name, params).await;
        let result = match &r {
            Ok(_) => "ok".to_string(),
            Err(CkanError::Status { status, .. }) | Err(CkanError::Refused { status, .. }) => {
                format!("http-{status}")
            }
            Err(CkanError::Challenge { .. }) => "challenge".into(),
            Err(CkanError::NotFound(_)) => "not-found".into(),
            Err(_) => "error".into(),
        };
        if let Ok(url) = self.base.join(name) {
            crate::reqlog::log(&url, name, &result, started.elapsed().as_millis());
        }
        r
    }

    async fn action_inner(&self, name: &str, params: &[(&str, String)]) -> Result<Value, CkanError> {
        let mut url = self
            .base
            .join(name)
            .map_err(|e| CkanError::Decode(e.to_string()))?;
        if !params.is_empty() {
            url.query_pairs_mut()
                .extend_pairs(params.iter().map(|(k, v)| (*k, v.as_str())));
        }
        let _permit = self.limits.permits.acquire().await.expect("semaphore open");
        let mut attempt = 0;
        loop {
            self.pace().await;
            let mut req = self
                .http
                .get(url.clone())
                .header(header::ACCEPT, "application/json");
            if let Some((h, t)) = &self.token {
                req = req.header(h.as_str(), t.as_str());
            }
            let resp = match req.send().await {
                Ok(r) => r,
                // A dropped or reset connection is retried like a 503.
                Err(e) if attempt < RETRIES && (e.is_connect() || e.is_request() || e.is_timeout()) => {
                    attempt += 1;
                    tokio::time::sleep(Duration::from_millis(500 << attempt)).await;
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            let status = resp.status();
            if (status == StatusCode::TOO_MANY_REQUESTS || status == StatusCode::SERVICE_UNAVAILABLE)
                && attempt < RETRIES
            {
                let wait = retry_after(&resp)
                    .unwrap_or(Duration::from_secs(1 << attempt))
                    .min(MAX_RETRY_WAIT);
                attempt += 1;
                tokio::time::sleep(wait).await;
                continue;
            }
            return self.decode(name, &url, resp).await;
        }
    }

    async fn pace(&self) {
        if self.limits.min_interval.is_zero() {
            return;
        }
        let mut last = self.limits.last.lock().await;
        if let Some(t) = *last {
            let since = t.elapsed();
            if since < self.limits.min_interval {
                tokio::time::sleep(self.limits.min_interval - since).await;
            }
        }
        *last = Some(Instant::now());
    }

    async fn decode(&self, name: &str, url: &Url, resp: reqwest::Response) -> Result<Value, CkanError> {
        let status = resp.status();
        let challenged = resp.headers().get("x-amzn-waf-action").is_some()
            || resp
                .headers()
                .get("cf-mitigated")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.eq_ignore_ascii_case("challenge"));
        let is_json = resp
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.contains("json"));
        let shown = redact(url);
        if challenged {
            return Err(CkanError::Challenge {
                status: status.as_u16(),
                url: shown,
            });
        }
        let body = resp.bytes().await?;
        let parsed: Option<Value> = if is_json || body.first() == Some(&b'{') {
            serde_json::from_slice(&body).ok()
        } else {
            None
        };
        match parsed {
            Some(v) if v.get("success").and_then(Value::as_bool) == Some(true) => {
                Ok(v.get("result").cloned().unwrap_or(Value::Null))
            }
            Some(v) => {
                let err = v.get("error");
                let kind = err
                    .and_then(|e| e.get("__type"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let msg = err
                    .and_then(|e| e.get("message"))
                    .and_then(Value::as_str)
                    .unwrap_or(kind)
                    .to_string();
                if status == StatusCode::NOT_FOUND || kind == "Not Found Error" {
                    Err(CkanError::NotFound(if msg.is_empty() {
                        name.to_string()
                    } else {
                        msg
                    }))
                } else if msg.is_empty() {
                    Err(CkanError::Status {
                        status: status.as_u16(),
                        url: shown,
                    })
                } else {
                    Err(CkanError::Api(msg))
                }
            }
            None => match status.as_u16() {
                401 | 403 => Err(CkanError::Refused {
                    status: status.as_u16(),
                    url: shown,
                }),
                404 => Err(CkanError::NotFound(format!("{name} (is this a CKAN portal?)"))),
                // Some portals (data.gov.au) redirect an unknown id instead of answering 404.
                300..=399 => Err(CkanError::NotFound(format!(
                    "{name}: the portal redirected instead of answering; check the name or id"
                ))),
                s if status.is_success() => Err(CkanError::Decode(format!(
                    "HTTP {s} without CKAN JSON from {shown}"
                ))),
                s => Err(CkanError::Status {
                    status: s,
                    url: shown,
                }),
            },
        }
    }

    pub async fn status_show(&self) -> Result<Value, CkanError> {
        self.action("status_show", &[]).await
    }

    pub async fn package_search(&self, s: &Search) -> Result<SearchResult, CkanError> {
        let mut p: Vec<(&str, String)> = vec![("rows", s.rows.min(MAX_ROWS).to_string())];
        if s.start > 0 {
            p.push(("start", s.start.to_string()));
        }
        if let Some(q) = s.q.as_ref().filter(|q| !q.trim().is_empty()) {
            p.push(("q", q.clone()));
        }
        let fq: Vec<&str> =
            s.fq.iter()
                .map(String::as_str)
                .filter(|f| !f.is_empty())
                .collect();
        if !fq.is_empty() {
            p.push((
                "fq",
                fq.iter()
                    .map(|f| format!("({f})"))
                    .collect::<Vec<_>>()
                    .join(" AND "),
            ));
        }
        if let Some(sort) = &s.sort {
            p.push(("sort", sort.clone()));
        }
        if !s.facet_fields.is_empty() {
            p.push((
                "facet.field",
                serde_json::to_string(&s.facet_fields).expect("json"),
            ));
            p.push(("facet.limit", s.facet_limit.unwrap_or(50).to_string()));
        }
        if let Some(b) = &s.bbox {
            p.push(("ext_bbox", b.clone()));
        }
        let r = self.action("package_search", &p).await?;
        parse_search(&r, &s.facet_fields)
    }

    pub async fn package_show(&self, id: &str) -> Result<Dataset, CkanError> {
        let r = self.action("package_show", &[("id", id.to_string())]).await?;
        if r.is_object() {
            Ok(Dataset(r))
        } else {
            Err(CkanError::Decode("package_show did not return an object".into()))
        }
    }

    /// All organisations (or groups), paged so a server cap never hides any.
    pub async fn group_like_list(&self, action: &str) -> Result<Vec<Group>, CkanError> {
        const PAGE: usize = 100;
        let mut out = Vec::new();
        loop {
            let r = self
                .action(
                    action,
                    &[
                        ("all_fields", "true".into()),
                        ("limit", PAGE.to_string()),
                        ("offset", out.len().to_string()),
                    ],
                )
                .await?;
            let page: Vec<Group> =
                serde_json::from_value(r).map_err(|e| CkanError::Decode(format!("{action}: {e}")))?;
            let n = page.len();
            out.extend(page);
            // A server may cap the page below what was asked; stop only on empty.
            if n == 0 || out.len() >= 10_000 {
                break;
            }
        }
        Ok(out)
    }

    pub async fn organization_list(&self) -> Result<Vec<Group>, CkanError> {
        self.group_like_list("organization_list").await
    }

    pub async fn group_list(&self) -> Result<Vec<Group>, CkanError> {
        self.group_like_list("group_list").await
    }

    pub async fn scheming_dataset_schema_show(&self, kind: &str) -> Result<Value, CkanError> {
        self.action("scheming_dataset_schema_show", &[("type", kind.to_string())])
            .await
    }
}

fn retry_after(resp: &reqwest::Response) -> Option<Duration> {
    resp.headers()
        .get(header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
}

/// A URL for messages: no query string, which may carry search terms.
fn redact(url: &Url) -> String {
    let mut u = url.clone();
    u.set_query(None);
    u.to_string()
}

/// Parse a `package_search` result.
pub fn parse_search(r: &Value, facet_fields: &[String]) -> Result<SearchResult, CkanError> {
    let count = r
        .get("count")
        .and_then(Value::as_u64)
        .ok_or_else(|| CkanError::Decode("package_search without count".into()))?;
    let results = r
        .get("results")
        .and_then(Value::as_array)
        .map(|a| a.iter().cloned().map(Dataset).collect())
        .unwrap_or_default();
    let mut facets = Vec::new();
    let sf = r.get("search_facets").and_then(Value::as_object);
    for f in facet_fields {
        let items: Vec<FacetItem> = sf
            .and_then(|m| m.get(f))
            .and_then(|x| x.get("items"))
            .and_then(|i| serde_json::from_value(i.clone()).ok())
            .unwrap_or_default();
        let mut items = items;
        items.sort_by(|a, b| b.count.cmp(&a.count).then(a.name.cmp(&b.name)));
        facets.push((f.clone(), items));
    }
    Ok(SearchResult {
        count,
        results,
        facets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn text_caps_flag_truncation() {
        assert_eq!(cap_text("héllo", 10), ("héllo".to_string(), false));
        assert_eq!(cap_text("héllo", 2), ("hé".to_string(), true));
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_size(&json!(1234)), Some(Size::Exact(1234)));
        assert_eq!(parse_size(&json!("1234")), Some(Size::Exact(1234)));
        assert_eq!(parse_size(&json!("6.25 MB")), Some(Size::Estimate(6_553_600)));
        assert_eq!(parse_size(&json!("3.5 MB")), Some(Size::Estimate(3_670_016)));
        assert_eq!(parse_size(&json!("2 KiB")), Some(Size::Estimate(2048)));
        assert_eq!(parse_size(&json!("1,024 KB")), Some(Size::Estimate(1_048_576)));
        assert_eq!(parse_size(&json!("unknown")), None);
        assert_eq!(parse_size(&json!(null)), None);
        assert_eq!(parse_size(&json!("")), None);
    }

    #[test]
    fn dataset_fields_read_top_level_then_extras() {
        let d = Dataset(json!({
            "id": "1", "name": "n", "extra:identifier": "CR1",
            "extras": [{"key": "custom", "value": "v"}],
            "resources": [{"format": "pdf"}, {"format": "PDF"}, {"resource:format": "LAS"}]
        }));
        assert_eq!(d.field("extra:identifier"), Some(&json!("CR1")));
        assert_eq!(d.field("custom"), Some(&json!("v")));
        assert_eq!(d.field("missing"), None);
        assert_eq!(d.formats(), vec!["PDF", "LAS"]);
        assert_eq!(d.title(), "n");
    }
}
