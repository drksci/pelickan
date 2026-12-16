//! The terminal app: the desktop app's screens drawn in text with Ratatui.
//! Sites → collections → datasets (with filters) → dataset page, plus
//! downloads, search and help over any screen. `↵` opens and `g` gets on
//! every screen. Look: rounded borders, a soft palette led by the site's
//! accent colour, spinners and progress bars, in the spirit of Charm's
//! Bubble Tea and Lip Gloss.

mod palette;
mod ui;

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use pelickan_core::ckan::SearchResult;
use pelickan_core::crash;
use pelickan_core::fetch::{self, FetchClient, Progress, SitePolicy};
use pelickan_core::filter::FileFilter;
use pelickan_core::library::{self, Libraries};
use pelickan_core::preview::{self, Peek};
use pelickan_core::queue::{JobState, Queue};
use pelickan_core::space::Short;
use pelickan_core::store::{Dirs, Sessions, Store};
use pelickan_core::{probe, Collection, Dataset, DatasetQuery, Site, Template};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use tokio::sync::{mpsc, Semaphore};

use crate::ops::{self, FileJob, Outcome};
use crate::style::Theme;
use crate::Global;

/// Something loading in the background.
#[derive(Debug, Clone, Default)]
pub enum Load<T> {
    #[default]
    Idle,
    Loading,
    Ready(T),
    Failed(String),
}

impl<T> Load<T> {
    pub fn ready(&self) -> Option<&T> {
        match self {
            Load::Ready(t) => Some(t),
            _ => None,
        }
    }
    pub fn is_loading(&self) -> bool {
        matches!(self, Load::Loading)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Sites,
    Collections,
    Datasets,
    Dataset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    Search,
    AddSite,
    /// Plan sheet: name globs to keep, globs to drop, extensions, destination.
    PlanNames,
    PlanExclude,
    PlanExts,
    PlanDest,
}

#[derive(Debug, Clone)]
pub enum Overlay {
    Help,
    /// The command palette: what was typed and which row is selected.
    Palette {
        query: String,
        sel: usize,
    },
    Downloads,
    /// Ask before downloading from a host the site does not list.
    AllowHost {
        host: String,
        jobs: Vec<usize>,
    },
    /// Walking every page of a search to plan a bulk get.
    Planning {
        page: u64,
        pages: u64,
    },
    /// A bulk plan, waiting for a yes.
    ConfirmBulk(Box<BulkPlan>),
    /// The folders Pelickan downloads into, with how far along each is.
    Libraries(Vec<(library::Library, library::Stats)>),
    /// A look inside one file: of the open dataset without downloading it, or
    /// (`local`) a file already downloaded, opened from the downloads panel.
    Preview {
        name: String,
        peek: Load<Peek>,
        scroll: u16,
        local: Option<std::path::PathBuf>,
    },
}

/// Every file a search matches, ready to queue once the person agrees.
#[derive(Debug, Clone)]
pub struct BulkPlan {
    pub what: String,
    /// What will be queued: `all` after the filters, with collisions suffixed.
    pub jobs: Vec<FileJob>,
    /// Every file the search matched, before the sheet's filters.
    pub all: Vec<FileJob>,
    pub opts: PlanOpts,
    pub datasets: u64,
    pub bytes: u64,
    pub unknown: usize,
    pub new_hosts: Vec<String>,
    /// Hosts already allowed, so the sheet can recount new ones as it filters.
    pub policy: Option<SitePolicy>,
}

/// What the person typed on the plan sheet. Empty means "no filter".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanOpts {
    pub names: String,
    pub exclude: String,
    pub exts: String,
    /// Destination pattern (`get --to`); empty keeps the template's layout.
    pub to: String,
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

impl PlanOpts {
    pub fn filter(&self) -> FileFilter {
        FileFilter::new(&words(&self.names), &words(&self.exclude), &words(&self.exts))
    }
}

impl BulkPlan {
    pub fn new(
        what: String,
        all: Vec<FileJob>,
        datasets: u64,
        opts: PlanOpts,
        policy: SitePolicy,
    ) -> BulkPlan {
        let mut p = BulkPlan {
            what,
            jobs: vec![],
            all,
            opts,
            datasets,
            bytes: 0,
            unknown: 0,
            new_hosts: vec![],
            policy: Some(policy),
        };
        p.apply();
        p
    }

    /// Recompute what would be queued from the sheet's filters.
    pub fn apply(&mut self) {
        let f = self.opts.filter();
        let mut jobs: Vec<FileJob> = self.all.iter().filter(|j| f.matches(&j.label)).cloned().collect();
        if !self.opts.to.trim().is_empty() {
            let mut taken = std::collections::HashSet::new();
            for j in &mut jobs {
                j.dest = pelickan_core::paths::unique_path(std::mem::take(&mut j.dest), &mut taken);
            }
        }
        self.bytes = jobs.iter().filter_map(|j| j.size.map(|s| s.bytes())).sum();
        self.unknown = jobs.iter().filter(|j| j.size.is_none()).count();
        if let Some(p) = &self.policy {
            self.new_hosts = ops::new_hosts(p, &jobs);
        }
        self.jobs = jobs;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Good,
    Warn,
    Bad,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DlStatus {
    Queued,
    Running,
    Done {
        bytes: u64,
    },
    Exists,
    NeedsPerson,
    NewHost(String),
    Failed(String),
    /// Stopped by the person; the `.part` file stays, so resuming carries on.
    Paused,
    /// Waiting because the drive is nearly full; still in the queue.
    NoSpace,
    /// Held back: its library is moving or its drive is not connected.
    Held(String),
    /// Dropped by the person; gone from the stored queue.
    Cancelled,
}

/// Where a download sits in the Activity list (lower shows first).
fn activity_group(s: &DlStatus) -> u8 {
    match s {
        DlStatus::Running => 0,
        DlStatus::NeedsPerson | DlStatus::NewHost(_) | DlStatus::Failed(_) => 1,
        DlStatus::Queued | DlStatus::Paused | DlStatus::NoSpace | DlStatus::Held(_) => 2,
        DlStatus::Done { .. } | DlStatus::Exists | DlStatus::Cancelled => 3,
    }
}

#[derive(Debug, Clone)]
pub struct Download {
    pub job: FileJob,
    pub site_id: String,
    pub status: DlStatus,
    pub written: u64,
    pub total: Option<u64>,
    pub started: Option<Instant>,
    /// The row in `queue.db`; survives a restart.
    pub qid: Option<i64>,
    /// Read back from the stored queue when the app started.
    pub resumed: bool,
    /// The running task, so pause and cancel can stop it.
    pub abort: Option<tokio::task::AbortHandle>,
}

pub enum Msg {
    Key(KeyEvent),
    Resize,
    Collections(u64, Result<Vec<Collection>, String>),
    Datasets(u64, Result<SearchResult, String>),
    Dataset(u64, Result<Dataset, String>),
    Peeked(u64, Result<Peek, String>),
    Probed(Result<Box<Template>, String>),
    Progress(usize, Progress),
    Finished(usize, Outcome),
    PlanProgress(u64, u64, u64),
    Planned(u64, Result<(Vec<FileJob>, u64), String>),
}

/// Which pane has the keyboard on the dataset list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    List,
    Filters,
}

pub struct App {
    pub theme: Theme,
    pub store: Store,
    pub dirs: Dirs,
    pub sessions: Sessions,
    pub site: Option<Arc<Site>>,
    pub stack: Vec<Screen>,
    pub sites_sel: usize,
    pub collections: Load<Vec<Collection>>,
    pub col_sel: usize,
    pub collection: Option<Collection>,
    pub datasets: Load<SearchResult>,
    pub ds_sel: usize,
    pub page: u64,
    pub query: String,
    pub filters: BTreeSet<(String, String)>,
    pub focus: Focus,
    pub filter_sel: usize,
    pub dataset: Load<Dataset>,
    pub file_sel: usize,
    pub ticked: BTreeSet<usize>,
    pub input: Option<(InputKind, String)>,
    pub overlay: Option<Overlay>,
    pub downloads: Vec<Download>,
    /// The stored download queue (`queue.db`); None if it cannot be opened.
    pub queue: Option<Queue>,
    /// Started with defaults after repeated crashes, or with `--safe`.
    pub safe: bool,
    req_plan: u64,
    /// The plan sheet's filters and destination, kept while it re-plans.
    plan_opts: PlanOpts,
    /// The sheet shown before a re-plan, put back if the new one finds nothing.
    prev_plan: Option<BulkPlan>,
    plan_task: Option<tokio::task::JoinHandle<()>>,
    pub dl_sel: usize,
    /// Set when a download found the drive nearly full; the rest wait.
    pub space: Option<Short>,
    pub toast: Option<(String, ToastKind, Instant)>,
    pub tick: u64,
    /// Throughput samples, one a second while anything runs, for the sparkline.
    pub speed_hist: VecDeque<f64>,
    pub peak_speed: f64,
    pub probing: bool,
    pub motd: usize,
    req_cols: u64,
    req_ds: u64,
    req_d: u64,
    req_peek: u64,
    tx: mpsc::UnboundedSender<Msg>,
    client: FetchClient,
    sems: HashMap<String, Arc<Semaphore>>,
    pub quit: bool,
}

impl App {
    fn new(g: &Global, tx: mpsc::UnboundedSender<Msg>) -> Result<App> {
        let mut app = Self::blank(g, tx)?;
        app.safe = g.safe;
        if g.safe {
            // Safe mode: the site picker, and the stored queue left untouched.
            return Ok(app);
        }
        // Open the chosen or default site straight away; Esc goes to the picker.
        let start = app.store.pick(g.site.as_deref()).ok().map(|s| s.id().to_string());
        if let Some(id) = start {
            if let Some(i) = app.store.sites().iter().position(|s| s.id() == id) {
                app.sites_sel = i;
                app.open_site(i);
            }
        }
        app.resume_stored();
        Ok(app)
    }

    /// Read the stored queue back: interrupted files start again (their
    /// `.part` files resume), failed and waiting ones show in the panel
    /// for `r`.
    fn resume_stored(&mut self) {
        let Some(q) = &self.queue else { return };
        let Ok(jobs) = q.list(
            None,
            &[
                JobState::Queued,
                JobState::Failed,
                JobState::NeedsPerson,
                JobState::BlockedHost,
            ],
        ) else {
            return;
        };
        let mut start = Vec::new();
        for j in jobs {
            let status = match j.state {
                JobState::Queued => DlStatus::Queued,
                JobState::Failed => DlStatus::Failed(j.error.clone().unwrap_or_else(|| "failed".into())),
                JobState::NeedsPerson => DlStatus::NeedsPerson,
                JobState::BlockedHost => DlStatus::NewHost(j.error.clone().unwrap_or_default()),
                JobState::Done => continue,
            };
            if status == DlStatus::Queued {
                start.push(self.downloads.len());
            }
            self.downloads.push(Download {
                job: FileJob::from_queue(&j),
                site_id: j.site_id.clone(),
                status,
                written: 0,
                total: None,
                started: None,
                qid: Some(j.id),
                resumed: true,
                abort: None,
            });
        }
        if self.downloads.is_empty() {
            return;
        }
        let n = start.len();
        let waiting = self.downloads.len() - n;
        self.start(start);
        let mut msg = format!(
            "Resuming {n} download{} from last time",
            if n == 1 { "" } else { "s" }
        );
        if waiting > 0 {
            msg.push_str(&format!(" · {waiting} need attention (t, then r)"));
        }
        self.toast(msg, ToastKind::Info);
    }

    /// An app on the site picker with nothing loading.
    fn blank(g: &Global, tx: mpsc::UnboundedSender<Msg>) -> Result<App> {
        let dirs = Dirs::resolve(g.data_dir.clone(), g.download_dir.clone());
        let store = Store::open(&dirs.data)?;
        let sessions = Sessions::new(&dirs.data);
        let mut app = App {
            theme: Theme::new(),
            store,
            dirs,
            sessions,
            site: None,
            stack: vec![Screen::Sites],
            sites_sel: 0,
            collections: Load::Idle,
            col_sel: 0,
            collection: None,
            datasets: Load::Idle,
            ds_sel: 0,
            page: 0,
            query: String::new(),
            filters: BTreeSet::new(),
            focus: Focus::List,
            filter_sel: 0,
            dataset: Load::Idle,
            file_sel: 0,
            ticked: BTreeSet::new(),
            input: None,
            overlay: None,
            downloads: Vec::new(),
            queue: None,
            safe: false,
            req_plan: 0,
            plan_task: None,
            dl_sel: 0,
            space: None,
            plan_opts: PlanOpts::default(),
            prev_plan: None,
            toast: None,
            tick: 0,
            speed_hist: VecDeque::new(),
            peak_speed: 0.0,
            probing: false,
            motd: 0,
            req_cols: 0,
            req_ds: 0,
            req_d: 0,
            req_peek: 0,
            tx,
            client: fetch::client(),
            sems: HashMap::new(),
            quit: false,
        };
        match Queue::open(&app.dirs.data) {
            Ok(q) => app.queue = Some(q),
            Err(e) => app.toast(
                format!("{e}; downloads will not survive a restart"),
                ToastKind::Warn,
            ),
        }
        Ok(app)
    }

    pub fn screen(&self) -> Screen {
        *self.stack.last().unwrap_or(&Screen::Sites)
    }

    pub fn toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        self.toast = Some((text.into(), kind, Instant::now()));
    }

    fn next_req(counter: &mut u64) -> u64 {
        *counter += 1;
        *counter
    }

    fn open_site(&mut self, i: usize) {
        let Some(s) = self.store.sites().get(i) else {
            return;
        };
        let t = s.template.clone();
        self.motd =
            (crate::fmt::now() as usize / 60) % t.branding.as_ref().map(|b| b.motd.len().max(1)).unwrap_or(1);
        self.site = Some(Arc::new(Site::new(t)));
        self.stack = vec![Screen::Sites, Screen::Collections];
        self.collection = None;
        self.datasets = Load::Idle;
        self.dataset = Load::Idle;
        self.col_sel = 0;
        self.load_collections();
    }

    fn load_collections(&mut self) {
        let Some(site) = self.site.clone() else { return };
        let id = Self::next_req(&mut self.req_cols);
        self.collections = Load::Loading;
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let r = site.collections().await.map_err(|e| e.to_string());
            let _ = tx.send(Msg::Collections(id, r));
        });
    }

    fn load_datasets(&mut self) {
        let Some(site) = self.site.clone() else { return };
        let id = Self::next_req(&mut self.req_ds);
        self.datasets = Load::Loading;
        self.ds_sel = 0;
        let tx = self.tx.clone();
        let col = self.collection.clone();
        let text = self.query.clone();
        let filters: Vec<(String, String)> = self.filters.iter().cloned().collect();
        let page = self.page;
        tokio::spawn(async move {
            let q = DatasetQuery {
                collection: col.as_ref(),
                text: (!text.trim().is_empty()).then_some(text.as_str()),
                filters,
                page,
                ..Default::default()
            };
            let r = site.datasets(&q).await.map_err(|e| e.to_string());
            let _ = tx.send(Msg::Datasets(id, r));
        });
    }

    fn load_dataset(&mut self, name: String) {
        let Some(site) = self.site.clone() else { return };
        let id = Self::next_req(&mut self.req_d);
        self.dataset = Load::Loading;
        self.file_sel = 0;
        self.ticked.clear();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let r = site.dataset(&name).await.map_err(|e| e.to_string());
            let _ = tx.send(Msg::Dataset(id, r));
        });
    }

    /// Look inside the selected file of the open dataset (`v`).
    fn preview_selected(&mut self) {
        let (Some(site), Some(d)) = (self.site.clone(), self.dataset.ready().cloned()) else {
            return;
        };
        let resources = d.resources();
        let Some(r) = resources.get(self.file_sel) else {
            return;
        };
        let name = pelickan_core::paths::file_name(r);
        let id = Self::next_req(&mut self.req_peek);
        self.overlay = Some(Overlay::Preview {
            name,
            peek: Load::Loading,
            scroll: 0,
            local: None,
        });
        let policy = SitePolicy::from_template(&site.template, &self.approved_hosts());
        let session = ops::session_for(&site, &self.sessions);
        let (tx, client, index) = (self.tx.clone(), self.client.clone(), self.file_sel);
        tokio::spawn(async move {
            let r = preview::peek_resource(&client, &site, &d, index, &policy, session.as_ref())
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(Msg::Peeked(id, r));
        });
    }

    /// Look inside the selected finished download (`v` in the downloads panel).
    fn preview_download(&mut self) {
        let Some(d) = self.downloads.get(self.dl_sel) else {
            return;
        };
        if !matches!(d.status, DlStatus::Done { .. } | DlStatus::Exists) {
            return;
        }
        self.preview_local(d.job.dest.clone());
    }

    fn preview_local(&mut self, path: std::path::PathBuf) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let id = Self::next_req(&mut self.req_peek);
        self.overlay = Some(Overlay::Preview {
            name,
            peek: Load::Loading,
            scroll: 0,
            local: Some(path.clone()),
        });
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let r = if path.is_file() {
                preview::peek_file(&path).await.map_err(|e| e.to_string())
            } else {
                Err("The file isn't in its folder any more. Was it moved, or is the drive unplugged?".into())
            };
            let _ = tx.send(Msg::Peeked(id, r));
        });
    }

    fn scroll_preview(&mut self, by: i32) {
        if let Some(Overlay::Preview { scroll, peek, .. }) = self.overlay.as_mut() {
            // Stop at the last line, so scrolling back up answers at once.
            let last = peek.ready().map(|p| crate::peek::lines(p, 80).len()).unwrap_or(0);
            let last = last.saturating_sub(1).min(usize::from(u16::MAX)) as i32;
            *scroll = (i32::from(*scroll) + by).clamp(0, last) as u16;
        }
    }

    fn push(&mut self, s: Screen) {
        self.stack.push(s);
    }

    fn back(&mut self) {
        if self.stack.len() > 1 {
            self.stack.pop();
        }
    }

    pub fn current_site_id(&self) -> Option<String> {
        self.site.as_ref().map(|s| s.template.id.clone())
    }

    fn approved_hosts(&self) -> Vec<String> {
        self.current_site_id()
            .and_then(|id| {
                self.store
                    .sites()
                    .iter()
                    .find(|s| s.id() == id)
                    .map(|s| s.approved_file_hosts.clone())
            })
            .unwrap_or_default()
    }

    /// Facet rows on the dataset list: (field, value, count, active).
    pub fn facet_rows(&self) -> Vec<(String, String, u64, bool)> {
        let mut rows = Vec::new();
        if let Some(r) = self.datasets.ready() {
            for (field, items) in &r.facets {
                for it in items.iter().take(8) {
                    let active = self.filters.contains(&(field.clone(), it.name.clone()));
                    rows.push((field.clone(), it.name.clone(), it.count, active));
                }
            }
        }
        // Active filters always show, even if the facet no longer lists them.
        for (f, v) in &self.filters {
            if !rows.iter().any(|(rf, rv, _, _)| rf == f && rv == v) {
                rows.push((f.clone(), v.clone(), 0, true));
            }
        }
        rows
    }

    // ── downloads ────────────────────────────────────────────────────────

    fn queue(&mut self, jobs: Vec<FileJob>) {
        crash::note(&format!("queue {} files", jobs.len()));
        let Some(site) = self.site.clone() else { return };
        if jobs.is_empty() {
            self.toast("Nothing to get here", ToastKind::Info);
            return;
        }
        let n = jobs.len();
        let mut idx: Vec<usize> = Vec::new();
        for job in jobs {
            let qid = self
                .queue
                .as_ref()
                .and_then(|q| q.enqueue(&job.to_queue(&site.template.id)).ok());
            // The same file again: reuse its row, unless it is on its way.
            let same = qid.and_then(|id| self.downloads.iter().position(|d| d.qid == Some(id)));
            if let Some(i) = same {
                if matches!(self.downloads[i].status, DlStatus::Running | DlStatus::Queued) {
                    continue;
                }
                let d = &mut self.downloads[i];
                d.job = job;
                d.status = DlStatus::Queued;
                d.written = 0;
                d.total = None;
                d.resumed = false;
                idx.push(i);
                continue;
            }
            idx.push(self.downloads.len());
            self.downloads.push(Download {
                job,
                site_id: site.template.id.clone(),
                status: DlStatus::Queued,
                written: 0,
                total: None,
                started: None,
                qid,
                resumed: false,
                abort: None,
            });
        }
        if idx.is_empty() {
            self.toast("Already on its way", ToastKind::Info);
            return;
        }
        // Ask first about any host the site does not list.
        let policy = SitePolicy::from_template(&site.template, &self.approved_hosts());
        let jobs: Vec<FileJob> = idx.iter().map(|i| self.downloads[*i].job.clone()).collect();
        if let Some(host) = ops::new_hosts(&policy, &jobs).into_iter().next() {
            self.overlay = Some(Overlay::AllowHost { host, jobs: idx });
            return;
        }
        self.start(idx);
        self.toast(
            format!(
                "Getting {n} {}",
                site.template.resource_noun()[if n == 1 { 0 } else { 1 }]
            ),
            ToastKind::Good,
        );
    }

    /// The site with this id: the open one, or one built from its template.
    fn site_by_id(&self, id: &str) -> Option<Arc<Site>> {
        if let Some(s) = self.site.as_ref().filter(|s| s.template.id == id) {
            return Some(s.clone());
        }
        let i = self.store.sites().iter().find(|s| s.id() == id)?;
        Some(Arc::new(Site::new(i.template.clone())))
    }

    fn start(&mut self, idx: Vec<usize>) {
        // One batch per site: each has its own policy, session and limit.
        let mut sites: Vec<String> = Vec::new();
        for i in &idx {
            if let Some(d) = self.downloads.get(*i) {
                if !sites.contains(&d.site_id) {
                    sites.push(d.site_id.clone());
                }
            }
        }
        for sid in sites {
            let mine: Vec<usize> = idx
                .iter()
                .copied()
                .filter(|i| self.downloads.get(*i).is_some_and(|d| d.site_id == sid))
                .collect();
            let Some(site) = self.site_by_id(&sid) else {
                for i in mine {
                    self.downloads[i].status = DlStatus::Failed("site is not installed".into());
                }
                continue;
            };
            let approved = self
                .store
                .sites()
                .iter()
                .find(|s| s.id() == sid)
                .map(|s| s.approved_file_hosts.clone())
                .unwrap_or_default();
            let policy = Arc::new(SitePolicy::from_template(&site.template, &approved));
            let session = ops::session_for(&site, &self.sessions);
            let sem = self
                .sems
                .entry(sid.clone())
                .or_insert_with(|| Arc::new(Semaphore::new(site.template.max_concurrent().min(3) as usize)))
                .clone();
            for i in mine {
                let job = self.downloads[i].job.clone();
                self.downloads[i].status = DlStatus::Queued;
                let (tx, client, policy, session, sem) = (
                    self.tx.clone(),
                    self.client.clone(),
                    policy.clone(),
                    session.clone(),
                    sem.clone(),
                );
                let h = tokio::spawn(async move {
                    let _permit = sem.acquire_owned().await.expect("open");
                    let ptx = tx.clone();
                    let mut last = Instant::now() - Duration::from_secs(1);
                    let mut cb = move |p: Progress| {
                        if last.elapsed() > Duration::from_millis(100) || p.total == Some(p.written) {
                            last = Instant::now();
                            let _ = ptx.send(Msg::Progress(i, p));
                        }
                    };
                    let o = ops::run_job(&client, &policy, session.as_ref(), &job, &mut cb).await;
                    let _ = tx.send(Msg::Finished(i, o));
                });
                self.downloads[i].abort = Some(h.abort_handle());
            }
        }
    }

    /// Walk every page of the current search and plan every file.
    fn plan_all(&mut self) {
        let Some(site) = self.site.clone() else { return };
        let id = Self::next_req(&mut self.req_plan);
        if let Some(h) = self.plan_task.take() {
            h.abort();
        }
        if let Some(Overlay::ConfirmBulk(p)) = self.overlay.take() {
            self.prev_plan = Some(*p);
        }
        self.overlay = Some(Overlay::Planning { page: 0, pages: 0 });
        let to = self.plan_opts.to.trim().to_string();
        let root = self.dirs.downloads.join(ops::site_dir(&site.template));
        let (col, text, filters) = (
            self.collection.clone(),
            self.query.clone(),
            self.filters.iter().cloned().collect::<Vec<_>>(),
        );
        let tx = self.tx.clone();
        self.plan_task = Some(tokio::spawn(async move {
            let q = ops::BulkQuery {
                collection: col.as_ref(),
                text: (!text.trim().is_empty()).then_some(text.as_str()),
                filters,
                since: None,
                to: (!to.is_empty()).then_some(to.as_str()),
            };
            let ptx = tx.clone();
            let r = ops::plan_bulk(&site, &root, &q, u64::MAX, &|_| true, |p, n| {
                let _ = ptx.send(Msg::PlanProgress(id, p, n));
            })
            .await
            .map_err(|e| e.to_string());
            let _ = tx.send(Msg::Planned(id, r));
        }));
    }

    fn cancel_plan(&mut self) {
        if let Some(h) = self.plan_task.take() {
            h.abort();
        }
        self.req_plan += 1;
    }

    pub fn download_summary(&self) -> (usize, usize, usize, usize) {
        let mut running = 0;
        let mut queued = 0;
        let mut done = 0;
        let mut failed = 0;
        for d in &self.downloads {
            match d.status {
                DlStatus::Running => running += 1,
                DlStatus::Queued => queued += 1,
                DlStatus::Done { .. } | DlStatus::Exists => done += 1,
                DlStatus::Paused | DlStatus::Cancelled | DlStatus::NoSpace | DlStatus::Held(_) => {}
                _ => failed += 1,
            }
        }
        (running, queued, done, failed)
    }

    /// Every ~1 s, record the throughput while something is running.
    pub fn sample_speed(&mut self) {
        if !self.tick.is_multiple_of(11) || !self.downloads.iter().any(|d| d.status == DlStatus::Running) {
            return;
        }
        let s = self.speed();
        self.peak_speed = self.peak_speed.max(s);
        self.speed_hist.push_back(s);
        while self.speed_hist.len() > 24 {
            self.speed_hist.pop_front();
        }
    }

    /// Files and bytes got this session.
    pub fn session_totals(&self) -> (usize, u64) {
        self.downloads.iter().fold((0, 0), |(n, b), d| match d.status {
            DlStatus::Done { bytes } => (n + 1, b + bytes),
            _ => (n, b),
        })
    }

    /// Bytes per second across running downloads.
    pub fn speed(&self) -> f64 {
        self.downloads
            .iter()
            .filter(|d| d.status == DlStatus::Running)
            .filter_map(|d| {
                let t = d.started?.elapsed().as_secs_f64();
                (t > 0.2).then(|| d.written as f64 / t)
            })
            .sum()
    }

    fn get_here(&mut self, all: bool) {
        let Some(site) = self.site.clone() else { return };
        let root: PathBuf = self.dirs.downloads.join(ops::site_dir(&site.template));
        let slug = self.collection.as_ref().map(|c| c.slug.clone());
        match self.screen() {
            Screen::Dataset => {
                let Some(d) = self.dataset.ready().cloned() else {
                    return;
                };
                let ticked = self.ticked.clone();
                let sel = self.file_sel;
                let jobs = ops::plan_dataset(&site, &root, slug.as_deref(), &d, |i, _| {
                    all || if ticked.is_empty() {
                        i == sel
                    } else {
                        ticked.contains(&i)
                    }
                });
                self.queue(jobs);
            }
            Screen::Datasets => {
                let Some(d) = self
                    .datasets
                    .ready()
                    .and_then(|r| r.results.get(self.ds_sel))
                    .cloned()
                else {
                    return;
                };
                let jobs = ops::plan_dataset(&site, &root, slug.as_deref(), &d, |_, _| true);
                self.queue(jobs);
            }
            Screen::Collections => self.toast(
                "Whole collections: use `pelickan get --collection <slug>` (with a preflight)",
                ToastKind::Info,
            ),
            Screen::Sites => {}
        }
    }

    // ── messages ─────────────────────────────────────────────────────────

    fn on_msg(&mut self, m: Msg) {
        match m {
            Msg::Key(k) => self.on_key(k),
            Msg::Resize => {}
            Msg::Collections(id, r) if id == self.req_cols => {
                self.collections = match r {
                    Ok(c) => Load::Ready(c),
                    Err(e) => Load::Failed(e),
                }
            }
            Msg::Datasets(id, r) if id == self.req_ds => {
                self.datasets = match r {
                    Ok(c) => Load::Ready(c),
                    Err(e) => Load::Failed(e),
                }
            }
            Msg::Dataset(id, r) if id == self.req_d => {
                self.dataset = match r {
                    Ok(c) => Load::Ready(c),
                    Err(e) => Load::Failed(e),
                }
            }
            Msg::Peeked(id, r) if id == self.req_peek => {
                if let Some(Overlay::Preview { peek, .. }) = self.overlay.as_mut() {
                    *peek = match r {
                        Ok(p) => Load::Ready(p),
                        Err(e) => Load::Failed(e),
                    }
                }
            }
            Msg::Collections(..) | Msg::Datasets(..) | Msg::Dataset(..) | Msg::Peeked(..) => {}
            Msg::Probed(r) => {
                self.probing = false;
                match r {
                    Ok(t) => {
                        let name = t.name.clone();
                        let id = t.id.clone();
                        self.store.install(*t, "probe");
                        if let Err(e) = self.store.save() {
                            self.toast(e.to_string(), ToastKind::Bad);
                        }
                        if let Some(i) = self.store.sites().iter().position(|s| s.id() == id) {
                            self.sites_sel = i;
                            self.open_site(i);
                        }
                        self.toast(format!("Added {name}"), ToastKind::Good);
                    }
                    Err(e) => self.toast(e, ToastKind::Bad),
                }
            }
            Msg::Progress(i, p) => {
                if let Some(d) = self.downloads.get_mut(i) {
                    if d.status == DlStatus::Queued {
                        d.status = DlStatus::Running;
                        d.started = Some(Instant::now());
                    }
                    d.written = p.written;
                    d.total = p.total;
                }
            }
            Msg::PlanProgress(id, page, pages) if id == self.req_plan => {
                if let Some(Overlay::Planning { .. }) = self.overlay {
                    self.overlay = Some(Overlay::Planning { page, pages });
                }
            }
            Msg::PlanProgress(..) => {}
            Msg::Planned(id, r) if id == self.req_plan => {
                self.plan_task = None;
                if !matches!(self.overlay, Some(Overlay::Planning { .. })) {
                    return;
                }
                self.overlay = None;
                let prev = self.prev_plan.take();
                let (jobs, datasets) = match r {
                    Ok(x) => x,
                    Err(e) => return self.keep_sheet(prev, e),
                };
                let Some(site) = self.site.clone() else { return };
                if jobs.is_empty() {
                    return self.keep_sheet(prev, "Nothing to get in these matches".into());
                }
                let policy = SitePolicy::from_template(&site.template, &self.approved_hosts());
                let what = match (&self.collection, self.query.trim()) {
                    (Some(c), "") => c.label.clone(),
                    (Some(c), q) => format!("{} · “{q}”", c.label),
                    (None, "") => "every dataset".to_string(),
                    (None, q) => format!("“{q}”"),
                };
                let opts = self.plan_opts.clone();
                self.overlay = Some(Overlay::ConfirmBulk(Box::new(BulkPlan::new(
                    what, jobs, datasets, opts, policy,
                ))));
            }
            Msg::Planned(..) => {}
            Msg::Finished(i, o) => {
                let page = match (&o, self.downloads.get(i)) {
                    (Outcome::Unavailable { .. }, Some(d)) => self
                        .site_by_id(&d.site_id)
                        .map(|s| ops::portal_page(&s, &d.job.dataset_name))
                        .unwrap_or_default(),
                    _ => String::new(),
                };
                if let (Outcome::Done { bytes, .. }, Some(d)) = (&o, self.downloads.get(i)) {
                    if let Some(site) = self.site_by_id(&d.site_id) {
                        let (job, bytes) = (d.job.clone(), *bytes);
                        tokio::spawn(async move {
                            let _ = pelickan_core::provenance::record(&site, &job, bytes).await;
                        });
                    }
                }
                let Some(d) = self.downloads.get_mut(i) else {
                    return;
                };
                // A result that raced a pause or cancel is ignored.
                if matches!(d.status, DlStatus::Paused | DlStatus::Cancelled) {
                    return;
                }
                if let (Some(q), Some(id)) = (&self.queue, d.qid) {
                    let (state, err) = ops::state_of(&o);
                    let _ = q.set_state(id, state, err.as_deref());
                }
                d.status = match o {
                    Outcome::Done { bytes, .. } => {
                        d.written = bytes;
                        DlStatus::Done { bytes }
                    }
                    Outcome::AlreadyThere => DlStatus::Exists,
                    Outcome::NeedsPerson { .. } => DlStatus::NeedsPerson,
                    Outcome::NewHost { rule } => DlStatus::NewHost(rule),
                    Outcome::Unavailable { status } => DlStatus::Failed(ops::unavailable_text(status, &page)),
                    Outcome::NoLink => DlStatus::Failed("no link".into()),
                    Outcome::NoSpace(short) => {
                        self.space.get_or_insert(short);
                        DlStatus::NoSpace
                    }
                    Outcome::Held(why) => DlStatus::Held(why),
                    Outcome::Busy(e) | Outcome::Failed(e) => DlStatus::Failed(e),
                };
                d.abort = None;
                let (label, status, site_id) = (d.job.label.clone(), d.status.clone(), d.site_id.clone());
                match status {
                    DlStatus::Done { .. } => self.toast(format!("✓ {}", crate::fmt::truncate_middle(&label, 40)), ToastKind::Good),
                    DlStatus::NeedsPerson => self.toast(
                        format!("The portal wants a person to confirm. Clear it in your browser, then: pelickan session set {site_id}"),
                        ToastKind::Warn,
                    ),
                    DlStatus::Failed(e) => self.toast(format!("✗ {}: {e}", crate::fmt::truncate_middle(&label, 30)), ToastKind::Bad),
                    DlStatus::NoSpace => self.pause_for_space(),
                    _ => {}
                }
            }
        }
    }

    /// The drive is nearly full: files not started yet wait in the queue
    /// (no point trying each one), and the person is told once.
    fn pause_for_space(&mut self) {
        for d in &mut self.downloads {
            if d.status == DlStatus::Queued {
                if let Some(h) = d.abort.take() {
                    h.abort();
                }
                d.status = DlStatus::NoSpace;
            }
        }
        if let Some(s) = &self.space {
            let msg = space_text(s);
            self.toast(msg, ToastKind::Warn);
        }
    }

    /// `L`: the libraries, read fresh.
    fn open_libraries(&mut self) {
        let mut libs = Libraries::open(&self.dirs.data);
        let jobs = self
            .queue
            .as_ref()
            .and_then(|q| q.list(None, &[]).ok())
            .unwrap_or_default();
        let store = &self.store;
        let depth = |site: &str| {
            store
                .find(site)
                .map(|s| library::layout_depth(&s.template))
                .unwrap_or(4)
        };
        if let Err(e) = libs.adopt(&jobs, &depth) {
            self.toast(format!("Could not save the library list: {e}"), ToastKind::Warn);
        }
        self.overlay = Some(Overlay::Libraries(libs.stats(&jobs)));
    }

    /// A re-plan found nothing or failed: say so, and put the old sheet back.
    fn keep_sheet(&mut self, prev: Option<BulkPlan>, why: String) {
        if let Some(p) = prev {
            self.plan_opts = p.opts.clone();
            self.overlay = Some(Overlay::ConfirmBulk(Box::new(p)));
        }
        self.toast(why, ToastKind::Warn);
    }

    /// Open the one-line editor for a plan sheet field.
    fn edit_plan_field(&mut self, kind: InputKind) {
        let Some(Overlay::ConfirmBulk(p)) = &self.overlay else {
            return;
        };
        let cur = match kind {
            InputKind::PlanNames => p.opts.names.clone(),
            InputKind::PlanExclude => p.opts.exclude.clone(),
            InputKind::PlanExts => p.opts.exts.clone(),
            _ => p.opts.to.clone(),
        };
        self.input = Some((kind, cur));
    }

    /// Download indices in the order Activity shows them: running, then
    /// what needs the person, then queued and paused, then finished.
    pub fn activity_order(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.downloads.len()).collect();
        v.sort_by_key(|i| activity_group(&self.downloads[*i].status));
        v
    }

    /// The download under the Activity cursor.
    fn selected_download(&self) -> Option<usize> {
        self.activity_order().get(self.dl_sel).copied()
    }

    fn can_retry(s: &DlStatus) -> bool {
        matches!(
            s,
            DlStatus::Failed(_)
                | DlStatus::NeedsPerson
                | DlStatus::NewHost(_)
                | DlStatus::NoSpace
                | DlStatus::Held(_)
        )
    }

    /// `p`: stop the selected download (keeping its partial file) or carry on.
    fn toggle_pause(&mut self) {
        let Some(i) = self.selected_download() else { return };
        match self.downloads[i].status {
            DlStatus::Running | DlStatus::Queued => {
                let d = &mut self.downloads[i];
                if let Some(h) = d.abort.take() {
                    h.abort();
                }
                d.status = DlStatus::Paused;
                self.toast("Paused. Press p again to carry on", ToastKind::Info);
            }
            DlStatus::Paused | DlStatus::NoSpace | DlStatus::Held(_) => {
                self.space = None;
                self.start(vec![i]);
                self.toast("Carrying on", ToastKind::Info);
            }
            _ => {}
        }
    }

    /// `c`: drop the selected download from the queue for good.
    fn cancel_selected(&mut self) {
        let Some(i) = self.selected_download() else { return };
        let d = &mut self.downloads[i];
        if matches!(
            d.status,
            DlStatus::Done { .. } | DlStatus::Exists | DlStatus::Cancelled
        ) {
            return;
        }
        if let Some(h) = d.abort.take() {
            h.abort();
        }
        if let (Some(q), Some(id)) = (&self.queue, d.qid.take()) {
            let _ = q.remove(id);
        }
        d.status = DlStatus::Cancelled;
        self.toast("Cancelled", ToastKind::Info);
    }

    /// `r`: retry the selected file if it needs it, else every one that does.
    fn retry_selected_or_all(&mut self) {
        match self.selected_download() {
            Some(i) if Self::can_retry(&self.downloads[i].status) => {
                self.space = None;
                self.start(vec![i]);
                self.toast("Retrying 1", ToastKind::Info);
            }
            _ => self.retry_failed(),
        }
    }

    fn retry_failed(&mut self) {
        let retry: Vec<usize> = self
            .downloads
            .iter()
            .enumerate()
            .filter(|(_, d)| Self::can_retry(&d.status))
            .map(|(i, _)| i)
            .collect();
        let n = retry.len();
        self.space = None;
        self.start(retry);
        self.toast(format!("Retrying {n}"), ToastKind::Info);
    }

    fn clear_finished(&mut self) {
        let before = self.downloads.len();
        // Clear finished entries (indices of running jobs stay valid
        // because only trailing finished entries are dropped).
        while self.downloads.last().is_some_and(|d| {
            matches!(
                d.status,
                DlStatus::Done { .. } | DlStatus::Exists | DlStatus::Cancelled
            )
        }) {
            self.downloads.pop();
        }
        let n = before - self.downloads.len();
        if let Some(q) = &self.queue {
            let _ = q.clear(None, false);
        }
        self.dl_sel = self.dl_sel.min(self.downloads.len().saturating_sub(1));
        self.toast(format!("Cleared {n}"), ToastKind::Info);
    }

    fn send_feedback(&mut self) {
        let u = pelickan_core::feedback::url(
            pelickan_core::feedback::Kind::Feedback,
            "tui",
            self.current_site_id().as_deref(),
        );
        match pelickan_core::feedback::open_in_browser(&u) {
            Ok(()) => self.toast("Opened a feedback issue in your browser", ToastKind::Info),
            Err(_) => self.toast(format!("Feedback: {u}"), ToastKind::Info),
        }
    }

    fn start_search(&mut self) {
        let pre = if self.screen() == Screen::Datasets {
            self.query.clone()
        } else {
            String::new()
        };
        self.input = Some((InputKind::Search, pre));
    }

    /// "Get everything here": every match on a list, every file on a dataset.
    fn get_everything(&mut self) {
        match self.screen() {
            Screen::Datasets if self.site.is_some() => {
                self.plan_opts = PlanOpts::default();
                self.prev_plan = None;
                self.plan_all();
            }
            _ => self.get_here(true),
        }
    }

    fn page_by(&mut self, forward: bool) {
        let total = self.datasets.ready().map(|r| r.count).unwrap_or(0);
        let rows = self.site.as_ref().map(|s| s.template.page_size()).unwrap_or(50) as u64;
        if forward && (self.page + 1) * rows < total {
            self.page += 1;
            self.load_datasets();
        } else if !forward && self.page > 0 {
            self.page -= 1;
            self.load_datasets();
        }
    }

    /// Every palette entry and every shortcut ends up here.
    fn run_action(&mut self, a: palette::Action) {
        use palette::Action as A;
        let screen = self.screen();
        match a {
            A::Open => match screen {
                Screen::Sites => self.open_site(self.sites_sel),
                Screen::Collections => self.keys_collections(Self::press(KeyCode::Enter)),
                Screen::Datasets => self.keys_datasets(Self::press(KeyCode::Enter)),
                Screen::Dataset => self.get_here(false),
            },
            A::Get => self.get_here(false),
            A::GetAll => self.get_everything(),
            A::Search => self.start_search(),
            A::Filters => {
                if screen == Screen::Datasets {
                    self.focus = Focus::Filters;
                }
            }
            A::NextPage => self.page_by(true),
            A::PrevPage => self.page_by(false),
            A::Refresh => match screen {
                Screen::Collections => self.load_collections(),
                Screen::Datasets => self.load_datasets(),
                _ => {}
            },
            A::Tick => self.keys_dataset(Self::press(KeyCode::Char(' '))),
            A::TickAll => self.keys_dataset(Self::press(KeyCode::Char('a'))),
            A::PortalPage => self.keys_dataset(Self::press(KeyCode::Char('o'))),
            A::AddPortal => self.input = Some((InputKind::AddSite, String::new())),
            A::SetDefault => self.keys_sites(Self::press(KeyCode::Char('d'))),
            A::Downloads => self.overlay = Some(Overlay::Downloads),
            A::Libraries => self.open_libraries(),
            A::RetryFailed => self.retry_failed(),
            A::ClearFinished => self.clear_finished(),
            A::Back => self.back(),
            A::Feedback => self.send_feedback(),
            A::Help => self.overlay = Some(Overlay::Help),
            A::Quit => self.quit = true,
        }
    }

    fn press(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn on_palette_key(&mut self, k: KeyEvent, mut query: String, mut sel: usize) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        let n = palette::matches(self.screen(), &query).len();
        match k.code {
            KeyCode::Esc => {
                self.overlay = None;
                return;
            }
            KeyCode::Enter => {
                let hit = palette::matches(self.screen(), &query).get(sel).map(|e| e.action);
                self.overlay = None;
                if let Some(a) = hit {
                    self.run_action(a);
                }
                return;
            }
            KeyCode::Up => sel = sel.saturating_sub(1),
            KeyCode::Down => sel = (sel + 1).min(n.saturating_sub(1)),
            KeyCode::Char('p') if ctrl => sel = sel.saturating_sub(1),
            KeyCode::Char('n') if ctrl => sel = (sel + 1).min(n.saturating_sub(1)),
            KeyCode::Char('k') if ctrl => {
                self.overlay = None;
                return;
            }
            KeyCode::Backspace => {
                query.pop();
                sel = 0;
            }
            KeyCode::Char(c) if !ctrl => {
                query.push(c);
                sel = 0;
            }
            _ => {}
        }
        self.overlay = Some(Overlay::Palette { query, sel });
    }

    fn on_key(&mut self, k: KeyEvent) {
        if k.kind != KeyEventKind::Press {
            return;
        }
        if k.modifiers.contains(KeyModifiers::CONTROL) && matches!(k.code, KeyCode::Char('c')) {
            self.quit = true;
            return;
        }
        if let Some((kind, buf)) = self.input.as_mut() {
            match k.code {
                KeyCode::Esc => self.input = None,
                KeyCode::Enter => {
                    let (kind, text) = (*kind, buf.trim().to_string());
                    self.input = None;
                    self.submit(kind, text);
                }
                KeyCode::Backspace => {
                    buf.pop();
                }
                KeyCode::Char(c) => buf.push(c),
                _ => {}
            }
            return;
        }
        if let Some(o) = self.overlay.clone() {
            match o {
                Overlay::AllowHost { host, jobs } => match k.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') => {
                        if let Some(id) = self.current_site_id() {
                            self.store.approve_file_host(&id, &host);
                            let _ = self.store.save();
                        }
                        self.overlay = None;
                        let n = jobs.len();
                        self.start(jobs);
                        self.toast(format!("Allowed {host}; getting {n}"), ToastKind::Good);
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                        for i in &jobs {
                            if let Some(d) = self.downloads.get_mut(*i) {
                                d.status = DlStatus::NewHost(host.clone());
                            }
                        }
                        self.overlay = None;
                        self.toast(format!("Not getting files from {host}"), ToastKind::Warn);
                    }
                    _ => {}
                },
                Overlay::Planning { .. } => {
                    if matches!(k.code, KeyCode::Esc | KeyCode::Char('q')) {
                        self.cancel_plan();
                        self.overlay = None;
                        self.toast("Planning cancelled", ToastKind::Info);
                    }
                }
                Overlay::ConfirmBulk(plan) => match k.code {
                    KeyCode::Char('n') => self.edit_plan_field(InputKind::PlanNames),
                    KeyCode::Char('e') => self.edit_plan_field(InputKind::PlanExclude),
                    KeyCode::Char('t') => self.edit_plan_field(InputKind::PlanExts),
                    KeyCode::Char('d') => self.edit_plan_field(InputKind::PlanDest),
                    KeyCode::Char('y') | KeyCode::Enter => {
                        if plan.jobs.is_empty() {
                            return self.toast("The filters leave no files", ToastKind::Warn);
                        }
                        self.overlay = None;
                        self.queue(plan.jobs);
                    }
                    KeyCode::Esc | KeyCode::Char('q') => {
                        self.overlay = None;
                        self.toast("Nothing queued", ToastKind::Info);
                    }
                    _ => {}
                },
                Overlay::Palette { query, sel } => self.on_palette_key(k, query, sel),
                Overlay::Help => {
                    if matches!(k.code, KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q')) {
                        self.overlay = None;
                    }
                }
                Overlay::Libraries(_) => {
                    if matches!(k.code, KeyCode::Esc | KeyCode::Char('L') | KeyCode::Char('q')) {
                        self.overlay = None;
                    }
                }
                Overlay::Preview { local, .. } => match k.code {
                    KeyCode::Esc | KeyCode::Char('v') | KeyCode::Char('q') => {
                        self.req_peek += 1; // a late answer is dropped
                                            // A downloaded file's preview goes back to the downloads panel.
                        self.overlay = local.map(|_| Overlay::Downloads);
                    }
                    KeyCode::Char('r') => match local {
                        Some(path) => self.preview_local(path),
                        None => self.preview_selected(),
                    },
                    KeyCode::Up | KeyCode::Char('k') => self.scroll_preview(-1),
                    KeyCode::Down | KeyCode::Char('j') => self.scroll_preview(1),
                    KeyCode::PageUp => self.scroll_preview(-10),
                    KeyCode::PageDown | KeyCode::Char(' ') => self.scroll_preview(10),
                    KeyCode::Home => self.scroll_preview(-i32::from(u16::MAX)),
                    _ => {}
                },
                Overlay::Downloads => match k.code {
                    KeyCode::Esc | KeyCode::Char('t') | KeyCode::Char('q') => self.overlay = None,
                    KeyCode::Char('p') => self.toggle_pause(),
                    KeyCode::Char('c') => self.cancel_selected(),
                    KeyCode::Up | KeyCode::Char('k') => self.dl_sel = self.dl_sel.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => {
                        self.dl_sel = (self.dl_sel + 1).min(self.downloads.len().saturating_sub(1))
                    }
                    KeyCode::Char('r') => self.retry_selected_or_all(),
                    KeyCode::Char('x') => self.clear_finished(),
                    KeyCode::Char('v') | KeyCode::Enter => self.preview_download(),
                    _ => {}
                },
            }
            return;
        }

        // Global keys.
        match k.code {
            KeyCode::Char('q') => {
                self.quit = true;
                return;
            }
            KeyCode::Char('?') => {
                self.overlay = Some(Overlay::Help);
                return;
            }
            KeyCode::Char('t') => {
                self.overlay = Some(Overlay::Downloads);
                return;
            }
            KeyCode::Char('L') => {
                self.open_libraries();
                return;
            }
            KeyCode::Char('f') => {
                self.send_feedback();
                return;
            }
            KeyCode::Char(':') => {
                self.overlay = Some(Overlay::Palette {
                    query: String::new(),
                    sel: 0,
                });
                return;
            }
            KeyCode::Char('k') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                self.overlay = Some(Overlay::Palette {
                    query: String::new(),
                    sel: 0,
                });
                return;
            }
            KeyCode::Char('/') if self.screen() != Screen::Sites || self.site.is_some() => {
                self.start_search();
                return;
            }
            KeyCode::Char('g') => {
                self.get_here(false);
                return;
            }
            KeyCode::Char('b') => {
                self.get_everything();
                return;
            }
            KeyCode::Esc | KeyCode::Left | KeyCode::Backspace | KeyCode::Char('h') => {
                if self.screen() == Screen::Datasets && self.focus == Focus::Filters {
                    self.focus = Focus::List;
                } else {
                    self.back();
                }
                return;
            }
            _ => {}
        }

        match self.screen() {
            Screen::Sites => self.keys_sites(k),
            Screen::Collections => self.keys_collections(k),
            Screen::Datasets => self.keys_datasets(k),
            Screen::Dataset => self.keys_dataset(k),
        }
    }

    fn submit(&mut self, kind: InputKind, text: String) {
        match kind {
            InputKind::AddSite => {
                if text.is_empty() {
                    return;
                }
                self.probing = true;
                self.toast(format!("Looking for a CKAN portal at {text}…"), ToastKind::Info);
                let tx = self.tx.clone();
                tokio::spawn(async move {
                    let r = probe::resolve(&text)
                        .await
                        .map(|(t, _)| Box::new(t))
                        .map_err(|e| e.to_string());
                    let _ = tx.send(Msg::Probed(r));
                });
            }
            InputKind::PlanNames | InputKind::PlanExclude | InputKind::PlanExts | InputKind::PlanDest => {
                let Some(Overlay::ConfirmBulk(p)) = &mut self.overlay else {
                    return;
                };
                match kind {
                    InputKind::PlanNames => p.opts.names = text,
                    InputKind::PlanExclude => p.opts.exclude = text,
                    InputKind::PlanExts => p.opts.exts = text,
                    _ => {
                        if p.opts.to.trim() == text.trim() {
                            return;
                        }
                        p.opts.to = text;
                        self.plan_opts = p.opts.clone();
                        // The pattern changes every path: walk the pages again.
                        return self.plan_all();
                    }
                }
                p.apply();
                self.plan_opts = p.opts.clone();
            }
            InputKind::Search => {
                if self.site.is_none() {
                    return;
                }
                self.query = text;
                self.page = 0;
                self.filters.clear();
                match self.screen() {
                    // From the site home: search the whole site.
                    Screen::Sites | Screen::Collections => {
                        self.collection = None;
                        self.stack.truncate(2);
                        self.push(Screen::Datasets);
                    }
                    // From a dataset: search within its list.
                    Screen::Dataset => self.back(),
                    Screen::Datasets => {}
                }
                self.focus = Focus::List;
                self.load_datasets();
            }
        }
    }

    fn keys_sites(&mut self, k: KeyEvent) {
        let n = self.store.sites().len();
        match k.code {
            KeyCode::Up | KeyCode::Char('k') => self.sites_sel = self.sites_sel.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => {
                self.sites_sel = (self.sites_sel + 1).min(n.saturating_sub(1))
            }
            KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => self.open_site(self.sites_sel),
            KeyCode::Char('a') | KeyCode::Char('/') => self.input = Some((InputKind::AddSite, String::new())),
            KeyCode::Char('d') => {
                if let Some(id) = self.store.sites().get(self.sites_sel).map(|s| s.id().to_string()) {
                    let _ = self.store.set_default(&id);
                    let _ = self.store.save();
                    self.toast(format!("{id} is now the default"), ToastKind::Good);
                }
            }
            _ => {}
        }
    }

    fn keys_collections(&mut self, k: KeyEvent) {
        let n = self.collections.ready().map(|c| c.len()).unwrap_or(0);
        match k.code {
            KeyCode::Up | KeyCode::Char('k') => self.col_sel = self.col_sel.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => self.col_sel = (self.col_sel + 1).min(n.saturating_sub(1)),
            KeyCode::PageUp => self.col_sel = self.col_sel.saturating_sub(10),
            KeyCode::PageDown => self.col_sel = (self.col_sel + 10).min(n.saturating_sub(1)),
            KeyCode::Home => self.col_sel = 0,
            KeyCode::End => self.col_sel = n.saturating_sub(1),
            KeyCode::Char('r') => self.load_collections(),
            KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => {
                if let Some(c) = self
                    .collections
                    .ready()
                    .and_then(|c| c.get(self.col_sel))
                    .cloned()
                {
                    self.collection = Some(c);
                    self.query.clear();
                    self.filters.clear();
                    self.page = 0;
                    self.focus = Focus::List;
                    self.push(Screen::Datasets);
                    self.load_datasets();
                }
            }
            _ => {}
        }
    }

    fn keys_datasets(&mut self, k: KeyEvent) {
        let n = self.datasets.ready().map(|r| r.results.len()).unwrap_or(0);
        match k.code {
            KeyCode::Tab | KeyCode::BackTab => {
                self.focus = if self.focus == Focus::List {
                    Focus::Filters
                } else {
                    Focus::List
                };
                return;
            }
            KeyCode::Char(']') | KeyCode::Char('n') => {
                self.page_by(true);
                return;
            }
            KeyCode::Char('[') | KeyCode::Char('p') => {
                self.page_by(false);
                return;
            }
            KeyCode::Char('r') => {
                self.load_datasets();
                return;
            }
            _ => {}
        }
        if self.focus == Focus::Filters {
            let rows = self.facet_rows();
            match k.code {
                KeyCode::Up | KeyCode::Char('k') => self.filter_sel = self.filter_sel.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('j') => {
                    self.filter_sel = (self.filter_sel + 1).min(rows.len().saturating_sub(1))
                }
                KeyCode::Char(' ') | KeyCode::Enter => {
                    if let Some((f, v, _, active)) = rows.get(self.filter_sel).cloned() {
                        if active {
                            self.filters.remove(&(f, v));
                        } else {
                            self.filters.insert((f, v));
                        }
                        self.page = 0;
                        self.load_datasets();
                    }
                }
                KeyCode::Char('c') => {
                    self.filters.clear();
                    self.load_datasets();
                }
                _ => {}
            }
            return;
        }
        match k.code {
            KeyCode::Up | KeyCode::Char('k') => self.ds_sel = self.ds_sel.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => self.ds_sel = (self.ds_sel + 1).min(n.saturating_sub(1)),
            KeyCode::PageUp => self.ds_sel = self.ds_sel.saturating_sub(8),
            KeyCode::PageDown => self.ds_sel = (self.ds_sel + 8).min(n.saturating_sub(1)),
            KeyCode::Home => self.ds_sel = 0,
            KeyCode::End => self.ds_sel = n.saturating_sub(1),
            KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => {
                if let Some(d) = self.datasets.ready().and_then(|r| r.results.get(self.ds_sel)) {
                    let name = d.name().to_string();
                    // Show what we have at once; package_show fills in the rest.
                    self.push(Screen::Dataset);
                    self.load_dataset(name);
                }
            }
            _ => {}
        }
    }

    fn keys_dataset(&mut self, k: KeyEvent) {
        let n = self.dataset.ready().map(|d| d.resources().len()).unwrap_or(0);
        match k.code {
            KeyCode::Up | KeyCode::Char('k') => self.file_sel = self.file_sel.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => {
                self.file_sel = (self.file_sel + 1).min(n.saturating_sub(1))
            }
            KeyCode::Char(' ') => {
                if !self.ticked.remove(&self.file_sel) {
                    self.ticked.insert(self.file_sel);
                }
                self.file_sel = (self.file_sel + 1).min(n.saturating_sub(1));
            }
            KeyCode::Char('a') => {
                if self.ticked.len() == n {
                    self.ticked.clear();
                } else {
                    self.ticked = (0..n).collect();
                }
            }
            KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => self.get_here(false),
            KeyCode::Char('v') => self.preview_selected(),
            KeyCode::Char('o') => {
                if let (Some(site), Some(d)) = (self.site.clone(), self.dataset.ready()) {
                    let url = site.dataset_page(d);
                    self.toast(format!("On the portal: {url}"), ToastKind::Info);
                }
            }
            _ => {}
        }
    }
}

static ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Puts the terminal back if the TUI is running. Called from the panic hook.
/// The one line for a drive that is nearly full.
pub fn space_text(s: &Short) -> String {
    format!(
        "Paused: the drive is nearly full ({} free, Pelickan keeps {} spare). Free up space or move the library (pelickan library move), then press r in activity.",
        crate::fmt::bytes(s.free),
        crate::fmt::bytes(s.reserve)
    )
}

pub fn restore_terminal() {
    if ACTIVE.swap(false, std::sync::atomic::Ordering::SeqCst) {
        ratatui::restore();
    }
}

/// Restores the terminal however the TUI ends.
struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        restore_terminal();
    }
}

pub async fn run(mut g: Global) -> Result<u8> {
    let data = Dirs::resolve(g.data_dir.clone(), None).data;
    // Two crashes in a row: start safe, and say why. Decided before the offer
    // below, which answers (and so hides) the reports.
    let auto_safe = !g.safe && crash::should_start_safe(&data, "tui");
    crate::crash_ui::offer(&data, false);
    if auto_safe {
        g.safe = true;
        eprintln!(
            "Pelickan crashed on the last {} starts, so it is starting in safe mode.",
            crash::SAFE_AFTER
        );
    }
    let (tx, mut rx) = mpsc::unbounded_channel::<Msg>();
    let mut app = App::new(&g, tx.clone())?;
    if g.safe {
        app.toast(
            "Safe mode: the stored queue was not resumed and no site was opened. Quit and start again to leave it.",
            ToastKind::Warn,
        );
    }
    let mut terminal = ratatui::try_init()?;
    ACTIVE.store(true, std::sync::atomic::Ordering::SeqCst);
    let _restore = Restore;

    // Keyboard and resize events on their own thread.
    let ktx = tx.clone();
    std::thread::spawn(move || loop {
        match event::read() {
            Ok(Event::Key(k)) => {
                if ktx.send(Msg::Key(k)).is_err() {
                    break;
                }
            }
            Ok(Event::Resize(..)) => {
                let _ = ktx.send(Msg::Resize);
            }
            Ok(_) => {}
            Err(_) => break,
        }
    });

    loop {
        terminal.draw(|f| ui::draw(f, &mut app))?;
        match tokio::time::timeout(Duration::from_millis(90), rx.recv()).await {
            Ok(Some(m)) => {
                app.on_msg(m);
                // Drain whatever else is waiting before redrawing.
                while let Ok(m) = rx.try_recv() {
                    app.on_msg(m);
                }
            }
            Ok(None) => break,
            Err(_) => {}
        }
        app.tick = app.tick.wrapping_add(1);
        app.sample_speed();
        if app
            .toast
            .as_ref()
            .is_some_and(|(_, _, at)| at.elapsed() > Duration::from_secs(6))
        {
            app.toast = None;
        }
        if app.quit {
            break;
        }
    }
    crash::clean_exit(&data, "tui");
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pelickan_core::ckan::parse_search;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    fn fixture(p: &str) -> serde_json::Value {
        let s =
            std::fs::read_to_string(format!("{}/../../fixtures/{p}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        serde_json::from_str::<serde_json::Value>(&s).unwrap()["result"].clone()
    }

    fn render(app: &mut App, w: u16, h: u16) -> String {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| ui::draw(f, app)).unwrap();
        let buf = term.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..h {
            for x in 0..w {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    /// Every screen and overlay draws at the smallest supported size and a
    /// large one, with GSQ data from the fixtures, without panicking.
    #[test]
    fn every_screen_renders() {
        let dir = tempfile::tempdir().unwrap();
        let g = Global {
            site: None,
            json: false,
            quiet: false,
            verbose: 0,
            data_dir: Some(dir.path().join("data")),
            download_dir: Some(dir.path().join("dl")),
            no_color: true,
            safe: false,
            allow_private_network: false,
            yes: false,
        };
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::blank(&g, tx).unwrap();
        for (w, h) in [(80, 24), (140, 40)] {
            app.stack = vec![Screen::Sites];
            let s = render(&mut app, w, h);
            assert!(s.contains("Geological Survey of Queensland"), "{s}");

            let t = pelickan_core::registry::bundled("au.qld.gsq-reports").unwrap();
            app.site = Some(Arc::new(Site::new(t)));
            let search =
                parse_search(&fixture("gsq/package_search_page.json"), &["res_format".into()]).unwrap();
            app.collections = Load::Ready(vec![Collection {
                label: "Well or Bore Completion Report".into(),
                slug: "well-completion-report".into(),
                value: "x".into(),
                count: Some(16_770),
                filter: None,
            }]);
            app.stack = vec![Screen::Sites, Screen::Collections];
            assert!(render(&mut app, w, h).contains("Well or Bore Completion Report"));

            app.datasets = Load::Ready(search.clone());
            app.stack.push(Screen::Datasets);
            assert!(render(&mut app, w, h).contains("cr169600"));

            app.dataset = Load::Ready(search.results[0].clone());
            app.stack.push(Screen::Dataset);
            let s = render(&mut app, w, h);
            assert!(s.contains("Report ID"), "{s}");

            app.downloads.push(Download {
                job: FileJob {
                    dataset_name: "cr169600".into(),
                    label: "report.pdf".into(),
                    link: None,
                    dest: dir.path().join("x"),
                    size: None,
                },
                site_id: "au.qld.gsq-reports".into(),
                status: DlStatus::Running,
                written: 10,
                total: Some(100),
                started: Some(Instant::now()),
                qid: None,
                resumed: false,
                abort: None,
            });
            for o in [
                Overlay::Help,
                Overlay::Downloads,
                Overlay::AllowHost {
                    host: "files.example.org".into(),
                    jobs: vec![0],
                },
                Overlay::Planning { page: 3, pages: 17 },
                Overlay::Preview {
                    name: "report.zip".into(),
                    peek: Load::Loading,
                    scroll: 0,
                    local: None,
                },
                Overlay::Preview {
                    name: "report.zip".into(),
                    peek: Load::Failed("the site took too long to answer".into()),
                    scroll: 0,
                    local: None,
                },
                Overlay::Preview {
                    name: "bores.csv".into(),
                    peek: Load::Ready(Peek::Table {
                        header: vec!["bore".into(), "depth".into()],
                        rows: (0..40).map(|i| vec![format!("RN{i}"), "12.5".into()]).collect(),
                        more: true,
                    }),
                    scroll: 30,
                    local: Some(dir.path().join("bores.csv")),
                },
                Overlay::ConfirmBulk(Box::new(BulkPlan {
                    what: "“annual report”".into(),
                    jobs: vec![],
                    all: vec![],
                    opts: PlanOpts::default(),
                    datasets: 864,
                    bytes: 3 << 30,
                    unknown: 2,
                    new_hosts: vec!["files.example.org".into()],
                    policy: None,
                })),
            ] {
                app.overlay = Some(o);
                render(&mut app, w, h);
            }
            app.overlay = None;
            app.input = Some((InputKind::Search, "cameron".into()));
            app.toast("hello", ToastKind::Good);
            assert!(render(&mut app, w, h).contains("cameron"));
            app.input = None;
        }
    }

    fn globals(dir: &std::path::Path) -> Global {
        Global {
            site: None,
            json: false,
            quiet: false,
            verbose: 0,
            data_dir: Some(dir.join("data")),
            download_dir: Some(dir.join("dl")),
            no_color: true,
            safe: false,
            allow_private_network: false,
            yes: false,
        }
    }

    fn job(dir: &std::path::Path, name: &str) -> FileJob {
        FileJob {
            dataset_name: "cr1".into(),
            label: name.into(),
            link: None,
            dest: dir.join(name),
            size: None,
        }
    }

    /// A stored queued file comes back after a restart, marked resumed, and
    /// failed ones come back for `r`. Finished ones do not.
    #[tokio::test]
    async fn stored_queue_resumes_in_the_downloads_panel() {
        let dir = tempfile::tempdir().unwrap();
        let g = globals(dir.path());
        let (tx, _rx) = mpsc::unbounded_channel();
        let app = App::blank(&g, tx.clone()).unwrap();
        let q = app.queue.as_ref().unwrap();
        let site = "au.qld.gsq-reports";
        q.enqueue(&job(dir.path(), "a.pdf").to_queue(site)).unwrap();
        let b = q.enqueue(&job(dir.path(), "b.pdf").to_queue(site)).unwrap();
        let c = q.enqueue(&job(dir.path(), "c.pdf").to_queue(site)).unwrap();
        q.set_state(b, JobState::Failed, Some("HTTP 503")).unwrap();
        q.set_state(c, JobState::Done, None).unwrap();
        drop(app);

        let mut app = App::blank(&g, tx).unwrap();
        app.resume_stored();
        assert_eq!(app.downloads.len(), 2, "done files are not listed");
        assert!(app.downloads.iter().all(|d| d.resumed && d.qid.is_some()));
        assert_eq!(app.downloads[0].job.label, "a.pdf");
        assert_eq!(app.downloads[1].status, DlStatus::Failed("HTTP 503".into()));
        render(&mut app, 100, 30);
        app.overlay = Some(Overlay::Downloads);
        let s = render(&mut app, 100, 30);
        assert!(s.contains("a.pdf") && s.contains("b.pdf"), "{s}");
    }

    /// Safe mode starts on the site picker and leaves the stored queue alone.
    #[tokio::test]
    async fn safe_mode_skips_the_site_and_the_stored_queue() {
        let dir = tempfile::tempdir().unwrap();
        let mut g = globals(dir.path());
        let (tx, _rx) = mpsc::unbounded_channel();
        let app = App::blank(&g, tx.clone()).unwrap();
        let site = "au.qld.gsq-reports";
        app.queue
            .as_ref()
            .unwrap()
            .enqueue(&job(dir.path(), "a.pdf").to_queue(site))
            .unwrap();
        drop(app);

        g.safe = true;
        let mut app = App::new(&g, tx).unwrap();
        assert!(app.safe && app.site.is_none() && app.downloads.is_empty());
        assert_eq!(app.screen(), Screen::Sites);
        assert!(render(&mut app, 100, 30).contains("safe mode"));
        let waiting = app
            .queue
            .as_ref()
            .unwrap()
            .list(None, &[JobState::Queued])
            .map(|l| l.len())
            .unwrap_or(0);
        assert_eq!(waiting, 1, "the stored queue is untouched");
    }

    /// New gets are written to the queue before they run, and a repeat get
    /// of the same file reuses its row.
    #[tokio::test]
    async fn new_gets_are_stored_first() {
        let dir = tempfile::tempdir().unwrap();
        let g = globals(dir.path());
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::blank(&g, tx).unwrap();
        let t = pelickan_core::registry::bundled("au.qld.gsq-reports").unwrap();
        app.site = Some(Arc::new(Site::new(t)));
        app.queue(vec![job(dir.path(), "a.pdf"), job(dir.path(), "b.pdf")]);
        let stored = app.queue.as_ref().unwrap().list(None, &[]).unwrap();
        assert_eq!(stored.len(), 2);
        assert_eq!(app.downloads.len(), 2);
        // Still queued or running: asking again adds nothing.
        app.queue(vec![job(dir.path(), "a.pdf")]);
        assert_eq!(app.downloads.len(), 2);
    }

    #[tokio::test]
    async fn bulk_confirm_queues_only_on_yes() {
        let dir = tempfile::tempdir().unwrap();
        let g = globals(dir.path());
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::blank(&g, tx).unwrap();
        let t = pelickan_core::registry::bundled("au.qld.gsq-reports").unwrap();
        app.site = Some(Arc::new(Site::new(t)));
        let jobs = vec![job(dir.path(), "a.pdf"), job(dir.path(), "b.pdf")];
        let plan = BulkPlan::new(
            "“report”".into(),
            jobs,
            2,
            PlanOpts::default(),
            SitePolicy::from_template(
                &pelickan_core::registry::bundled("au.qld.gsq-reports").unwrap(),
                &[],
            ),
        );
        let key = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        app.overlay = Some(Overlay::ConfirmBulk(Box::new(plan.clone())));
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(app.overlay.is_none() && app.downloads.is_empty());
        assert!(app.queue.as_ref().unwrap().list(None, &[]).unwrap().is_empty());
        app.overlay = Some(Overlay::ConfirmBulk(Box::new(plan)));
        app.on_key(key('y'));
        assert_eq!(app.downloads.len(), 2);
        assert_eq!(app.queue.as_ref().unwrap().list(None, &[]).unwrap().len(), 2);
    }

    #[tokio::test]
    async fn plan_sheet_filters_live_and_queues_the_kept_files() {
        let dir = tempfile::tempdir().unwrap();
        let g = globals(dir.path());
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::blank(&g, tx).unwrap();
        let t = pelickan_core::registry::bundled("au.qld.gsq-reports").unwrap();
        app.site = Some(Arc::new(Site::new(t.clone())));
        let plan = BulkPlan::new(
            "“report”".into(),
            vec![
                job(dir.path(), "a.pdf"),
                job(dir.path(), "b.csv"),
                job(dir.path(), "c.pdf"),
            ],
            3,
            PlanOpts::default(),
            SitePolicy::from_template(&t, &[]),
        );
        app.overlay = Some(Overlay::ConfirmBulk(Box::new(plan)));
        let key = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        app.on_key(key('t'));
        for c in "pdf".chars() {
            app.on_key(key(c));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        let Some(Overlay::ConfirmBulk(p)) = &app.overlay else {
            panic!("sheet closed")
        };
        assert_eq!((p.jobs.len(), p.all.len()), (2, 3));
        assert!(render(&mut app, 100, 30).contains("2 files of 3"));
        // Filters that leave nothing do not queue.
        app.on_key(key('e'));
        for c in "*".chars() {
            app.on_key(key(c));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(key('y'));
        assert!(app.downloads.is_empty() && app.overlay.is_some());
        // Clearing the exclusion queues the two PDFs.
        app.on_key(key('e'));
        app.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(key('y'));
        assert_eq!(app.downloads.len(), 2);
    }

    #[tokio::test]
    async fn activity_groups_pauses_cancels_and_retries() {
        let dir = tempfile::tempdir().unwrap();
        let g = globals(dir.path());
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::blank(&g, tx).unwrap();
        let add = |app: &mut App, name: &str, status: DlStatus| {
            let j = job(dir.path(), name);
            let qid = app.queue.as_ref().unwrap().enqueue(&j.to_queue("s")).ok();
            app.downloads.push(Download {
                job: j,
                site_id: "s".into(),
                status,
                written: 0,
                total: None,
                started: None,
                qid,
                resumed: false,
                abort: None,
            });
        };
        add(&mut app, "done.pdf", DlStatus::Done { bytes: 5 });
        add(&mut app, "queued.pdf", DlStatus::Queued);
        add(&mut app, "bad.pdf", DlStatus::Failed("boom".into()));
        add(&mut app, "run.pdf", DlStatus::Running);
        // Running, needs attention, queued, then finished.
        let names = |app: &App| -> Vec<String> {
            app.activity_order()
                .iter()
                .map(|i| app.downloads[*i].job.label.clone())
                .collect()
        };
        assert_eq!(names(&app), ["run.pdf", "bad.pdf", "queued.pdf", "done.pdf"]);
        app.overlay = Some(Overlay::Downloads);
        let shot = render(&mut app, 100, 30);
        for h in ["RUNNING", "NEEDS ATTENTION", "QUEUED", "DONE", "Activity"] {
            assert!(shot.contains(h), "{h}");
        }
        let key = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        // Pause the queued file (third row), then carry on.
        app.dl_sel = 2;
        app.on_key(key('p'));
        assert_eq!(app.downloads[1].status, DlStatus::Paused);
        assert!(render(&mut app, 100, 30).contains("paused"));
        app.on_key(key('p'));
        assert_ne!(app.downloads[1].status, DlStatus::Paused);
        // Cancel the failed one: gone from the stored queue too.
        app.dl_sel = app.activity_order().iter().position(|i| *i == 2).unwrap();
        app.on_key(key('c'));
        assert_eq!(app.downloads[2].status, DlStatus::Cancelled);
        assert_eq!(app.queue.as_ref().unwrap().list(None, &[]).unwrap().len(), 3);
    }

    #[tokio::test]
    async fn a_full_drive_pauses_the_rest_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let g = globals(dir.path());
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::blank(&g, tx).unwrap();
        for (name, status) in [("first.pdf", DlStatus::Running), ("next.pdf", DlStatus::Queued)] {
            app.downloads.push(Download {
                job: job(dir.path(), name),
                site_id: "s".into(),
                status,
                written: 0,
                total: None,
                started: None,
                qid: None,
                resumed: false,
                abort: None,
            });
        }
        let short = Short {
            need: 5 << 30,
            free: 1 << 30,
            reserve: 2 << 30,
            at: dir.path().to_path_buf(),
        };
        app.on_msg(Msg::Finished(0, Outcome::NoSpace(short)));
        assert_eq!(app.downloads[0].status, DlStatus::NoSpace);
        // Not tried: it waits with the first.
        assert_eq!(app.downloads[1].status, DlStatus::NoSpace);
        let shot = render(&mut app, 120, 30);
        assert!(shot.contains("drive nearly full"), "{shot}");
        app.overlay = Some(Overlay::Downloads);
        let shot = render(&mut app, 120, 30);
        assert!(
            shot.contains("Paused: the drive is nearly full (1.0 GiB free"),
            "{shot}"
        );
        assert!(shot.contains("paused · drive nearly full"), "{shot}");
        app.on_msg(Msg::Finished(1, Outcome::Held("its library is moving".into())));
        assert_eq!(
            app.downloads[1].status,
            DlStatus::Held("its library is moving".into())
        );
        // The libraries list opens with L.
        app.overlay = None;
        app.on_key(KeyEvent::new(KeyCode::Char('L'), KeyModifiers::NONE));
        assert!(matches!(app.overlay, Some(Overlay::Libraries(_))));
        assert!(render(&mut app, 120, 30).contains("Libraries"));
    }

    #[tokio::test]
    async fn palette_opens_filters_and_runs() {
        let dir = tempfile::tempdir().unwrap();
        let g = globals(dir.path());
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::blank(&g, tx).unwrap();
        let key = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        app.on_key(key(':'));
        assert!(matches!(app.overlay, Some(Overlay::Palette { .. })));
        for c in "dow".chars() {
            app.on_key(key(c));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(matches!(app.overlay, Some(Overlay::Downloads)));
        app.overlay = None;
        app.on_key(KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL));
        assert!(matches!(app.overlay, Some(Overlay::Palette { .. })));
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(app.overlay.is_none());
    }

    /// `v` on a dataset's file opens the preview panel, its answer fills it,
    /// and Esc closes it. The file is on a host the portal doesn't list, so
    /// nothing is fetched: the answer is fed in as the background task would.
    #[tokio::test]
    async fn v_previews_the_selected_file() {
        let dir = tempfile::tempdir().unwrap();
        let g = Global {
            site: None,
            json: false,
            quiet: false,
            verbose: 0,
            data_dir: Some(dir.path().join("data")),
            download_dir: Some(dir.path().join("dl")),
            no_color: true,
            safe: false,
            allow_private_network: false,
            yes: false,
        };
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut app = App::blank(&g, tx).unwrap();
        let t = pelickan_core::registry::bundled("au.qld.gsq-reports").unwrap();
        app.site = Some(Arc::new(Site::new(t)));
        app.dataset = Load::Ready(Dataset(serde_json::json!({
            "id": "x", "name": "bores", "title": "Bores",
            "resources": [
                {"id": "r1", "name": "readme.txt", "url": "https://files.example.org/readme.txt", "format": "TXT"},
                {"id": "r2", "name": "bores.csv", "url": "https://files.example.org/bores.csv", "format": "CSV"}
            ]
        })));
        app.stack = vec![Screen::Sites, Screen::Dataset];
        let key = |c| Msg::Key(KeyEvent::new(c, KeyModifiers::NONE));
        app.on_msg(key(KeyCode::Down));
        app.on_msg(key(KeyCode::Char('v')));
        assert!(
            matches!(&app.overlay, Some(Overlay::Preview { name, peek: Load::Loading, .. }) if name == "bores.csv")
        );
        assert!(render(&mut app, 80, 24).contains("Looking inside"));

        // The background task answers: a host the portal doesn't list.
        let Some(Msg::Peeked(id, r)) = rx.recv().await else {
            panic!("no answer")
        };
        assert!(r.as_ref().unwrap_err().contains("files.example.org"), "{r:?}");
        app.on_msg(Msg::Peeked(id, r));
        assert!(render(&mut app, 80, 24).contains("Couldn't look inside"));

        app.on_msg(Msg::Peeked(
            id,
            Ok(Peek::Table {
                header: vec!["bore".into(), "depth".into()],
                rows: vec![vec!["RN1".into(), "12.5".into()]],
                more: false,
            }),
        ));
        let s = render(&mut app, 80, 24);
        assert!(s.contains("RN1") && s.contains("All 1 row."), "{s}");

        app.on_msg(key(KeyCode::Esc));
        assert!(app.overlay.is_none());
        // A late answer for a closed panel is dropped.
        app.on_msg(Msg::Peeked(id, Ok(Peek::Other { what: "x".into() })));
        assert!(app.overlay.is_none());
    }

    /// `v` on a finished download looks inside the file on disk, and closing
    /// the preview goes back to the downloads panel.
    #[tokio::test]
    async fn v_previews_a_finished_download() {
        let dir = tempfile::tempdir().unwrap();
        let g = Global {
            site: None,
            json: false,
            quiet: false,
            verbose: 0,
            data_dir: Some(dir.path().join("data")),
            download_dir: Some(dir.path().join("dl")),
            no_color: true,
            safe: false,
            allow_private_network: false,
            yes: false,
        };
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut app = App::blank(&g, tx).unwrap();
        let file = dir.path().join("bores.csv");
        std::fs::write(&file, "bore,depth\nRN1,12.5\nRN2,30\n").unwrap();
        app.downloads.push(Download {
            job: FileJob {
                dataset_name: "bores".into(),
                label: "bores.csv".into(),
                link: None,
                dest: file,
                size: None,
            },
            site_id: "au.qld.gsq-reports".into(),
            status: DlStatus::Done { bytes: 26 },
            written: 26,
            total: Some(26),
            started: None,
            qid: None,
            resumed: false,
            abort: None,
        });
        app.overlay = Some(Overlay::Downloads);
        let key = |c| Msg::Key(KeyEvent::new(c, KeyModifiers::NONE));
        app.on_msg(key(KeyCode::Char('v')));
        assert!(
            matches!(&app.overlay, Some(Overlay::Preview { name, local: Some(_), .. }) if name == "bores.csv")
        );
        let Some(Msg::Peeked(id, r)) = rx.recv().await else {
            panic!("no answer")
        };
        assert!(matches!(r, Ok(Peek::Table { .. })), "{r:?}");
        app.on_msg(Msg::Peeked(id, r));
        let s = render(&mut app, 80, 24);
        assert!(s.contains("RN2"), "{s}");

        app.on_msg(key(KeyCode::Esc));
        assert!(matches!(app.overlay, Some(Overlay::Downloads)));
    }
}
