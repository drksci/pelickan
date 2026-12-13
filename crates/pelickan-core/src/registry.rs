//! Templates compiled into the binary from the repository's `templates/`
//! folder (the sources directory). Entries flagged `builtIn` in
//! `templates/index.json` are installed on first run.

use serde::{Deserialize, Serialize};

use crate::template::Template;

/// One entry of `templates/index.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IndexEntry {
    pub id: String,
    pub version: String,
    pub name: String,
    #[serde(default)]
    pub summary: Option<String>,
    pub site: String,
    pub path: String,
    #[serde(default)]
    pub built_in: bool,
    pub tier: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Index {
    pub schema: u32,
    pub templates: Vec<IndexEntry>,
}

pub const INDEX_JSON: &str = include_str!("../../../templates/index.json");

/// (path in `templates/`, source) for every bundled template.
pub const BUNDLED: &[(&str, &str)] = &[
    (
        "au.qld.gsq-reports/1.0.0.pelickan.json",
        include_str!("../../../templates/au.qld.gsq-reports/1.0.0.pelickan.json"),
    ),
    (
        "au.gov.data/1.0.0.pelickan.json",
        include_str!("../../../templates/au.gov.data/1.0.0.pelickan.json"),
    ),
    (
        "org.humdata.hdx/1.0.0.pelickan.json",
        include_str!("../../../templates/org.humdata.hdx/1.0.0.pelickan.json"),
    ),
    (
        "africa.open/1.0.0.pelickan.json",
        include_str!("../../../templates/africa.open/1.0.0.pelickan.json"),
    ),
    (
        "dk.opendata/1.0.0.pelickan.json",
        include_str!("../../../templates/dk.opendata/1.0.0.pelickan.json"),
    ),
    (
        "ca.gc.open/1.0.0.pelickan.json",
        include_str!("../../../templates/ca.gc.open/1.0.0.pelickan.json"),
    ),
];

pub fn index() -> Index {
    serde_json::from_str(INDEX_JSON).expect("templates/index.json is valid")
}

/// A bundled template by id (latest version listed in the index).
pub fn bundled(id: &str) -> Option<Template> {
    let idx = index();
    let entry = idx.templates.iter().find(|e| e.id == id)?;
    let src = BUNDLED.iter().find(|(p, _)| *p == entry.path)?.1;
    Template::from_json(src).ok()
}

/// The bundled template for the portal a probed template describes: same host
/// (one template per portal). This is how a pasted address gets the polish.
pub fn for_site(probed: &Template) -> Option<Template> {
    let host = |t: &Template| {
        url::Url::parse(t.site_url())
            .ok()
            .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
    };
    let want = host(probed)?;
    index()
        .templates
        .iter()
        .filter_map(|e| bundled(&e.id))
        .find(|t| host(t).as_deref() == Some(&want))
}

/// Bundled templates flagged `builtIn`.
pub fn built_ins() -> Vec<Template> {
    index()
        .templates
        .iter()
        .filter(|e| e.built_in)
        .filter_map(|e| bundled(&e.id))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_template_is_valid_and_indexed() {
        let idx = index();
        assert_eq!(idx.templates.len(), BUNDLED.len());
        for (path, src) in BUNDLED {
            let t = Template::from_json(src).unwrap_or_else(|e| panic!("{path}: {e}"));
            let e = idx.templates.iter().find(|e| e.path == *path).expect("indexed");
            assert_eq!(e.id, t.id, "{path}");
            assert_eq!(e.version, t.version, "{path}");
            assert_eq!(e.name, t.name, "{path}");
            assert_eq!(e.site, t.site.url, "{path}");
            assert_eq!(*path, format!("{}/{}.pelickan.json", t.id, t.version));
        }
        assert!(built_ins().iter().any(|t| t.id == "au.qld.gsq-reports"));
    }
}
