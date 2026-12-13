//! Thin Tauri 2 shell over `pelickan-core`: pick a portal, search it.
//! All logic lives in the core crate; this file only exposes it to the UI.

use pelickan_core::registry;
use pelickan_core::{DatasetQuery, Site};
use serde::Serialize;

#[derive(Serialize)]
struct Portal {
    id: String,
    name: String,
    summary: Option<String>,
}

#[derive(Serialize)]
struct Hit {
    id: String,
    title: String,
    organization: Option<String>,
    formats: Vec<String>,
    modified: Option<String>,
}

#[derive(Serialize)]
struct SearchOut {
    count: u64,
    hits: Vec<Hit>,
}

#[tauri::command]
fn portals() -> Vec<Portal> {
    registry::built_ins()
        .into_iter()
        .map(|t| Portal { id: t.id, name: t.name, summary: t.summary })
        .collect()
}

#[tauri::command]
async fn search(portal: String, text: String) -> Result<SearchOut, String> {
    let template = registry::bundled(&portal).ok_or_else(|| format!("unknown portal {portal}"))?;
    let site = Site::new(template);
    let q = DatasetQuery {
        text: Some(text.as_str()).filter(|t| !t.is_empty()),
        rows: Some(20),
        ..Default::default()
    };
    let res = site.datasets(&q).await.map_err(|e| e.to_string())?;
    let hits = res
        .results
        .iter()
        .map(|d| Hit {
            id: d.name().to_string(),
            title: d.title().to_string(),
            organization: d.organization().map(str::to_string),
            formats: d.formats(),
            modified: d.modified().map(str::to_string),
        })
        .collect();
    Ok(SearchOut { count: res.count, hits })
}

#[tauri::command]
fn feedback(kind: String, portal: Option<String>) -> Result<(), String> {
    use pelickan_core::feedback::{open_in_browser, url, Kind};
    let k = Kind::parse(&kind).ok_or("unknown feedback kind")?;
    open_in_browser(&url(k, "desktop", portal.as_deref()))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![portals, search, feedback])
        .run(tauri::generate_context!())
        .expect("error while running Pelickan");
}
