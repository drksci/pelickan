//! A site: a template plus a CKAN client, with the operations the front
//! ends use (collections, dataset lists, search, dataset pages, file links).
//! Nothing here knows any particular portal; the template decides.

use serde::Serialize;
use serde_json::Value;
use url::Url;

use crate::ckan::{CkanError, Client, Dataset, FacetItem, Resource, Search, SearchResult};
use crate::pattern::{Context, Pattern};
use crate::template::{CollectionSource, FileLink, Template};

/// A collection: a facet value, organisation, group or tag, or everything.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Collection {
    pub label: String,
    pub slug: String,
    /// The raw value (facet value, organisation name, …).
    pub value: String,
    pub count: Option<u64>,
    /// The `fq` that selects its datasets; `None` for "all".
    pub filter: Option<String>,
}

pub struct Site {
    pub template: Template,
    pub ckan: Client,
}

impl Site {
    pub fn new(template: Template) -> Site {
        let ckan = Client::new(
            template.api_base(),
            template.max_concurrent(),
            template.min_interval_ms(),
        );
        Site { template, ckan }
    }

    /// A site whose API calls go to `ckan` (tests, mirrors).
    pub fn with_client(template: Template, ckan: Client) -> Site {
        Site { template, ckan }
    }

    /// The collections query from the template (`collections.q`).
    fn base_q(&self) -> Option<String> {
        self.template
            .collections
            .as_ref()
            .and_then(|c| c.q.clone())
            .filter(|q| !q.is_empty())
    }

    /// Collections, per `collections.source`, trying `fallback` if empty.
    pub async fn collections(&self) -> Result<Vec<Collection>, CkanError> {
        let c = self.template.collections_or_default();
        let source = c.source.unwrap_or(CollectionSource::Organizations);
        let first = self.collections_from(source).await?;
        if !first.is_empty() {
            return Ok(first);
        }
        let fallback = c.fallback.unwrap_or(CollectionSource::All);
        if fallback != source {
            let second = self.collections_from(fallback).await?;
            if !second.is_empty() {
                return Ok(second);
            }
        }
        self.collections_from(CollectionSource::All).await
    }

    async fn collections_from(&self, source: CollectionSource) -> Result<Vec<Collection>, CkanError> {
        let c = self.template.collections_or_default();
        match source {
            CollectionSource::Facet => {
                let Some(field) = c.field.clone() else {
                    return Ok(vec![]);
                };
                self.facet_collections(&field, c.limit.unwrap_or(100), true).await
            }
            // Organisations, groups and tags come from a facet too: one
            // request, with counts, listing only those that hold datasets.
            // (`organization_list` with all_fields pages slowly on big portals.)
            CollectionSource::Organizations => {
                self.facet_collections("organization", c.limit.unwrap_or(1000), false)
                    .await
            }
            CollectionSource::Groups => {
                self.facet_collections("groups", c.limit.unwrap_or(1000), false)
                    .await
            }
            CollectionSource::Tags => {
                self.facet_collections("tags", c.limit.unwrap_or(200), false)
                    .await
            }
            CollectionSource::All => {
                let r = self
                    .ckan
                    .package_search(&Search {
                        q: self.base_q(),
                        rows: 0,
                        ..Default::default()
                    })
                    .await?;
                Ok(vec![Collection {
                    label: format!("All {}", self.template.dataset_noun()[1]),
                    slug: "all".into(),
                    value: String::new(),
                    count: Some(r.count),
                    filter: None,
                }])
            }
        }
    }

    async fn facet_collections(
        &self,
        field: &str,
        limit: u32,
        template_patterns: bool,
    ) -> Result<Vec<Collection>, CkanError> {
        let c = if template_patterns {
            self.template.collections_or_default()
        } else {
            crate::template::Collections::default()
        };
        let r = self
            .ckan
            .package_search(&Search {
                q: self.base_q(),
                rows: 0,
                facet_fields: vec![field.to_string()],
                facet_limit: Some(limit as i32),
                ..Default::default()
            })
            .await?;
        let items = r.facets.into_iter().next().map(|(_, i)| i).unwrap_or_default();
        let label_rules = c
            .label
            .clone()
            .unwrap_or_else(|| vec!["display_name".into(), "{value}".into()]);
        let slug = Pattern::parse(c.slug.as_deref().unwrap_or("{value|slug}")).ok();
        let filter = Pattern::parse(c.filter.as_deref().unwrap_or("{field}:\"{value|solrQuote}\"")).ok();
        Ok(items
            .into_iter()
            .map(|item| {
                let ctx = Context::new()
                    .set("value", item.name.clone())
                    .set("field", field)
                    .set("site.url", self.template.site_url());
                Collection {
                    label: facet_label(&item, &label_rules, &ctx).trim().to_string(),
                    slug: slug
                        .as_ref()
                        .and_then(|p| p.render(&ctx).ok())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| crate::pattern::slug(&item.name)),
                    filter: filter.as_ref().and_then(|p| p.render(&ctx).ok()),
                    count: Some(item.count),
                    value: item.name,
                }
            })
            .collect())
    }

    /// A page of datasets, in a collection or across the site.
    pub async fn datasets(&self, q: &DatasetQuery<'_>) -> Result<SearchResult, CkanError> {
        let mut fq: Vec<String> = Vec::new();
        if let Some(base) = self.base_q() {
            fq.push(base);
        }
        if let Some(f) = q.collection.and_then(|c| c.filter.clone()) {
            fq.push(f);
        }
        fq.extend(
            q.filters
                .iter()
                .map(|(k, v)| format!("{k}:\"{}\"", crate::pattern::apply_filter("solrQuote", v))),
        );
        if let Some(since) = q.since {
            fq.push(format!("metadata_modified:[{since}T00:00:00Z TO *]"));
        }
        let rows = q.rows.unwrap_or_else(|| self.template.page_size());
        self.ckan
            .package_search(&Search {
                q: q.text.map(str::to_string),
                fq,
                sort: Some(q.sort.map(str::to_string).unwrap_or_else(|| {
                    if q.text.is_some_and(|t| !t.trim().is_empty()) {
                        "score desc, metadata_modified desc".into()
                    } else {
                        self.template.dataset_sort().to_string()
                    }
                })),
                rows,
                start: q.page * rows as u64,
                facet_fields: self
                    .template
                    .facets
                    .iter()
                    .filter(|f| f.kind.as_deref() != Some("dateRange"))
                    .map(|f| f.field.clone())
                    .collect(),
                facet_limit: Some(20),
                bbox: q.bbox.map(str::to_string),
            })
            .await
    }

    pub async fn dataset(&self, id_or_name: &str) -> Result<Dataset, CkanError> {
        self.ckan.package_show(id_or_name).await
    }

    /// The link to fetch for a resource, per `files.link`. Falls back to
    /// `url` when a resource has no `download_url`.
    pub fn file_link(&self, r: &Resource) -> Option<Url> {
        let raw = match self.template.file_link() {
            FileLink::DownloadUrl => r.download_url().or(r.url()),
            FileLink::Url => r.url(),
        }?;
        Url::parse(raw.trim())
            .ok()
            .filter(|u| matches!(u.scheme(), "https" | "http"))
    }

    /// The slug of the collection a dataset belongs to, for file layout
    /// when it was reached without a collection (search, `get <dataset>`).
    pub fn collection_slug_for(&self, d: &Dataset) -> String {
        let c = self.template.collections_or_default();
        let value = match c.source.unwrap_or(CollectionSource::Organizations) {
            CollectionSource::Facet => c.field.as_deref().and_then(|f| d.field(f)).and_then(|v| match v {
                Value::String(s) => Some(s.clone()),
                Value::Array(a) => a.first().and_then(Value::as_str).map(str::to_string),
                _ => None,
            }),
            CollectionSource::Organizations => {
                d.0.get("organization")
                    .and_then(|o| o.get("name"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            }
            CollectionSource::Groups => {
                d.0.get("groups")
                    .and_then(Value::as_array)
                    .and_then(|a| a.first())
                    .and_then(|g| g.get("name"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            }
            CollectionSource::Tags | CollectionSource::All => None,
        };
        let Some(value) = value else { return "all".into() };
        if c.source == Some(CollectionSource::Facet) {
            let ctx = Context::new()
                .set("value", value.clone())
                .set("site.url", self.template.site_url());
            if let Some(slug) = c
                .slug
                .as_deref()
                .and_then(|p| Pattern::parse(p).ok()?.render(&ctx).ok())
                .filter(|s| !s.is_empty())
            {
                return slug;
            }
        }
        crate::pattern::slug(&value)
    }

    /// Friendly rows for the dataset page: template fields in order, then
    /// (with `all`) every other scalar field.
    pub fn fields(&self, d: &Dataset, all: bool) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for f in &self.template.fields {
            if let Some(v) = d.field(&f.field) {
                let text = format_value(v, f.format.as_deref());
                if !text.is_empty() {
                    out.push((f.label.clone().unwrap_or_else(|| f.field.clone()), text));
                }
            }
        }
        if all {
            for (k, v) in d.raw() {
                if matches!(
                    k.as_str(),
                    "resources" | "notes" | "title" | "spatial" | "GeoJSONextent"
                ) || self.template.fields.iter().any(|f| &f.field == k)
                {
                    continue;
                }
                let text = format_value(v, None);
                if !text.is_empty() && text.len() < 400 {
                    out.push((k.clone(), text));
                }
            }
        }
        out
    }

    /// The facet label from the template for a field, else the field name.
    pub fn facet_label<'a>(&'a self, field: &'a str) -> &'a str {
        self.template
            .facets
            .iter()
            .find(|f| f.field == field)
            .and_then(|f| f.label.as_deref())
            .unwrap_or(field)
    }

    /// Dataset landing page on the portal, from `citation.url` or the CKAN default.
    pub fn dataset_page(&self, d: &Dataset) -> String {
        let ctx = Context::new()
            .set("site.url", self.template.site_url())
            .set("dataset.id", d.id())
            .set("dataset.name", d.name());
        self.template
            .citation
            .as_ref()
            .and_then(|c| c.url.as_deref())
            .and_then(|p| Pattern::parse(p).ok()?.render(&ctx).ok())
            .unwrap_or_else(|| format!("{}/dataset/{}", self.template.site_url(), d.name()))
    }
}

fn facet_label(item: &FacetItem, rules: &[String], ctx: &Context) -> String {
    let last = rules.len().saturating_sub(1);
    for (i, rule) in rules.iter().enumerate() {
        let v = if rule.contains('{') {
            Pattern::parse(rule).ok().and_then(|p| p.render(ctx).ok())
        } else {
            match rule.as_str() {
                "display_name" => item.display_name.clone(),
                "name" => Some(item.name.clone()),
                _ => None,
            }
        };
        let Some(v) = v.filter(|v| !v.trim().is_empty()) else {
            continue;
        };
        // A display name that only repeats the raw value is no better than
        // the next rule (CKAN often sets display_name = name).
        if i < last && !rule.contains('{') && v == item.name {
            continue;
        }
        return v;
    }
    item.label().to_string()
}

/// Parameters for a dataset list.
#[derive(Debug, Clone, Default)]
pub struct DatasetQuery<'a> {
    pub collection: Option<&'a Collection>,
    pub text: Option<&'a str>,
    pub filters: Vec<(String, String)>,
    pub since: Option<&'a str>,
    pub sort: Option<&'a str>,
    pub bbox: Option<&'a str>,
    pub page: u64,
    pub rows: Option<u32>,
}

/// Render a field value for people, per the template's `format`.
pub fn format_value(v: &Value, format: Option<&str>) -> String {
    let one = |v: &Value| -> String {
        let s = match v {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => if *b { "yes" } else { "no" }.to_string(),
            Value::Object(o) => o
                .get("title")
                .or(o.get("display_name"))
                .or(o.get("name"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            _ => String::new(),
        };
        match format {
            Some("uriTail") => crate::pattern::uri_tail(&s),
            Some("date") => s.get(..10).unwrap_or(&s).to_string(),
            _ => s,
        }
    };
    match v {
        Value::Array(a) => a
            .iter()
            .map(one)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        // A list stored as a JSON string (common with ckanext-scheming).
        Value::String(s) if s.starts_with('[') && s.ends_with(']') => serde_json::from_str::<Value>(s)
            .ok()
            .filter(Value::is_array)
            .map(|v| format_value(&v, format.filter(|f| *f != "list")))
            .unwrap_or_else(|| s.clone()),
        Value::Null => String::new(),
        v => one(v),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn value_formats() {
        assert_eq!(
            format_value(&json!("http://x/def/well-proposal"), Some("uriTail")),
            "well-proposal"
        );
        assert_eq!(
            format_value(&json!("2021-01-12T00:00:00"), Some("date")),
            "2021-01-12"
        );
        assert_eq!(
            format_value(&json!(["gold", "copper"]), Some("list")),
            "gold, copper"
        );
        assert_eq!(
            format_value(&json!("[\"gold\",\"copper\"]"), Some("list")),
            "gold, copper"
        );
        assert_eq!(format_value(&json!({"title": "Org"}), None), "Org");
        assert_eq!(format_value(&json!(null), None), "");
    }

    #[test]
    fn facet_label_rules_in_order() {
        let item = FacetItem {
            name: "http://x/def/well-proposal".into(),
            display_name: Some("Well proposal".into()),
            count: 3,
        };
        let ctx = Context::new().set("value", item.name.clone());
        assert_eq!(
            facet_label(&item, &["display_name".into(), "{value|uriTail}".into()], &ctx),
            "Well proposal"
        );
        let bare = FacetItem {
            display_name: None,
            ..item.clone()
        };
        assert_eq!(
            facet_label(&bare, &["display_name".into(), "{value|uriTail}".into()], &ctx),
            "well-proposal"
        );
    }
}
