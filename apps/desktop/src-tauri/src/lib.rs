//! Thin Tauri 2 shell over `pelickan-core`: pick a portal, search it.
//! All logic lives in the core crate; this file only exposes it to the UI.

use pelickan_core::crash;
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

#[derive(Serialize)]
struct CrashPending {
    environment: String,
    body: String,
}

fn data_dir() -> std::path::PathBuf {
    pelickan_core::store::Dirs::resolve(None, None).data
}

/// An unsent crash report from last time, exactly as it would be sent.
#[tauri::command]
fn crash_pending() -> Option<CrashPending> {
    let (_, r) = crash::unsent(&data_dir())?;
    Some(CrashPending { environment: r.environment(), body: r.issue_body() })
}

/// `action` is "send" (opens a prefilled GitHub issue), "dismiss" or "never".
#[tauri::command]
fn crash_resolve(action: String) -> Result<(), String> {
    let data = data_dir();
    let (_, r) = crash::unsent(&data).ok_or("no crash report")?;
    match action.as_str() {
        "send" => {
            pelickan_core::feedback::open_in_browser(&r.issue_url())?;
            crash::resolve(&data, crash::Answer::Sent);
        }
        "never" => {
            crash::resolve(&data, crash::Answer::Dismissed);
            crash::set_dont_ask(&data, true);
        }
        _ => crash::resolve(&data, crash::Answer::Dismissed),
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    crash::install_hook("desktop", data_dir(), || {});
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![portals, search, feedback, crash_pending, crash_resolve])
        .build(tauri::generate_context!())
        .expect("error while building Pelickan")
        .run(|_app, event| {
            if let tauri::RunEvent::Exit = event {
                crash::clean_exit(&data_dir(), "desktop");
            }
        });
}
