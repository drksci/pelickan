//! Thin Tauri 2 shell over `pelickan-core`: pick a portal, search it, get
//! everything that matches, follow it. All logic lives in the core crate;
//! this file only exposes it to the UI and starts background work.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use pelickan_core::crash;
use pelickan_core::library::{self, Libraries, Library, MoveStep, Stats};
use pelickan_core::ops::{self, BulkQuery, FileJob};
use pelickan_core::queue::{JobState, Queue};
use pelickan_core::registry;
use pelickan_core::runner::{self, Live};
use pelickan_core::space::{self, Short};
use pelickan_core::store::Dirs;
use pelickan_core::watch::{self, Watch, Watches};
use pelickan_core::{DatasetQuery, Site};
use serde::Serialize;

/// Datasets a plan walks at most.
const PLAN_MAX: u64 = 5000;
/// Downloads at once.
const PARALLEL: usize = 3;

/// A planned get waiting for the person to press the button.
struct StoredPlan {
    site_id: String,
    text: String,
    collection: Option<(String, String)>, // slug, label
    placeholder: PathBuf,
    jobs: Vec<FileJob>,
    hosts: Vec<String>,
}

/// A site whose run paused and is waiting to try again on its own.
#[derive(Clone, Serialize)]
struct Waiting {
    /// "check" (the portal asked to slow down), "busy" (server busy or
    /// connection down) or "space" (the drive is nearly full).
    reason: &'static str,
    /// When the next try starts, in seconds since 1970.
    until: u64,
    /// For "space": how much is free and how much Pelickan keeps spare.
    space: Option<Short>,
    /// For "space": the library whose drive is full, so it can be moved.
    library: Option<String>,
}

/// A library move under way, or one that ended with something to say.
#[derive(Clone, Default, Serialize)]
struct MoveState {
    running: bool,
    /// What it is doing now.
    step: Option<MoveStep>,
    /// Why it stopped, in plain words.
    error: Option<String>,
    /// Something worth knowing after it finished.
    note: Option<String>,
}

#[derive(Default)]
struct AppState {
    plan: Mutex<Option<StoredPlan>>,
    progress: Mutex<(u64, u64)>,
    live: Live,
    running: Arc<Mutex<HashSet<String>>>,
    /// Paused sites and when they try again.
    waiting: Arc<Mutex<HashMap<String, Waiting>>>,
    /// Set by "Try now" to cut a wait short.
    wake: Arc<AtomicBool>,
    /// A newer release with this system's installer, if GitHub has one.
    update: Arc<Mutex<Option<pelickan_core::update::Update>>>,
    /// Library moves, by library id. One runs at a time.
    moves: Arc<Mutex<HashMap<String, MoveState>>>,
    /// The dataset open in the preview sheet: (portal, name, dataset).
    open_dataset: Mutex<Option<(String, String, pelickan_core::Dataset)>>,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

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
        .map(|t| Portal {
            id: t.id,
            name: t.name,
            summary: t.summary,
        })
        .collect()
}

#[derive(Serialize)]
struct CollectionOut {
    slug: String,
    label: String,
    count: Option<u64>,
}

/// The portal's report types or groups, biggest first (may be empty).
#[tauri::command]
async fn collections(portal: String) -> Result<Vec<CollectionOut>, String> {
    let template = registry::bundled(&portal).ok_or_else(|| format!("unknown portal {portal}"))?;
    let cols = Site::new(template)
        .collections()
        .await
        .map_err(|e| e.to_string())?;
    Ok(cols
        .into_iter()
        .map(|c| CollectionOut {
            slug: c.slug,
            label: c.label,
            count: c.count,
        })
        .collect())
}

async fn find_collection(site: &Site, slug: &str) -> Result<pelickan_core::Collection, String> {
    site.collections()
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|c| c.slug == slug)
        .ok_or_else(|| format!("report type `{slug}` not found"))
}

#[tauri::command]
async fn search(portal: String, text: String, collection: Option<String>) -> Result<SearchOut, String> {
    let template = registry::bundled(&portal).ok_or_else(|| format!("unknown portal {portal}"))?;
    let site = Site::new(template);
    let col = match collection.as_deref().filter(|c| !c.is_empty()) {
        Some(slug) => Some(find_collection(&site, slug).await?),
        None => None,
    };
    let q = DatasetQuery {
        collection: col.as_ref(),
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
    Ok(SearchOut {
        count: res.count,
        hits,
    })
}

#[derive(Serialize)]
struct DatasetOut {
    title: String,
    organization: Option<String>,
    notes: Option<String>,
    modified: Option<String>,
    licence: Option<String>,
    files: Vec<pelickan_core::preview::FileInfo>,
}

/// The site, its file policy and the dataset, fetched once per sheet.
async fn open_dataset(
    state: &AppState,
    portal: &str,
    id: &str,
) -> Result<(Site, pelickan_core::fetch::SitePolicy, pelickan_core::Dataset), String> {
    let template = registry::bundled(portal).ok_or_else(|| format!("unknown portal {portal}"))?;
    let site = Site::new(template);
    let approved = runner::site_for(&data_dir(), &site.template.id)
        .map(|(_, a)| a)
        .unwrap_or_default();
    let policy = pelickan_core::fetch::SitePolicy::from_template(&site.template, &approved);
    let cached = state
        .open_dataset
        .lock()
        .expect("dataset lock")
        .as_ref()
        .filter(|(p, n, _)| p == portal && n == id)
        .map(|(_, _, d)| d.clone());
    let d = match cached {
        Some(d) => d,
        None => {
            let d = site.dataset(id).await.map_err(|e| e.to_string())?;
            *state.open_dataset.lock().expect("dataset lock") = Some((portal.into(), id.into(), d.clone()));
            d
        }
    };
    Ok((site, policy, d))
}

/// One dataset and its files, for the preview sheet a search result opens.
#[tauri::command]
async fn dataset(
    state: tauri::State<'_, AppState>,
    portal: String,
    id: String,
) -> Result<DatasetOut, String> {
    // A new sheet reads the portal afresh.
    *state.open_dataset.lock().expect("dataset lock") = None;
    let (site, policy, d) = open_dataset(&state, &portal, &id).await?;
    Ok(DatasetOut {
        title: d.title().to_string(),
        organization: d.organization().map(str::to_string),
        notes: d.notes().map(|n| pelickan_core::ckan::cap_text(n.trim(), 1200).0),
        modified: d.modified().map(|m| m.chars().take(10).collect()),
        licence: d.licence().map(str::to_string),
        files: pelickan_core::preview::files(&site, &d, &policy),
    })
}

#[derive(Serialize)]
struct PeekOut {
    #[serde(flatten)]
    peek: pelickan_core::preview::Peek,
    /// For an image small enough to show: a data: URL.
    src: Option<String>,
}

/// Look inside one file of the open dataset without downloading it.
#[tauri::command]
async fn peek(
    state: tauri::State<'_, AppState>,
    portal: String,
    id: String,
    index: usize,
) -> Result<PeekOut, String> {
    let (site, policy, d) = open_dataset(&state, &portal, &id).await?;
    let client = pelickan_core::fetch::client();
    let session = ops::session_for(&site, &pelickan_core::store::Sessions::new(&data_dir()));
    let p = pelickan_core::preview::peek_resource(&client, &site, &d, index, &policy, session.as_ref())
        .await
        .map_err(|e| e.to_string())?;
    let src = match &p {
        pelickan_core::preview::Peek::Image { mime, data, .. } if !data.is_empty() => {
            Some(format!("data:{mime};base64,{}", base64(data)))
        }
        _ => None,
    };
    Ok(PeekOut { peek: p, src })
}

/// Look inside a file Pelickan has downloaded (a done row in Activity).
#[tauri::command]
async fn peek_job(id: i64) -> Result<PeekOut, String> {
    let dest = {
        let q = Queue::open(&data_dir()).map_err(|e| e.to_string())?;
        let all = q.list(None, &[JobState::Done]).map_err(|e| e.to_string())?;
        all.into_iter()
            .find(|j| j.id == id && j.state == JobState::Done)
            .map(|j| j.dest)
            .ok_or("that file isn't downloaded")?
    };
    if !dest.is_file() {
        return Err("the file isn't in its folder any more. Was it moved, or is the drive unplugged?".into());
    }
    let p = pelickan_core::preview::peek_file(&dest)
        .await
        .map_err(|e| e.to_string())?;
    let src = match &p {
        pelickan_core::preview::Peek::Image { mime, data, .. } if !data.is_empty() => {
            Some(format!("data:{mime};base64,{}", base64(data)))
        }
        _ => None,
    };
    Ok(PeekOut { peek: p, src })
}

/// Open the dataset's own page on the portal in the browser.
#[tauri::command]
async fn open_dataset_page(
    state: tauri::State<'_, AppState>,
    portal: String,
    id: String,
) -> Result<(), String> {
    let (site, _, d) = open_dataset(&state, &portal, &id).await?;
    pelickan_core::feedback::open_in_browser(&site.dataset_page(&d))
}

fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[derive(Serialize)]
struct TypeCount {
    ext: String,
    count: u64,
    /// Known sizes added up.
    bytes: u64,
    /// Files of this type whose size is not listed.
    unknown: u64,
}

#[derive(Serialize)]
struct PlanOut {
    datasets: u64,
    files: u64,
    known_bytes: u64,
    unknown: u64,
    types: Vec<TypeCount>,
    dest: String,
    /// Sites the files are on that the portal's template does not list.
    hosts: Vec<String>,
}

/// Work out every file a search matches, so the person sees "Get all N files".
#[tauri::command]
async fn plan(
    state: tauri::State<'_, AppState>,
    portal: String,
    text: String,
    collection: Option<String>,
) -> Result<PlanOut, String> {
    let template = registry::bundled(&portal).ok_or_else(|| format!("unknown portal {portal}"))?;
    let site = Site::new(template);
    let placeholder = PathBuf::from("/pelickan-plan");
    let root = placeholder.join(ops::site_dir(&site.template));
    let col = match collection.as_deref().filter(|c| !c.is_empty()) {
        Some(slug) => Some(find_collection(&site, slug).await?),
        None => None,
    };
    let q = BulkQuery {
        collection: col.as_ref(),
        text: Some(text.as_str()).filter(|t| !t.is_empty()),
        ..Default::default()
    };
    *state.progress.lock().expect("progress lock") = (0, 0);
    let (jobs, datasets) = ops::plan_bulk(&site, &root, &q, PLAN_MAX, &|_| true, |page, pages| {
        *state.progress.lock().expect("progress lock") = (page, pages);
    })
    .await
    .map_err(|e| e.to_string())?;
    let approved = runner::site_for(&data_dir(), &site.template.id)
        .map(|(_, a)| a)
        .unwrap_or_default();
    let hosts = ops::new_hosts(
        &pelickan_core::fetch::SitePolicy::from_template(&site.template, &approved),
        &jobs,
    );
    let out = PlanOut {
        hosts: hosts.clone(),
        datasets,
        files: jobs.len() as u64,
        known_bytes: jobs.iter().filter_map(|j| j.size.map(|s| s.bytes())).sum(),
        unknown: jobs.iter().filter(|j| j.size.is_none()).count() as u64,
        types: runner::types_of(&jobs)
            .into_iter()
            .map(|(ext, count)| {
                let of = || jobs.iter().filter(|j| runner::ext_of(&j.label) == ext);
                TypeCount {
                    bytes: of().filter_map(|j| j.size.map(|s| s.bytes())).sum(),
                    unknown: of().filter(|j| j.size.is_none()).count() as u64,
                    ext,
                    count,
                }
            })
            .collect(),
        dest: default_dest(),
    };
    *state.plan.lock().expect("plan lock") = Some(StoredPlan {
        site_id: site.template.id.clone(),
        text,
        collection: col.map(|c| (c.slug, c.label)),
        placeholder,
        jobs,
        hosts,
    });
    Ok(out)
}

/// (page, pages) of the plan being worked out, for a progress line.
#[tauri::command]
fn plan_progress(state: tauri::State<'_, AppState>) -> (u64, u64) {
    *state.progress.lock().expect("progress lock")
}

#[tauri::command]
async fn portal_stats(portal: String) -> Result<Vec<String>, String> {
    let template = registry::bundled(&portal).ok_or_else(|| format!("unknown portal {portal}"))?;
    let dirs = Dirs::resolve(None, None);
    let st = pelickan_core::stats::get(&Site::new(template), &dirs.data)
        .await
        .map_err(|e| e.to_string())?;
    Ok(st.lines())
}

#[tauri::command]
fn default_dest() -> String {
    Dirs::resolve(None, None).downloads.display().to_string()
}

/// How `need` bytes fit the drive that holds `dest`, for the plan card.
#[tauri::command]
fn space_fit(dest: String, need: u64) -> space::Fit {
    space::fit(Path::new(&dest), need)
}

/// Whether this system has a folder picker (Android and iOS do not).
#[tauri::command]
fn can_pick_folder() -> bool {
    cfg!(not(any(target_os = "android", target_os = "ios")))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[tauri::command]
async fn pick_folder(app: tauri::AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = std::sync::mpsc::channel();
    app.dialog().file().pick_folder(move |p| {
        let _ = tx.send(p.map(|p| p.to_string()));
    });
    tauri::async_runtime::spawn_blocking(move || rx.recv().ok().flatten())
        .await
        .ok()
        .flatten()
}

#[cfg(any(target_os = "android", target_os = "ios"))]
#[tauri::command]
async fn pick_folder() -> Option<String> {
    None
}

#[derive(Serialize)]
struct StartOut {
    queued: usize,
}

/// Queue the planned files (only the chosen types) under `dest`, start
/// downloading, and optionally follow the search.
#[tauri::command]
async fn start(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    exts: Vec<String>,
    dest: String,
    follow: bool,
    sync: bool,
    allow_hosts: bool,
) -> Result<StartOut, String> {
    let p = state
        .plan
        .lock()
        .expect("plan lock")
        .take()
        .ok_or("search again first")?;
    if allow_hosts && !p.hosts.is_empty() {
        // The person ticked "allow these sites": remember them for this portal.
        let mut store = pelickan_core::store::Store::open(&data_dir()).map_err(|e| e.to_string())?;
        for h in &p.hosts {
            store.approve_file_host(&p.site_id, h);
        }
        store.save().map_err(|e| e.to_string())?;
    }
    let dest = PathBuf::from(dest);
    let mut jobs = p.jobs;
    runner::rebase(&mut jobs, &p.placeholder, &dest);
    let jobs = runner::keep_types(jobs, &exts);
    let data = data_dir();
    // The folder becomes a library (or joins the one it is in). It is made
    // now: a library whose folder is not there is held as unplugged.
    std::fs::create_dir_all(&dest).map_err(|e| format!("can't make the folder {}: {e}", dest.display()))?;
    Libraries::open(&data).add(&dest).map_err(|e| e.to_string())?;
    let n = runner::enqueue(&data, &p.site_id, &jobs)?;
    if follow {
        let name = match (&p.collection, p.text.is_empty()) {
            (Some((_, l)), true) => l.clone(),
            (Some((_, l)), false) => format!("{l}: {}", p.text),
            (None, false) => p.text.clone(),
            (None, true) => p.site_id.clone(),
        };
        let mut w = Watch::new(
            &p.site_id,
            &name,
            Some(p.text.clone()).filter(|t| !t.is_empty()),
            dest,
        );
        w.collection = p.collection.as_ref().map(|(s, _)| s.clone());
        w.exts = exts;
        w.get_new = sync;
        let mut all = Watches::open(&data)?;
        let id = all.add(w);
        all.save()?;
        // The first scan only records what is already there.
        let (d, a) = (data.clone(), app.clone());
        tauri::async_runtime::spawn(async move {
            let _ = scan_one(&d, &id).await;
            kick_all(&a);
        });
    }
    kick(&app, &p.site_id);
    Ok(StartOut { queued: n })
}

async fn scan_one(data: &std::path::Path, id: &str) -> Result<watch::ScanResult, String> {
    let mut all = Watches::open(data)?;
    let mut w = all
        .list
        .iter()
        .find(|w| w.id == id)
        .cloned()
        .ok_or("no such watch")?;
    let (site, _) = runner::site_for(data, &w.site_id)?;
    let r = watch::scan(data, &site, &mut w).await;
    if let Err(e) = &r {
        w.last_error = Some(e.clone());
    }
    if let Some(slot) = all.get_mut(id) {
        *slot = w;
    }
    all.save()?;
    r
}

/// Run a site's queued downloads in the background, once at a time.
fn kick(app: &tauri::AppHandle, site_id: &str) {
    use tauri::Manager;
    let state = app.state::<AppState>();
    if !state
        .running
        .lock()
        .expect("running lock")
        .insert(site_id.to_string())
    {
        return;
    }
    let (live, running, waiting, wake, site_id) = (
        state.live.clone(),
        state.running.clone(),
        state.waiting.clone(),
        state.wake.clone(),
        site_id.to_string(),
    );
    tauri::async_runtime::spawn(async move {
        let data = data_dir();
        // Waits since the last run that got a file; sets how long the next is.
        let mut waits = 0u32;
        loop {
            let mut end = runner::RunEnd::default();
            if let Ok((site, approved)) = runner::site_for(&data, &site_id) {
                if let Ok(e) = runner::run_queue(site, approved, data.clone(), live.clone(), PARALLEL).await {
                    end = e;
                }
            }
            if end.done > 0 {
                waits = 0;
            }
            // Files may have been added while this ran.
            let more = Queue::open(&data)
                .and_then(|q| q.list(Some(&site_id), &[JobState::Queued]))
                .map(|v| !v.is_empty())
                .unwrap_or(false);
            if !more {
                break;
            }
            // The portal asked to slow down, or the server or connection is
            // down: wait (longer each time), then carry on by itself. A full
            // drive is looked at again every minute. What is on disk stays;
            // only the rest is fetched.
            if let Some(pause) = end.pause {
                let (reason, wait) = match pause {
                    runner::Pause::Check => ("check", runner::pause_wait(waits)),
                    runner::Pause::Busy => ("busy", runner::pause_wait(waits)),
                    runner::Pause::Space => ("space", runner::SPACE_RECHECK),
                };
                if reason != "space" {
                    waits += 1;
                }
                let until = now_secs() + wait.as_secs();
                let library = end
                    .space
                    .as_ref()
                    .and_then(|s| Libraries::open(&data).containing(&s.at).map(|l| l.id.clone()));
                waiting.lock().expect("waiting lock").insert(
                    site_id.clone(),
                    Waiting {
                        reason,
                        until,
                        space: end.space,
                        library,
                    },
                );
                wake.store(false, Ordering::SeqCst);
                while now_secs() < until && !wake.load(Ordering::SeqCst) {
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                }
                waiting.lock().expect("waiting lock").remove(&site_id);
                continue;
            }
            // A run that tried nothing ends the loop so it cannot spin.
            if end.tried == 0 {
                break;
            }
        }
        running.lock().expect("running lock").remove(&site_id);
    });
}

fn kick_all(app: &tauri::AppHandle) {
    for id in runner::sites_with_queued(&data_dir()) {
        kick(app, &id);
    }
}

#[derive(Serialize)]
struct JobOut {
    id: i64,
    label: String,
    state: String,
    error: Option<String>,
    size: Option<u64>,
    written: Option<u64>,
    dest: String,
}

#[derive(Serialize)]
struct WatchOut {
    id: String,
    name: String,
    site: String,
    notify: bool,
    get_new: bool,
    paused: bool,
    last_scan: Option<u64>,
    new_count: u64,
    inbox: Vec<String>,
    error: Option<String>,
    dest: String,
}

#[derive(Serialize, Default)]
struct Counts {
    queued: u64,
    done: u64,
    failed: u64,
    needs_person: u64,
    blocked_host: u64,
}

#[derive(Serialize)]
struct ActivityOut {
    counts: Counts,
    running: usize,
    bytes_done: u64,
    bytes_total: u64,
    jobs: Vec<JobOut>,
    watches: Vec<WatchOut>,
    folder: Option<String>,
    /// Set while a paused run waits to try again.
    waiting: Option<Waiting>,
    libraries: Vec<LibOut>,
}

#[derive(Serialize)]
struct LibOut {
    #[serde(flatten)]
    lib: Library,
    stats: Stats,
    /// A move under way, or one that ended with something to say.
    moving: Option<MoveState>,
}

/// Everything the Activity view shows.
#[tauri::command]
fn activity(state: tauri::State<'_, AppState>) -> Result<ActivityOut, String> {
    let data = data_dir();
    let q = Queue::open(&data).map_err(|e| e.to_string())?;
    let all = q.list(None, &[]).map_err(|e| e.to_string())?;
    let live = state.live.lock().expect("live lock").clone();
    let mut c = Counts::default();
    let (mut done_b, mut total_b) = (0u64, 0u64);
    for j in &all {
        match j.state {
            JobState::Queued => c.queued += 1,
            JobState::Done => c.done += 1,
            JobState::Failed => c.failed += 1,
            JobState::NeedsPerson => c.needs_person += 1,
            JobState::BlockedHost => c.blocked_host += 1,
        }
        let size = j.size.unwrap_or(0);
        total_b += size;
        match j.state {
            JobState::Done => done_b += size,
            _ => done_b += live.get(&j.id).map(|p| p.written).unwrap_or(0),
        }
    }
    // Running first, then what needs attention, then queued, then the latest done.
    let rank = |j: &pelickan_core::queue::Job| match (live.contains_key(&j.id), j.state) {
        (true, _) => 0,
        (_, JobState::NeedsPerson | JobState::BlockedHost | JobState::Failed) => 1,
        (_, JobState::Queued) => 2,
        _ => 3,
    };
    let mut sorted: Vec<&pelickan_core::queue::Job> = all.iter().collect();
    sorted.sort_by_key(|j| (rank(j), if rank(j) == 3 { -j.id } else { j.id }));
    let jobs = sorted
        .into_iter()
        .take(200)
        .map(|j| JobOut {
            id: j.id,
            label: j.label.clone(),
            state: if live.contains_key(&j.id) {
                "running".into()
            } else {
                j.state.as_str().into()
            },
            error: j.error.clone(),
            size: j.size,
            written: live.get(&j.id).map(|p| p.written),
            dest: j.dest.display().to_string(),
        })
        .collect();
    let watches = Watches::open(&data)?
        .list
        .into_iter()
        .map(|w| WatchOut {
            id: w.id,
            name: w.name,
            site: w.site_id,
            notify: w.notify,
            get_new: w.get_new,
            paused: w.paused,
            last_scan: w.last_scan,
            new_count: w.new_count,
            inbox: w.inbox.into_iter().take(5).collect(),
            error: w.last_error,
            dest: w.dest.display().to_string(),
        })
        .collect();
    let folder = all
        .first()
        .and_then(|j| j.dest.parent().map(|p| p.display().to_string()));
    let waiting = state
        .waiting
        .lock()
        .expect("waiting lock")
        .values()
        .min_by_key(|w| w.until)
        .cloned();
    let moves = state.moves.lock().expect("moves lock").clone();
    let libraries = Libraries::open(&data)
        .stats(&all)
        .into_iter()
        .map(|(lib, stats)| LibOut {
            moving: moves.get(&lib.id).cloned(),
            lib,
            stats,
        })
        .collect();
    Ok(ActivityOut {
        libraries,
        counts: c,
        running: live.len(),
        bytes_done: done_b,
        bytes_total: total_b,
        jobs,
        watches,
        folder,
        waiting,
    })
}

/// Put failed files back in the queue and carry on now, cutting short any
/// wait after a pause ("Try now").
#[tauri::command]
fn retry(app: tauri::AppHandle, state: tauri::State<'_, AppState>) -> Result<usize, String> {
    let n = runner::requeue_failed(&data_dir(), None)?;
    state.wake.store(true, Ordering::SeqCst);
    kick_all(&app);
    Ok(n)
}

/// Open the data folder, where `requests.log`, `queue.db` and crash
/// reports are, so a person can send them when something goes wrong.
#[tauri::command]
fn open_data_folder() -> Result<String, String> {
    let data = data_dir();
    std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
    pelickan_core::feedback::open_in_browser(&data.display().to_string())?;
    Ok(data.display().to_string())
}

/// A newer Pelickan, if the last check found one.
#[tauri::command]
fn update_info(state: tauri::State<'_, AppState>) -> Option<pelickan_core::update::Update> {
    state.update.lock().unwrap().clone()
}

/// Opens the installer download for the newer release. The address is built
/// from the fixed download base, never taken from the release text.
#[tauri::command]
fn open_update(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let u = state.update.lock().unwrap().clone().ok_or("no update")?;
    if !u.url.starts_with(pelickan_core::update::DOWNLOAD_BASE) {
        return Err("unexpected update address".into());
    }
    pelickan_core::feedback::open_in_browser(&u.url)
}

/// Turns update checks off for good (a `no-update-check` file in the data
/// folder; delete it to turn them back on).
#[tauri::command]
fn stop_update_checks(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let data = data_dir();
    std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
    std::fs::write(data.join("no-update-check"), "").map_err(|e| e.to_string())?;
    *state.update.lock().unwrap() = None;
    Ok(())
}

#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
    std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    pelickan_core::feedback::open_in_browser(&path)
}

/// Give a library to every queued or finished file that has none: queues
/// from before libraries, and files queued while a move rewrote the list.
fn adopt_all(data: &Path) {
    let Ok(jobs) = Queue::open(data).and_then(|q| q.list(None, &[])) else {
        return;
    };
    let sites: HashSet<&str> = jobs.iter().map(|j| j.site_id.as_str()).collect();
    let depth: HashMap<&str, usize> = sites
        .into_iter()
        .map(|id| {
            let d = runner::site_for(data, id)
                .map(|(s, _)| library::layout_depth(&s.template))
                .unwrap_or(4);
            (id, d)
        })
        .collect();
    let mut libs = Libraries::open(data);
    let _ = libs.adopt(&jobs, &|id| depth.get(id).copied().unwrap_or(4));
    // An older queue that never got a file has no folder yet. Make it when
    // its drive is there, so the library is not held as unplugged.
    for (l, s) in libs.stats(&jobs) {
        if s.missing && s.done == 0 && l.path.parent().is_some_and(Path::exists) {
            let _ = std::fs::create_dir_all(&l.path);
        }
    }
}

const A_MOVE_RUNS: &str = "A library is moving. Try again when it has finished.";

fn no_move(state: &AppState) -> Result<(), String> {
    if state
        .moves
        .lock()
        .expect("moves lock")
        .values()
        .any(|m| m.running)
    {
        return Err(A_MOVE_RUNS.into());
    }
    Ok(())
}

/// Move a library into the folder `into` (it keeps its name there), or
/// finish a move that was cut short (`into` left out). Runs in the
/// background; the library's card shows how far it is.
#[tauri::command]
fn library_move(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    id: String,
    into: Option<String>,
) -> Result<(), String> {
    let moves = state.moves.clone();
    {
        let mut m = moves.lock().expect("moves lock");
        if m.values().any(|s| s.running) {
            return Err(A_MOVE_RUNS.into());
        }
        let running = MoveState {
            running: true,
            ..Default::default()
        };
        m.insert(id.clone(), running);
    }
    let wake = state.wake.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let data = data_dir();
        let into = into.map(PathBuf::from).unwrap_or_default();
        let mut step = |s: MoveStep| {
            if let Some(m) = moves.lock().expect("moves lock").get_mut(&id) {
                m.step = Some(s);
            }
        };
        let end = match Libraries::open(&data).move_to(&id, &into, &mut step) {
            Ok(m) if m.kept.is_empty() => None,
            Ok(m) => Some(MoveState {
                note: Some(format!(
                    "{} {} stayed in the old folder: a different file with the same name was already in the new one.",
                    m.kept.len(),
                    if m.kept.len() == 1 { "file" } else { "files" }
                )),
                ..Default::default()
            }),
            Err(e) => Some(MoveState {
                error: Some(e.to_string()),
                ..Default::default()
            }),
        };
        {
            let mut m = moves.lock().expect("moves lock");
            match end {
                Some(s) => m.insert(id.clone(), s),
                None => m.remove(&id),
            };
        }
        // A get started during the move may have been left out of the list.
        adopt_all(&data);
        wake.store(true, Ordering::SeqCst);
        kick_all(&app);
    });
    Ok(())
}

/// The library's folder is somewhere else now (moved by hand, or the drive
/// came back under another name): point it at `folder`.
#[tauri::command]
async fn library_relink(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    id: String,
    folder: String,
) -> Result<u64, String> {
    no_move(&state)?;
    let found = tauri::async_runtime::spawn_blocking(move || {
        Libraries::open(&data_dir())
            .relink(&id, Path::new(&folder))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    state.wake.store(true, Ordering::SeqCst);
    kick_all(&app);
    Ok(found)
}

/// `what`: "open" (the folder), "forget_rest" (stop getting the files not
/// yet downloaded), "forget" (remove the library from Pelickan; files on
/// disk stay), or "dismiss" (clear a finished move's message).
#[tauri::command]
async fn library_set(state: tauri::State<'_, AppState>, id: String, what: String) -> Result<u64, String> {
    let data = data_dir();
    match what.as_str() {
        "dismiss" => {
            state.moves.lock().expect("moves lock").remove(&id);
            return Ok(0);
        }
        "open" => {
            let libs = Libraries::open(&data);
            let l = libs.find(&id).ok_or("Pelickan no longer has this library.")?;
            if !l.path.exists() {
                return Err("Can't find this folder. Is the drive plugged in?".into());
            }
            pelickan_core::feedback::open_in_browser(&l.path.display().to_string())?;
            return Ok(0);
        }
        "forget_rest" | "forget" => no_move(&state)?,
        _ => return Err("unknown change".into()),
    }
    let n = tauri::async_runtime::spawn_blocking(move || {
        let mut libs = Libraries::open(&data);
        match what.as_str() {
            "forget" => libs.forget(&id),
            _ => libs.forget_rest(&id),
        }
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(n as u64)
}

/// `what`: "notify", "get_new", "paused" (toggled to `on`), "seen" (clears the
/// new count), "remove", or "scan" (check now).
#[tauri::command]
async fn watch_set(app: tauri::AppHandle, id: String, what: String, on: bool) -> Result<(), String> {
    let data = data_dir();
    if what == "scan" {
        scan_one(&data, &id).await?;
        kick_all(&app);
        return Ok(());
    }
    let mut all = Watches::open(&data)?;
    if what == "remove" {
        all.remove(&id);
    } else {
        let w = all.get_mut(&id).ok_or("no such follow")?;
        match what.as_str() {
            "notify" => w.notify = on,
            "get_new" => w.get_new = on,
            "paused" => w.paused = on,
            "seen" => {
                w.new_count = 0;
                w.inbox.clear();
            }
            _ => return Err("unknown change".into()),
        }
    }
    all.save()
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
    Some(CrashPending {
        environment: r.environment(),
        body: r.issue_body(),
    })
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
    pelickan_core::reqlog::init(&data_dir());
    crash::install_hook("desktop", data_dir(), || {});
    let builder = tauri::Builder::default().manage(AppState::default());
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let builder = builder.plugin(tauri_plugin_dialog::init());
    builder
        .setup(|app| {
            // Pick up where the last run stopped (putting back files an older
            // version left paused), then check follows now and every ten
            // minutes, and resume anything still queued.
            let handle = app.handle().clone();
            // Look for a newer release now and every six hours.
            let found = tauri::Manager::state::<AppState>(&handle).update.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    if data_dir().join("no-update-check").exists() {
                        break;
                    }
                    if let Ok(u) = pelickan_core::update::check(env!("CARGO_PKG_VERSION")).await {
                        *found.lock().unwrap() = u;
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(6 * 3600)).await;
                }
            });
            let _ = runner::requeue_paused(&data_dir());
            // Queues from before libraries get theirs, so nobody has to
            // set anything up to see and move their downloads.
            adopt_all(&data_dir());
            kick_all(&handle);
            tauri::async_runtime::spawn(async move {
                loop {
                    if let Ok((sites, _)) = watch::scan_due(&data_dir()).await {
                        for id in sites {
                            kick(&handle, &id);
                        }
                    }
                    kick_all(&handle);
                    tokio::time::sleep(std::time::Duration::from_secs(600)).await;
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            portals,
            collections,
            portal_stats,
            search,
            peek_job,
            dataset,
            peek,
            open_dataset_page,
            plan,
            plan_progress,
            default_dest,
            space_fit,
            can_pick_folder,
            pick_folder,
            library_move,
            library_relink,
            library_set,
            start,
            activity,
            retry,
            open_folder,
            open_data_folder,
            update_info,
            open_update,
            stop_update_checks,
            watch_set,
            feedback,
            crash_pending,
            crash_resolve
        ])
        .build(tauri::generate_context!())
        .expect("error while building Pelickan")
        .run(|_app, event| {
            if let tauri::RunEvent::Exit = event {
                crash::clean_exit(&data_dir(), "desktop");
            }
        });
}
