//! The terminal app: the desktop app's screens drawn in text with Ratatui.
//! Sites → collections → datasets (with filters) → dataset page, plus
//! downloads, search and help over any screen. `↵` opens and `g` gets on
//! every screen. Look: rounded borders, a soft palette led by the site's
//! accent colour, spinners and progress bars, in the spirit of Charm's
//! Bubble Tea and Lip Gloss.

mod ui;

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use pelickan_core::ckan::SearchResult;
use pelickan_core::fetch::{self, FetchClient, Progress, SitePolicy};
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
}

#[derive(Debug, Clone)]
pub enum Overlay {
    Help,
    Downloads,
    /// Ask before downloading from a host the site does not list.
    AllowHost {
        host: String,
        jobs: Vec<usize>,
    },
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
    Done { bytes: u64 },
    Exists,
    NeedsPerson,
    NewHost(String),
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct Download {
    pub job: FileJob,
    pub site_id: String,
    pub status: DlStatus,
    pub written: u64,
    pub total: Option<u64>,
    pub started: Option<Instant>,
}

pub enum Msg {
    Key(KeyEvent),
    Resize,
    Collections(u64, Result<Vec<Collection>, String>),
    Datasets(u64, Result<SearchResult, String>),
    Dataset(u64, Result<Dataset, String>),
    Probed(Result<Box<Template>, String>),
    Progress(usize, Progress),
    Finished(usize, Outcome),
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
    pub dl_sel: usize,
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
    tx: mpsc::UnboundedSender<Msg>,
    client: FetchClient,
    sems: HashMap<String, Arc<Semaphore>>,
    pub quit: bool,
}

impl App {
    fn new(g: &Global, tx: mpsc::UnboundedSender<Msg>) -> Result<App> {
        let mut app = Self::blank(g, tx)?;
        // Open the chosen or default site straight away; Esc goes to the picker.
        let start = app.store.pick(g.site.as_deref()).ok().map(|s| s.id().to_string());
        if let Some(id) = start {
            if let Some(i) = app.store.sites().iter().position(|s| s.id() == id) {
                app.sites_sel = i;
                app.open_site(i);
            }
        }
        Ok(app)
    }

    /// An app on the site picker with nothing loading.
    fn blank(g: &Global, tx: mpsc::UnboundedSender<Msg>) -> Result<App> {
        let dirs = Dirs::resolve(g.data_dir.clone(), g.download_dir.clone());
        let store = Store::open(&dirs.data)?;
        let sessions = Sessions::new(&dirs.data);
        let app = App {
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
            dl_sel: 0,
            toast: None,
            tick: 0,
            speed_hist: VecDeque::new(),
            peak_speed: 0.0,
            probing: false,
            motd: 0,
            req_cols: 0,
            req_ds: 0,
            req_d: 0,
            tx,
            client: fetch::client(),
            sems: HashMap::new(),
            quit: false,
        };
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
        let Some(site) = self.site.clone() else { return };
        if jobs.is_empty() {
            self.toast("Nothing to get here", ToastKind::Info);
            return;
        }
        let n = jobs.len();
        let start = self.downloads.len();
        for job in jobs {
            self.downloads.push(Download {
                job,
                site_id: site.template.id.clone(),
                status: DlStatus::Queued,
                written: 0,
                total: None,
                started: None,
            });
        }
        let idx: Vec<usize> = (start..self.downloads.len()).collect();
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

    fn start(&mut self, idx: Vec<usize>) {
        let Some(site) = self.site.clone() else { return };
        let policy = Arc::new(SitePolicy::from_template(&site.template, &self.approved_hosts()));
        let session = ops::session_for(&site, &self.sessions);
        let sem = self
            .sems
            .entry(site.template.id.clone())
            .or_insert_with(|| Arc::new(Semaphore::new(site.template.max_concurrent().min(3) as usize)))
            .clone();
        for i in idx {
            let job = self.downloads[i].job.clone();
            self.downloads[i].status = DlStatus::Queued;
            let (tx, client, policy, session, sem) = (
                self.tx.clone(),
                self.client.clone(),
                policy.clone(),
                session.clone(),
                sem.clone(),
            );
            tokio::spawn(async move {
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
        }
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
            Msg::Collections(..) | Msg::Datasets(..) | Msg::Dataset(..) => {}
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
            Msg::Finished(i, o) => {
                let Some(d) = self.downloads.get_mut(i) else {
                    return;
                };
                d.status = match o {
                    Outcome::Done { bytes, .. } => {
                        d.written = bytes;
                        DlStatus::Done { bytes }
                    }
                    Outcome::AlreadyThere => DlStatus::Exists,
                    Outcome::NeedsPerson { .. } => DlStatus::NeedsPerson,
                    Outcome::NewHost { rule } => DlStatus::NewHost(rule),
                    Outcome::Unavailable { status } => {
                        DlStatus::Failed(format!("not available through the API (HTTP {status})"))
                    }
                    Outcome::NoLink => DlStatus::Failed("no link".into()),
                    Outcome::Failed(e) => DlStatus::Failed(e),
                };
                let (label, status, site_id) = (d.job.label.clone(), d.status.clone(), d.site_id.clone());
                match status {
                    DlStatus::Done { .. } => self.toast(format!("✓ {}", crate::fmt::truncate(&label, 40)), ToastKind::Good),
                    DlStatus::NeedsPerson => self.toast(
                        format!("The portal wants a person to confirm. Clear it in your browser, then: pelickan session set {site_id}"),
                        ToastKind::Warn,
                    ),
                    DlStatus::Failed(e) => self.toast(format!("✗ {}: {e}", crate::fmt::truncate(&label, 30)), ToastKind::Bad),
                    _ => {}
                }
            }
        }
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
                Overlay::Help => {
                    if matches!(k.code, KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q')) {
                        self.overlay = None;
                    }
                }
                Overlay::Downloads => match k.code {
                    KeyCode::Esc | KeyCode::Char('t') | KeyCode::Char('q') => self.overlay = None,
                    KeyCode::Up | KeyCode::Char('k') => self.dl_sel = self.dl_sel.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => {
                        self.dl_sel = (self.dl_sel + 1).min(self.downloads.len().saturating_sub(1))
                    }
                    KeyCode::Char('r') => {
                        let retry: Vec<usize> = self
                            .downloads
                            .iter()
                            .enumerate()
                            .filter(|(_, d)| matches!(d.status, DlStatus::Failed(_) | DlStatus::NeedsPerson))
                            .filter(|(_, d)| Some(&d.site_id) == self.current_site_id().as_ref())
                            .map(|(i, _)| i)
                            .collect();
                        let n = retry.len();
                        self.start(retry);
                        self.toast(format!("Retrying {n}"), ToastKind::Info);
                    }
                    KeyCode::Char('x') => {
                        let before = self.downloads.len();
                        // Clear finished entries (indices of running jobs stay valid
                        // because only trailing finished entries are dropped).
                        while self
                            .downloads
                            .last()
                            .is_some_and(|d| matches!(d.status, DlStatus::Done { .. } | DlStatus::Exists))
                        {
                            self.downloads.pop();
                        }
                        let n = before - self.downloads.len();
                        self.dl_sel = self.dl_sel.min(self.downloads.len().saturating_sub(1));
                        self.toast(format!("Cleared {n}"), ToastKind::Info);
                    }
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
            KeyCode::Char('f') => {
                let u = pelickan_core::feedback::url(
                    pelickan_core::feedback::Kind::Feedback,
                    "tui",
                    self.current_site_id().as_deref(),
                );
                match pelickan_core::feedback::open_in_browser(&u) {
                    Ok(()) => self.toast("Opened a feedback issue in your browser", ToastKind::Info),
                    Err(_) => self.toast(format!("Feedback: {u}"), ToastKind::Info),
                }
                return;
            }
            KeyCode::Char('/') if self.screen() != Screen::Sites || self.site.is_some() => {
                let pre = if self.screen() == Screen::Datasets {
                    self.query.clone()
                } else {
                    String::new()
                };
                self.input = Some((InputKind::Search, pre));
                return;
            }
            KeyCode::Char('g') => {
                self.get_here(false);
                return;
            }
            KeyCode::Char('G') => {
                self.get_here(true);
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
                if let Some(t) = pelickan_core::registry::bundled(&text) {
                    let tx = self.tx.clone();
                    let _ = tx.send(Msg::Probed(Ok(Box::new(t))));
                    return;
                }
                self.probing = true;
                self.toast(format!("Looking for a CKAN portal at {text}…"), ToastKind::Info);
                let tx = self.tx.clone();
                tokio::spawn(async move {
                    let r = probe::probe(&text).await.map(Box::new).map_err(|e| e.to_string());
                    let _ = tx.send(Msg::Probed(r));
                });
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
            KeyCode::Char('s') => self.back(),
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
        let total = self.datasets.ready().map(|r| r.count).unwrap_or(0);
        let rows = self.site.as_ref().map(|s| s.template.page_size()).unwrap_or(50) as u64;
        match k.code {
            KeyCode::Tab | KeyCode::BackTab => {
                self.focus = if self.focus == Focus::List {
                    Focus::Filters
                } else {
                    Focus::List
                };
                return;
            }
            KeyCode::Char('n') if (self.page + 1) * rows < total => {
                self.page += 1;
                self.load_datasets();
                return;
            }
            KeyCode::Char('p') if self.page > 0 => {
                self.page -= 1;
                self.load_datasets();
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

/// Restores the terminal however the TUI ends.
struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        ratatui::restore();
    }
}

pub async fn run(g: Global) -> Result<u8> {
    let (tx, mut rx) = mpsc::unbounded_channel::<Msg>();
    let mut app = App::new(&g, tx.clone())?;
    let mut terminal = ratatui::try_init()?;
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
            });
            for o in [
                Overlay::Help,
                Overlay::Downloads,
                Overlay::AllowHost {
                    host: "files.example.org".into(),
                    jobs: vec![0],
                },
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
}
