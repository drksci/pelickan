//! Thin Tauri 2 shell over `pelickan-core`: pick a portal, search it, get
//! everything that matches, follow it. All logic lives in the core crate;
//! this file only exposes it to the UI and starts background work.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use pelickan_core::crash;
use pelickan_core::ops::{self, BulkQuery, FileJob};
use pelickan_core::queue::{JobState, Queue};
use pelickan_core::registry;
use pelickan_core::runner::{self, Live};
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
    /// "check" (the portal asked to slow down) or "busy" (server busy or
    /// connection down).
    reason: &'static str,
    /// When the next try starts, in seconds since 1970.
    until: u64,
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
struct TypeCount {
    ext: String,
    count: u64,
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
            .map(|(ext, count)| TypeCount { ext, count })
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
            // down: wait (longer each time), then carry on by itself. What is
            // on disk stays; only the rest is fetched.
            if let Some(pause) = end.pause {
                let wait = runner::pause_wait(waits);
                waits += 1;
                let until = now_secs() + wait.as_secs();
                let reason = match pause {
                    runner::Pause::Check => "check",
                    runner::Pause::Busy => "busy",
                };
                waiting
                    .lock()
                    .expect("waiting lock")
                    .insert(site_id.clone(), Waiting { reason, until });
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
    Ok(ActivityOut {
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
            plan,
            plan_progress,
            default_dest,
            pick_folder,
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
