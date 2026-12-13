//! Bare URL: probe a portal and build the template it would get with no
//! template at all. There is one code path; "no template" means this
//! generated default ([Site templates](../../../docs/templates.md#with-no-template)).

use serde_json::{json, Value};
use url::Url;

use crate::ckan::{CkanError, Client, Search};
use crate::template::{Template, TemplateError};

/// API paths tried, in order, when the URL has no path of its own.
/// `/data/api/3/action/` is where data.gov.au mounts CKAN.
const API_PATHS: &[&str] = &[
    "/api/3/action/",
    "/data/api/3/action/",
    "/catalogue/api/3/action/",
    "/ckan/api/3/action/",
];

#[derive(Debug, thiserror::Error)]
pub enum ProbeError {
    #[error("not a usable address: {0}")]
    BadUrl(String),
    #[error("no CKAN Action API found at {0} (tried {1})")]
    NotCkan(String, String),
    #[error(transparent)]
    Ckan(#[from] CkanError),
    #[error("the generated template is invalid: {0}")]
    Template(#[from] TemplateError),
}

/// Turn what a person typed into a site URL: `https://host[/path]`, no
/// trailing slash, no query. A bare host gets `https://`.
pub fn normalise_url(input: &str) -> Result<Url, ProbeError> {
    let s = input.trim();
    let with_scheme = if s.contains("://") {
        s.to_string()
    } else {
        format!("https://{s}")
    };
    let mut u = Url::parse(&with_scheme).map_err(|e| ProbeError::BadUrl(format!("{s}: {e}")))?;
    if u.scheme() != "https" {
        return Err(ProbeError::BadUrl(format!(
            "{s}: only https:// portals are supported"
        )));
    }
    if u.host_str().is_none() {
        return Err(ProbeError::BadUrl(s.to_string()));
    }
    u.set_query(None);
    u.set_fragment(None);
    // Drop a pasted API path or dataset page back to the portal root.
    let path = u.path().to_string();
    let cut = ["/api/", "/dataset", "/organization", "/group"]
        .iter()
        .filter_map(|m| path.find(m))
        .min()
        .unwrap_or(path.len());
    let trimmed = path[..cut].trim_end_matches('/').to_string();
    u.set_path(&trimmed);
    Ok(u)
}

/// A template id from a host: `data.gov.au` → `au.gov.data`.
pub fn id_for_host(host: &str) -> String {
    let labels: Vec<String> = host
        .to_ascii_lowercase()
        .split('.')
        .rev()
        .map(|l| {
            l.chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect::<String>()
        })
        .filter(|l| !l.is_empty())
        .collect();
    let mut id = labels.join(".");
    if !id.contains('.') {
        id = format!("local.{id}");
    }
    id
}

/// Probe `input` and return the generated template.
pub async fn probe(input: &str) -> Result<Template, ProbeError> {
    let site = normalise_url(input)?;
    let site_str = site.as_str().trim_end_matches('/').to_string();
    let host = site.host_str().unwrap_or_default().to_ascii_lowercase();

    let candidates: Vec<&str> = if site.path().is_empty() || site.path() == "/" {
        API_PATHS.to_vec()
    } else {
        vec![API_PATHS[0]]
    };
    let mut found: Option<(String, Client, Value)> = None;
    let mut last_err: Option<CkanError> = None;
    for path in &candidates {
        let base = Url::parse(&format!("{site_str}{path}")).map_err(|e| ProbeError::BadUrl(e.to_string()))?;
        let client = Client::new(base, 2, 0);
        match client.status_show().await {
            Ok(status) => {
                found = Some((path.to_string(), client, status));
                break;
            }
            Err(e @ (CkanError::Refused { .. } | CkanError::Challenge { .. })) => return Err(e.into()),
            Err(e) => last_err = Some(e),
        }
    }
    let Some((api_path, client, status)) = found else {
        let _ = last_err;
        return Err(ProbeError::NotCkan(site_str, candidates.join(", ")));
    };

    let extensions: Vec<String> = status
        .get("extensions")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|e| e.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let title = status
        .get("site_title")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&host)
        .to_string();

    // Which grouping has content.
    let facets = ["organization", "groups", "tags", "res_format", "license_id"];
    let r = client
        .package_search(&Search {
            rows: 1,
            facet_fields: facets.iter().map(|s| s.to_string()).collect(),
            facet_limit: Some(5),
            ..Default::default()
        })
        .await?;
    let has = |f: &str| r.facets.iter().any(|(k, items)| k == f && !items.is_empty());
    let source = if has("organization") {
        "organizations"
    } else if has("groups") {
        "groups"
    } else {
        "all"
    };
    let first = r.results.first();
    let has_spatial = first.is_some_and(|d| d.field("spatial").is_some());
    let has_datastore = extensions.iter().any(|e| e == "datastore");

    let mut t = json!({
        "schema": 1,
        "id": id_for_host(&host),
        "version": "0.0.1",
        "name": title,
        "summary": format!("Generated by probing {site_str}"),
        "site": { "url": site_str },
        "hosts": { "api": [host], "files": [host] },
        "collections": { "source": source, "fallback": "all" },
        "facets": [
            { "field": "res_format", "label": "File type" },
            { "field": "tags", "label": "Tag" },
            { "field": "license_id", "label": "Licence" }
        ],
        "files": { "link": "url", "session": "none" }
    });
    if api_path != "/api/3/action/" {
        t["site"]["apiPath"] = json!(api_path);
    }
    if has_datastore {
        t["datastore"] = json!({ "preview": true });
    }
    if has_spatial {
        let search = if extensions.iter().any(|e| e == "spatial_query") {
            "ext_bbox"
        } else {
            "none"
        };
        t["spatial"] = json!({ "geometryField": "spatial", "search": search });
    }
    Ok(Template::from_value(t)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_normalise() {
        assert_eq!(
            normalise_url("data.gov.au").unwrap().as_str(),
            "https://data.gov.au/"
        );
        assert_eq!(
            normalise_url("https://data.gov.au/data/dataset/abc?x=1")
                .unwrap()
                .as_str(),
            "https://data.gov.au/data"
        );
        assert_eq!(
            normalise_url("https://demo.ckan.org/api/3/action/")
                .unwrap()
                .as_str(),
            "https://demo.ckan.org/"
        );
        assert!(normalise_url("http://insecure.example.org").is_err());
    }

    #[test]
    fn ids_from_hosts() {
        assert_eq!(id_for_host("data.gov.au"), "au.gov.data");
        assert_eq!(id_for_host("demo.ckan.org"), "org.ckan.demo");
        assert_eq!(id_for_host("localhost"), "local.localhost");
    }
}
