//! The CLI commands. Human output by default, `--json` for scripts.

use std::io::{IsTerminal, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anyhow::{bail, Context as _, Result};
use pelickan_core::fetch::{self, Progress, SitePolicy};
use pelickan_core::filter::FileFilter;
use pelickan_core::library::{self, Libraries, MoveStep};
use pelickan_core::queue::{JobState, Queue};
use pelickan_core::space;
use pelickan_core::store::{Dirs, Sessions, Store, StoreError};
use pelickan_core::template::{self, SessionMode};
use pelickan_core::{probe, CkanError, Collection, Dataset, DatasetQuery, Site, Template};
use serde_json::json;
use tokio::sync::Semaphore;
use url::Url;

use crate::ops::{self, FileJob, Outcome};
use crate::style::{self, accent, bad, bold, dim, good, pad, warn};
use crate::{
    fmt, Command, Global, LibraryAction, ListOpts, QueueAction, SessionAction, SitesAction, TemplateAction,
};

/// An error that carries a specific exit code (`docs/cli.md#exit-codes`).
#[derive(Debug)]
pub struct Exit(pub u8, pub String);

impl std::fmt::Display for Exit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}
impl std::error::Error for Exit {}

pub fn exit_code(e: &anyhow::Error) -> u8 {
    if let Some(Exit(code, _)) = e.downcast_ref::<Exit>() {
        return *code;
    }
    if let Some(c) = e.downcast_ref::<CkanError>() {
        return match c {
            CkanError::NotFound(_) => 4,
            CkanError::Challenge { .. } => 7,
            _ => 3,
        };
    }
    if let Some(s) = e.downcast_ref::<StoreError>() {
        return match s {
            StoreError::UnknownSite(_) | StoreError::NoSites => 4,
            _ => 1,
        };
    }
    if e.downcast_ref::<probe::ProbeError>().is_some() {
        return 3;
    }
    1
}

pub struct Ctx {
    pub g: Global,
    pub dirs: Dirs,
    /// The "drive is nearly full" line was printed (once per command).
    space_said: AtomicBool,
}

impl Ctx {
    fn store(&self) -> Result<Store> {
        Ok(Store::open(&self.dirs.data)?)
    }
    fn site(&self, store: &Store) -> Result<(Site, Vec<String>)> {
        let s = store.pick(self.g.site.as_deref())?;
        Ok((Site::new(s.template.clone()), s.approved_file_hosts.clone()))
    }
    fn out_json(&self, v: serde_json::Value) {
        println!("{}", serde_json::to_string_pretty(&v).expect("json"));
    }
    fn say(&self, s: impl AsRef<str>) {
        if !self.g.quiet && !self.g.json {
            println!("{}", s.as_ref());
        }
    }
    fn note(&self, s: impl AsRef<str>) {
        if !self.g.quiet {
            eprintln!("{}", s.as_ref());
        }
    }
}

pub async fn run(g: Global, cmd: Command) -> Result<u8> {
    let dirs = Dirs::resolve(g.data_dir.clone(), g.download_dir.clone());
    let mut g = g;
    // `--site` may be a pasted address: find the portal's API, add it, carry on.
    if !matches!(cmd, Command::Sites { .. } | Command::Template { .. }) {
        if let Some(key) = g.site.clone() {
            let mut store = Store::open(&dirs.data)?;
            if store.find(&key).is_err() && (key.contains("://") || key.contains('.')) {
                eprintln!("{} looking for a CKAN portal at {key}…", dim("·"));
                let (t, bundled) = probe::resolve(&key).await?;
                let id = t.id.clone();
                eprintln!(
                    "{} added {} ({id}){}",
                    good("✓"),
                    t.name,
                    if bundled {
                        " with its template"
                    } else {
                        " with no template"
                    }
                );
                let site = Site::new(t.clone());
                store.install(t, if bundled { "registry" } else { "probe" });
                store.save()?;
                g.site = Some(id);
                // First connect: a few lines on what is here (best effort).
                if !g.quiet && !g.json {
                    if let Ok(st) = pelickan_core::stats::get(&site, &dirs.data).await {
                        for l in st.lines() {
                            eprintln!("  {}", dim(&l));
                        }
                    }
                }
            }
        }
    }
    let ctx = Ctx {
        g,
        dirs,
        space_said: AtomicBool::new(false),
    };
    match cmd {
        Command::Sites { action } => sites(&ctx, action.unwrap_or(SitesAction::List)).await,
        Command::List { sort, limit } => list(&ctx, &sort, limit).await,
        Command::Log { lines, path, clear } => log_cmd(&ctx, lines, path, clear),
        Command::Stats { refresh } => stats(&ctx, refresh).await,
        Command::Search { query, opts } => {
            let q = query.join(" ");
            datasets(&ctx, None, (!q.trim().is_empty()).then_some(q.as_str()), &opts).await
        }
        Command::Packages {
            collection,
            search,
            opts,
        } => datasets(&ctx, Some(&collection), search.as_deref(), &opts).await,
        Command::Show { dataset, fields } => show(&ctx, &dataset, fields.as_deref() == Some("all")).await,
        Command::Preview { dataset, file } => preview(&ctx, &dataset, file.as_deref()).await,
        Command::Get {
            target,
            collection,
            query,
            filters,
            since,
            formats,
            names,
            exclude,
            exts,
            to,
            dry_run,
            parallel,
            limit,
        } => {
            get(
                &ctx,
                target.as_deref(),
                GetScope {
                    collection: collection.as_deref(),
                    query: query.as_deref(),
                    filters: &filters,
                    since: since.as_deref(),
                },
                &formats,
                FileFilter::new(&names, &exclude, &exts),
                to.as_deref(),
                dry_run,
                parallel,
                limit,
            )
            .await
        }
        Command::Queue { action } => {
            queue_cmd(&ctx, action.unwrap_or(QueueAction::List { all: false })).await
        }
        Command::Library { action } => library_cmd(&ctx, action.unwrap_or(LibraryAction::List)).await,
        Command::Session { action } => session(&ctx, action),
        Command::Status => status(&ctx),
        Command::Feedback { kind, print } => feedback(&ctx, &kind, print),
        Command::Crash { print, test_panic } => {
            if test_panic {
                panic!("test panic on purpose, file \"secret.pdf\" at /home/someone/secret.pdf");
            }
            crate::crash_ui::command(&ctx.dirs.data, print)
        }
        Command::Template { action } => template_cmd(&ctx, action).await,
    }
}

// ── sites ────────────────────────────────────────────────────────────────

async fn sites(ctx: &Ctx, action: SitesAction) -> Result<u8> {
    let mut store = ctx.store()?;
    match action {
        SitesAction::List => {
            let default = store.pick(None).ok().map(|s| s.id().to_string());
            if ctx.g.json {
                ctx.out_json(json!(store
                    .sites()
                    .iter()
                    .map(|s| json!({
                        "id": s.id(), "name": s.template.name, "url": s.template.site_url(),
                        "version": s.template.version, "origin": s.origin,
                        "default": Some(s.id()) == default.as_deref(),
                    }))
                    .collect::<Vec<_>>()));
                return Ok(0);
            }
            for s in store.sites() {
                let mark = if Some(s.id()) == default.as_deref() {
                    accent("●")
                } else {
                    dim("○")
                };
                ctx.say(format!(
                    "{mark} {}  {}\n    {}  {}",
                    bold(&s.template.name),
                    dim(&format!("v{} · {}", s.template.version, s.origin)),
                    accent(s.id()),
                    dim(s.template.site_url())
                ));
            }
            Ok(0)
        }
        SitesAction::Add { source, file } => {
            let (t, origin) = if let Some(path) = file {
                let src =
                    std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
                let t = Template::from_json(&src)?;
                consent(ctx, &t)?;
                (t, "file")
            } else {
                let src =
                    source.ok_or_else(|| Exit(2, "give a portal URL, a template id, or --file".into()))?;
                ctx.note(format!("{} looking for a CKAN portal at {src}…", dim("·")));
                let (t, bundled) = probe::resolve(&src).await?;
                (t, if bundled { "registry" } else { "probe" })
            };
            let id = t.id.clone();
            let name = t.name.clone();
            let replaced = store.install(t, origin);
            store.save()?;
            if ctx.g.json {
                ctx.out_json(json!({"added": id, "replaced": replaced}));
            } else {
                ctx.say(format!(
                    "{} {} {}",
                    good("✓"),
                    bold(&name),
                    dim(&format!("({id})"))
                ));
            }
            Ok(0)
        }
        SitesAction::Remove { id } => {
            let id = store.find(&id)?.id().to_string();
            store.remove(&id);
            store.save()?;
            ctx.say(format!("{} removed {id}; downloaded files are kept", good("✓")));
            Ok(0)
        }
        SitesAction::Use { id } => {
            store.set_default(&id)?;
            store.save()?;
            ctx.say(format!(
                "{} default site is now {}",
                good("✓"),
                store.pick(None)?.id()
            ));
            Ok(0)
        }
    }
}

/// The consent screen, in text, for a template from a file.
fn consent(ctx: &Ctx, t: &Template) -> Result<()> {
    eprintln!("{}", bold(&format!("Add \"{}\"?", t.name)));
    eprintln!(
        "{}",
        dim(&format!(
            "Unlisted template · v{} · from a file · not reviewed",
            t.version
        ))
    );
    eprintln!("This template lets Pelickan contact:");
    for h in &t.hosts.api {
        eprintln!("  {}  {}", pad(h, 40), dim("(catalogue)"));
    }
    for h in &t.hosts.files {
        eprintln!("  {}  {}", pad(h, 40), dim("(file downloads)"));
    }
    eprintln!(
        "{}",
        dim("It cannot run code, read your files, or see tokens for other sites.")
    );
    // A new host is never accepted by --yes.
    if !confirm("Add template?", false)? {
        return Err(Exit(5, "not added".into()).into());
    }
    let _ = ctx;
    Ok(())
}

fn confirm(question: &str, default_yes: bool) -> Result<bool> {
    if !std::io::stdin().is_terminal() {
        return Ok(false);
    }
    eprint!("{question} {} ", dim(if default_yes { "[Y/n]" } else { "[y/N]" }));
    std::io::stderr().flush().ok();
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    let a = line.trim().to_ascii_lowercase();
    Ok(if a.is_empty() {
        default_yes
    } else {
        a == "y" || a == "yes"
    })
}

/// The overview, from today's saved copy unless `refresh`.
async fn load_stats(ctx: &Ctx, site: &Site, refresh: bool) -> Result<pelickan_core::stats::PortalStats> {
    let st = if refresh {
        pelickan_core::stats::fetch(site, &ctx.dirs.data).await?
    } else {
        pelickan_core::stats::get(site, &ctx.dirs.data).await?
    };
    Ok(st)
}

fn log_cmd(ctx: &Ctx, lines: usize, path: bool, clear: bool) -> Result<u8> {
    let file = ctx.dirs.data.join(pelickan_core::reqlog::FILE_NAME);
    if path {
        println!("{}", file.display());
        return Ok(0);
    }
    if clear {
        let _ = std::fs::remove_file(&file);
        ctx.say("request log cleared");
        return Ok(0);
    }
    let rows = pelickan_core::reqlog::tail(&file, lines);
    if ctx.g.json {
        ctx.out_json(json!(rows));
        return Ok(0);
    }
    if rows.is_empty() {
        ctx.say(dim(
            "nothing logged yet (set PELICKAN_REQUEST_LOG=full for more detail, or off to stop logging)",
        ));
    }
    for r in rows {
        println!("{r}");
    }
    Ok(0)
}

async fn stats(ctx: &Ctx, refresh: bool) -> Result<u8> {
    let store = ctx.store()?;
    let (site, _) = ctx.site(&store)?;
    let st = load_stats(ctx, &site, refresh).await?;
    if ctx.g.json {
        ctx.out_json(json!(st));
        return Ok(0);
    }
    ctx.say(bold(&site.template.name));
    for l in st.lines() {
        ctx.say(format!("  {l}"));
    }
    Ok(0)
}

// ── list / search / packages / show ──────────────────────────────────────

async fn list(ctx: &Ctx, sort: &str, limit: Option<usize>) -> Result<u8> {
    let store = ctx.store()?;
    let (site, _) = ctx.site(&store)?;
    let mut cols = site.collections().await?;
    if sort == "name" {
        cols.sort_by_key(|c| c.label.to_lowercase());
    }
    let all = cols.len();
    if let Some(n) = limit {
        cols.truncate(n);
    }
    if ctx.g.json {
        ctx.out_json(json!(cols));
        return Ok(0);
    }
    let noun = site.template.collection_noun();
    ctx.say(format!(
        "{}  {}",
        bold(&site.template.name),
        dim(&format!(
            "{} {}",
            fmt::count(all as u64),
            noun[if all == 1 { 0 } else { 1 }]
        ))
    ));
    let label_w = cols
        .iter()
        .map(|c| c.label.chars().count())
        .max()
        .unwrap_or(10)
        .min(48);
    for c in &cols {
        ctx.say(format!(
            "  {}  {:>9}  {}",
            pad(&fmt::truncate(&c.label, 48), label_w),
            c.count.map(fmt::count).unwrap_or_default(),
            dim(&c.slug)
        ));
    }
    Ok(0)
}

fn parse_filters(f: &[String]) -> Result<Vec<(String, String)>> {
    f.iter()
        .map(|s| {
            s.split_once('=')
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                .ok_or_else(|| Exit(2, format!("--filter wants field=value, got `{s}`")).into())
        })
        .collect()
}

async fn find_collection(site: &Site, key: &str) -> Result<Collection> {
    let cols = site.collections().await?;
    let k = key.to_lowercase();
    cols.iter()
        .find(|c| c.slug == k || c.value == key)
        .or_else(|| cols.iter().find(|c| c.label.to_lowercase() == k))
        .or_else(|| {
            let m: Vec<&Collection> = cols
                .iter()
                .filter(|c| c.label.to_lowercase().contains(&k))
                .collect();
            (m.len() == 1).then(|| m[0])
        })
        .cloned()
        .ok_or_else(|| {
            Exit(
                4,
                format!(
                    "no {} matches `{key}` (see `pelickan list`)",
                    site.template.collection_noun()[0]
                ),
            )
            .into()
        })
}

async fn datasets(ctx: &Ctx, collection: Option<&str>, text: Option<&str>, o: &ListOpts) -> Result<u8> {
    let store = ctx.store()?;
    let (site, _) = ctx.site(&store)?;
    let col = match collection {
        Some(k) => Some(find_collection(&site, k).await?),
        None => None,
    };
    let page = site
        .datasets(&DatasetQuery {
            collection: col.as_ref(),
            text,
            filters: parse_filters(&o.filters)?,
            since: o.since.as_deref(),
            sort: o.sort.as_deref(),
            bbox: o.bbox.as_deref(),
            page: o.page.saturating_sub(1),
            rows: Some(o.limit.clamp(1, 1000)),
        })
        .await?;
    if ctx.g.json {
        ctx.out_json(json!({
            "count": page.count,
            "page": o.page,
            "results": page.results.iter().map(|d| json!({
                "id": d.id(), "name": d.name(), "title": d.title(),
                "formats": d.formats(), "files": d.resources().len(), "modified": d.modified(),
            })).collect::<Vec<_>>(),
            "facets": page.facets.iter().map(|(f, items)| json!({"field": f, "items": items})).collect::<Vec<_>>(),
        }));
        return Ok(0);
    }
    let noun = site.template.dataset_noun();
    let from = (o.page.saturating_sub(1)) * o.limit as u64;
    let scope = col
        .as_ref()
        .map(|c| format!(" in {}", c.label))
        .unwrap_or_default();
    ctx.say(format!(
        "{}{}  {}",
        bold(&format!(
            "{} {}",
            fmt::count(page.count),
            noun[if page.count == 1 { 0 } else { 1 }]
        )),
        scope,
        dim(&if page.results.is_empty() {
            String::new()
        } else {
            format!("showing {}–{}", from + 1, from + page.results.len() as u64)
        })
    ));
    for d in &page.results {
        let files = d.resources().len();
        ctx.say(format!(
            "  {}\n  {}  {}",
            fmt::truncate(d.title(), 90),
            accent(d.name()),
            dim(&format!(
                "{} · {} file{} · {}",
                if d.formats().is_empty() {
                    "—".into()
                } else {
                    d.formats().join(" ")
                },
                files,
                if files == 1 { "" } else { "s" },
                fmt::ago(d.modified())
            ))
        ));
    }
    if page.count > from + page.results.len() as u64 {
        ctx.say(dim(&format!("  next page: --page {}", o.page + 1)));
    }
    Ok(0)
}

async fn show(ctx: &Ctx, key: &str, all: bool) -> Result<u8> {
    let store = ctx.store()?;
    let (site, approved) = ctx.site(&store)?;
    let d = site.dataset(key).await?;
    let policy = SitePolicy::from_template(&site.template, &approved);
    if ctx.g.json {
        ctx.out_json(json!({
            "id": d.id(), "name": d.name(), "title": d.title(), "notes": d.notes(),
            "modified": d.modified(), "licence": d.licence(), "page": site.dataset_page(&d),
            "fields": site.fields(&d, all).into_iter().map(|(k, v)| json!({"label": k, "value": v})).collect::<Vec<_>>(),
            "files": d.resources().iter().enumerate().map(|(i, r)| json!({
                "n": i + 1, "id": r.id(), "name": r.label(), "format": r.format(),
                "size": r.size(site.template.size_field()).map(|s| s.bytes()),
                "link": site.file_link(r).map(|u| u.to_string()),
            })).collect::<Vec<_>>(),
        }));
        return Ok(0);
    }
    ctx.say(bold(d.title()));
    ctx.say(dim(&format!(
        "{} · updated {} · {}",
        d.name(),
        d.modified()
            .map(|m| m.chars().take(10).collect::<String>())
            .unwrap_or_else(|| "—".into()),
        d.licence().unwrap_or("no licence given")
    )));
    ctx.say(dim(&site.dataset_page(&d)));
    let fields = site.fields(&d, all);
    if !fields.is_empty() {
        ctx.say("");
        let w = fields
            .iter()
            .map(|(k, _)| k.chars().count())
            .max()
            .unwrap_or(0)
            .min(28);
        for (k, v) in fields {
            ctx.say(format!(
                "  {}  {}",
                dim(&pad(&fmt::truncate(&k, 28), w)),
                fmt::truncate(&fmt::one_line(&v), 100)
            ));
        }
    }
    if let Some(n) = d.notes() {
        ctx.say("");
        for line in wrap(&fmt::one_line(n), 92).iter().take(8) {
            ctx.say(format!("  {line}"));
        }
    }
    let res = d.resources();
    ctx.say("");
    ctx.say(bold(&format!(
        "{} {}",
        res.len(),
        site.template.resource_noun()[if res.len() == 1 { 0 } else { 1 }]
    )));
    for (i, r) in res.iter().enumerate() {
        let host = site
            .file_link(r)
            .map(|u| {
                let h = u.host_str().unwrap_or("?").to_string();
                if policy.allows(&u) {
                    dim(&h)
                } else {
                    warn(&format!("{h} (new host)"))
                }
            })
            .unwrap_or_else(|| bad("no link"));
        ctx.say(format!(
            "  {:>2}  {}  {}  {}  {}",
            i + 1,
            pad(&fmt::truncate(&r.label(), 52), 52),
            pad(&r.format().unwrap_or("—").to_ascii_uppercase(), 6),
            pad(&fmt::size(r.size(site.template.size_field())), 10),
            host
        ));
    }
    if site.template.session_mode() == SessionMode::Browser {
        ctx.say(dim(
            "  This portal may ask for a person on file links: see `pelickan session`.",
        ));
    }
    Ok(0)
}

// ── preview ──────────────────────────────────────────────────────────────

/// `pelickan preview <dataset> [file]`: the files, or a look inside one.
async fn preview(ctx: &Ctx, key: &str, file: Option<&str>) -> Result<u8> {
    use pelickan_core::fetch::{FetchError, Resolution};
    use pelickan_core::preview::{self, PeekError};
    // A file already on disk (say, one Pelickan downloaded) needs no site.
    let local = std::path::Path::new(key);
    if file.is_none() && local.is_file() {
        let name = local
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| key.to_string());
        let peek = preview::peek_file(local)
            .await
            .map_err(|e| Exit(1, format!("Couldn't look inside {name}: {e}")))?;
        if ctx.g.json {
            ctx.out_json(json!({ "path": local, "preview": peek }));
            return Ok(0);
        }
        ctx.say(bold(&name));
        print_peek(ctx, &peek);
        return Ok(0);
    }
    let store = ctx.store()?;
    let (site, approved) = ctx.site(&store)?;
    let d = site.dataset(key).await?;
    let policy = SitePolicy::from_template(&site.template, &approved);
    let files = preview::files(&site, &d, &policy);
    let Some(file) = file else {
        if ctx.g.json {
            ctx.out_json(json!({ "dataset": d.name(), "title": d.title(), "files": files }));
            return Ok(0);
        }
        ctx.say(bold(d.title()));
        for f in &files {
            let kind = if f.ext == "other" {
                f.format.clone().unwrap_or_else(|| "—".into())
            } else {
                f.ext.to_uppercase()
            };
            let host = match (&f.host, f.allowed) {
                (Some(h), false) => warn(&format!("{h} (new host)")),
                (None, _) => bad("no link"),
                _ => String::new(),
            };
            ctx.say(format!(
                "  {:>2}  {}  {}  {}  {}",
                f.index + 1,
                pad(&fmt::truncate(&f.name, 52), 52),
                pad(&fmt::truncate(&kind, 6), 6),
                pad(&f.size.map(fmt::bytes).unwrap_or_else(|| "—".into()), 10),
                host
            ));
        }
        ctx.say(dim(&format!(
            "Look inside one with `pelickan preview {} <number>`.",
            d.name()
        )));
        return Ok(0);
    };
    // A number as `show` lists them, else the one file whose name contains the words.
    let index = match file.parse::<usize>() {
        Ok(n) if (1..=files.len()).contains(&n) => n - 1,
        Ok(n) => return Err(Exit(4, format!("{} has no file {n}; it has {}", d.name(), files.len())).into()),
        Err(_) => {
            let want = file.to_lowercase();
            let hits: Vec<_> = files
                .iter()
                .filter(|f| f.name.to_lowercase().contains(&want))
                .collect();
            match hits.as_slice() {
                [one] => one.index,
                [] => {
                    return Err(Exit(4, format!("no file of {} is named like \"{file}\"", d.name())).into())
                }
                many => {
                    return Err(Exit(
                        2,
                        format!("\"{file}\" matches {} files; give its number instead", many.len()),
                    )
                    .into())
                }
            }
        }
    };
    let sessions = Sessions::new(&ctx.dirs.data);
    let session = ops::session_for(&site, &sessions);
    let client = fetch::client();
    let peek = match preview::peek_resource(&client, &site, &d, index, &policy, session.as_ref()).await {
        Ok(p) => p,
        Err(e) => {
            let code = match &e {
                PeekError::Fetch(FetchError::NotResolved(Resolution::HostNotAllowed(_))) => 5,
                PeekError::Fetch(FetchError::NotResolved(Resolution::Challenge { .. })) => 7,
                PeekError::Unreadable(_) => 1,
                _ => 3,
            };
            return Err(Exit(code, format!("Couldn't look inside {}: {e}", files[index].name)).into());
        }
    };
    if ctx.g.json {
        ctx.out_json(json!({ "dataset": d.name(), "file": files[index], "preview": peek }));
        return Ok(0);
    }
    ctx.say(bold(&files[index].name));
    print_peek(ctx, &peek);
    Ok(0)
}

fn print_peek(ctx: &Ctx, peek: &pelickan_core::preview::Peek) {
    let width = ratatui::crossterm::terminal::size()
        .map(|(w, _)| w as usize)
        .unwrap_or(100)
        .clamp(40, 160);
    for l in crate::peek::lines(peek, width) {
        ctx.say(if l.note { dim(&l.text) } else { l.text });
    }
}

fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for w in s.split_whitespace() {
        let cur = lines.last_mut().expect("one line");
        if !cur.is_empty() && cur.chars().count() + 1 + w.chars().count() > width {
            lines.push(w.to_string());
        } else {
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(w);
        }
    }
    lines
}

// ── get ──────────────────────────────────────────────────────────────────

/// What a bulk get walks: a collection, a search, or both.
struct GetScope<'a> {
    collection: Option<&'a str>,
    query: Option<&'a str>,
    filters: &'a [String],
    since: Option<&'a str>,
}

impl GetScope<'_> {
    fn is_bulk(&self) -> bool {
        self.collection.is_some() || self.query.is_some() || !self.filters.is_empty() || self.since.is_some()
    }
}

#[allow(clippy::too_many_arguments)]
async fn get(
    ctx: &Ctx,
    target: Option<&str>,
    scope: GetScope<'_>,
    formats: &[String],
    name_filter: FileFilter,
    to: Option<&str>,
    dry_run: bool,
    parallel: usize,
    limit: Option<u64>,
) -> Result<u8> {
    let mut store = ctx.store()?;
    let (site, approved) = ctx.site(&store)?;
    let formats: Vec<String> = formats
        .iter()
        .map(|f| f.trim().to_ascii_uppercase())
        .filter(|f| !f.is_empty())
        .collect();
    let fmt_ok = |r: &pelickan_core::Resource| {
        (formats.is_empty()
            || r.format()
                .is_some_and(|f| formats.contains(&f.to_ascii_uppercase())))
            && name_filter.matches(&pelickan_core::paths::file_name(r))
    };
    let root = ctx.dirs.downloads.join(ops::site_dir(&site.template));

    let mut jobs: Vec<FileJob>;
    let mut datasets_seen = 0u64;
    match (target, scope.is_bulk()) {
        (_, true) => {
            let col = match scope.collection {
                Some(ck) => Some(find_collection(&site, ck).await?),
                None => None,
            };
            let filters = parse_filters(scope.filters)?;
            let what = match (&col, scope.query) {
                (Some(c), Some(q)) => format!("{} · “{q}”", c.label),
                (Some(c), None) => c.label.clone(),
                (None, Some(q)) => format!("“{q}”"),
                (None, None) => "matches".to_string(),
            };
            let max = limit.unwrap_or(u64::MAX);
            let q = ops::BulkQuery {
                collection: col.as_ref(),
                text: scope.query,
                filters,
                since: scope.since,
                to,
            };
            let (j, seen) = ops::plan_bulk(&site, &root, &q, max, &fmt_ok, |page, pages| {
                ctx.note(format!(
                    "{} checking {} · page {} of {}",
                    dim("·"),
                    what,
                    page,
                    pages
                ));
            })
            .await?;
            jobs = j;
            datasets_seen = seen;
        }
        (Some(t), false) => {
            let (dkey, fkey) = match t.split_once('/') {
                Some((d, f)) if !f.is_empty() => (d, Some(f)),
                _ => (t.trim_end_matches('/'), None),
            };
            let d: Dataset = site.dataset(dkey).await?;
            let res = d.resources();
            let pick: Option<usize> = match fkey {
                None => None,
                Some(f) => Some(
                    f.parse::<usize>()
                        .ok()
                        .filter(|n| *n >= 1 && *n <= res.len())
                        .map(|n| n - 1)
                        .or_else(|| res.iter().position(|r| r.id() == f))
                        .or_else(|| {
                            res.iter()
                                .position(|r| r.label() == f || pelickan_core::paths::file_name(r) == f)
                        })
                        .ok_or_else(|| {
                            Exit(
                                4,
                                format!("no file `{f}` in {} (see `pelickan show {}`)", d.name(), d.name()),
                            )
                        })?,
                ),
            };
            jobs = ops::plan_dataset_to(&site, &root, None, &d, to, |i, r| {
                pick.is_none_or(|p| p == i) && fmt_ok(r)
            });
        }
        (None, false) => {
            return Err(Exit(
                2,
                "give a dataset, <dataset>/<file>, --collection or --query".into(),
            )
            .into())
        }
    }

    if to.is_some() {
        let mut taken = std::collections::HashSet::new();
        for j in &mut jobs {
            j.dest = pelickan_core::paths::unique_path(std::mem::take(&mut j.dest), &mut taken);
        }
    }

    // Preflight.
    let known: u64 = jobs.iter().filter_map(|j| j.size.map(|s| s.bytes())).sum();
    let unknown = jobs.iter().filter(|j| j.size.is_none()).count();
    let policy = SitePolicy::from_template(&site.template, &approved);
    let hosts = ops::new_hosts(&policy, &jobs);
    if !ctx.g.json {
        ctx.note(format!(
            "{} {} file{}{} · {}{} → {}",
            bold("Get"),
            fmt::count(jobs.len() as u64),
            if jobs.len() == 1 { "" } else { "s" },
            if scope.is_bulk() {
                format!(" from {} datasets", fmt::count(datasets_seen))
            } else {
                String::new()
            },
            fmt::bytes(known),
            if unknown > 0 {
                format!(" + {unknown} of unknown size")
            } else {
                String::new()
            },
            dim(&root.display().to_string())
        ));
    }
    // The folder these files go into: the download folder, or with an
    // absolute `--to`, the folder all of them share.
    let lib_root = library_root(&ctx.dirs.downloads, &jobs);
    let fit = space::fit(&lib_root, known);
    if !fit.fits {
        if let Some(free) = fit.free {
            let what = if known > 0 {
                format!("This get is {} and the drive", fmt::bytes(known))
            } else {
                "The drive".to_string()
            };
            let text = format!(
                "{what} has {} free (Pelickan keeps {} spare), so it will pause when the drive is nearly full. Free up space, or choose another folder with --download-dir.",
                fmt::bytes(free),
                fmt::bytes(fit.reserve)
            );
            if ctx.g.json {
                eprintln!(
                    "{}",
                    json!({"warning": "no-space", "need": known, "free": free, "reserve": fit.reserve, "at": lib_root})
                );
            } else {
                ctx.note(warn(&text));
            }
        }
    }
    if dry_run {
        if ctx.g.json {
            for j in &jobs {
                println!(
                    "{}",
                    json!({"plan": j.label, "dataset": j.dataset_name, "dest": j.dest, "size": j.size.map(|s| s.bytes()), "link": j.link.as_ref().map(Url::as_str)})
                );
            }
        } else {
            for j in &jobs {
                ctx.say(format!(
                    "  {}  {}  {}",
                    pad(&fmt::size(j.size), 10),
                    j.label,
                    dim(&j.dest.display().to_string())
                ));
            }
            for h in &hosts {
                ctx.say(warn(&format!("  new host: {h} (would ask before downloading)")));
            }
        }
        return Ok(0);
    }
    if jobs.is_empty() {
        ctx.note("nothing to get");
        return Ok(0);
    }
    // New hosts: always asked, never accepted by --yes.
    let mut approved_now = approved.clone();
    for h in &hosts {
        if confirm(
            &format!(
                "Files are on {} which {} does not list. Allow it for this site?",
                bold(h),
                site.template.name
            ),
            false,
        )? {
            store.approve_file_host(&site.template.id, h);
            approved_now.push(h.clone());
        }
    }
    if approved_now.len() != approved.len() {
        store.save()?;
    }
    let big = jobs.len() >= 100 || known >= 1 << 30;
    if big
        && !ctx.g.yes
        && !confirm(
            &format!("Get {} files ({})?", jobs.len(), fmt::bytes(known)),
            true,
        )?
    {
        return Err(Exit(5, "preflight declined".into()).into());
    }
    let policy = Arc::new(SitePolicy::from_template(&site.template, &approved_now));

    // Remember the folder as a library, so it can be seen and moved.
    std::fs::create_dir_all(&lib_root).with_context(|| format!("making {}", lib_root.display()))?;
    Libraries::open(&ctx.dirs.data)
        .add(&lib_root)
        .with_context(|| format!("remembering {} as a library", lib_root.display()))?;

    // Write the plan to the queue first, so a stopped run can be resumed.
    let queue = Queue::open(&ctx.dirs.data)?;
    let mut items = Vec::new();
    for j in jobs {
        let id = queue.enqueue(&ops::new_queue_job(&site.template.id, &j))?;
        items.push((id, j));
    }
    run_jobs(ctx, &site, &queue, policy, items, parallel).await
}

/// The library a plan goes into: `downloads`, unless some files go outside
/// it (an absolute `--to`); then the deepest folder they all share.
fn library_root(downloads: &std::path::Path, jobs: &[FileJob]) -> std::path::PathBuf {
    if jobs.iter().all(|j| j.dest.starts_with(downloads)) {
        return downloads.to_path_buf();
    }
    let mut common: Option<std::path::PathBuf> = None;
    for j in jobs {
        let parent = j.dest.parent().unwrap_or(&j.dest);
        common = Some(match common {
            None => parent.to_path_buf(),
            Some(c) => c
                .ancestors()
                .find(|a| parent.starts_with(a))
                .map(std::path::Path::to_path_buf)
                .unwrap_or_default(),
        });
    }
    common
        .filter(|c| c.parent().is_some())
        .unwrap_or_else(|| downloads.to_path_buf())
}

/// Run queued jobs of one site, recording how each ends. Returns the exit code.
async fn run_jobs(
    ctx: &Ctx,
    site: &Site,
    queue: &Queue,
    policy: Arc<SitePolicy>,
    items: Vec<(i64, FileJob)>,
    parallel: usize,
) -> Result<u8> {
    let sessions = Sessions::new(&ctx.dirs.data);
    let session = ops::session_for(site, &sessions);
    let client = fetch::client();
    let sem = Arc::new(Semaphore::new(
        parallel.clamp(1, site.template.max_concurrent() as usize),
    ));
    let tty = std::io::stderr().is_terminal() && !ctx.g.json && !ctx.g.quiet;
    // So downloads into a library that is moving, or whose drive is gone,
    // wait instead of writing.
    Libraries::open(&ctx.dirs.data);
    // Set when the drive fills: files not yet started stay queued.
    let stop = Arc::new(AtomicBool::new(false));
    let n = items.len();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    for (id, job) in items {
        let (client, policy, session, sem, tx, stop) = (
            client.clone(),
            policy.clone(),
            session.clone(),
            sem.clone(),
            tx.clone(),
            stop.clone(),
        );
        tokio::spawn(async move {
            let _p = sem.acquire().await.expect("open");
            if stop.load(Ordering::SeqCst) {
                let _ = tx.send((id, job, None));
                return;
            }
            let mut last = std::time::Instant::now();
            let label = job.label.clone();
            let mut cb = |p: Progress| {
                if tty && last.elapsed().as_millis() > 120 {
                    last = std::time::Instant::now();
                    eprint!("\r\x1b[2K  {} {}", bar(p), dim(&fmt::truncate_middle(&label, 50)));
                }
            };
            let outcome = ops::run_job(&client, &policy, session.as_ref(), &job, &mut cb).await;
            if matches!(outcome, Outcome::NoSpace(_)) {
                stop.store(true, Ordering::SeqCst);
            }
            let _ = tx.send((id, job, Some(outcome)));
        });
    }
    drop(tx);
    let mut failed = 0;
    let mut person: Option<Url> = None;
    let mut short: Option<space::Short> = None;
    let mut not_started = 0usize;
    for _ in 0..n {
        let Some((id, job, outcome)) = rx.recv().await else {
            break;
        };
        // Not started because the drive filled: it stays queued as it is.
        let Some(outcome) = outcome else {
            not_started += 1;
            continue;
        };
        // A busy server or a dropped connection is not the file's fault: keep
        // it queued so `pelickan queue run` picks it up later.
        let (state, err) = match &outcome {
            Outcome::Busy(_) => (JobState::Queued, None),
            o => ops::state_of(o),
        };
        queue.set_state(id, state, err.as_deref())?;
        if let ops::Outcome::Done { bytes, .. } = &outcome {
            let _ = pelickan_core::provenance::record(site, &job, *bytes).await;
        }
        if tty {
            eprint!("\r\x1b[2K");
        }
        if ctx.g.json {
            println!(
                "{}",
                serde_json::to_string(&outcome_json(&job, &outcome)).expect("json")
            );
        } else if !matches!(outcome, Outcome::NoSpace(_)) {
            // A full drive gets one line at the end, not one per file.
            ctx.say(outcome_line(
                &job,
                &outcome,
                &ops::portal_page(site, &job.dataset_name),
            ));
        }
        match outcome {
            Outcome::Done { .. } | Outcome::AlreadyThere | Outcome::Held(_) => {}
            Outcome::NoSpace(s) => {
                short.get_or_insert(s);
            }
            Outcome::NeedsPerson { at } => {
                failed += 1;
                person.get_or_insert(at);
            }
            _ => failed += 1,
        }
    }
    if let Some(s) = &short {
        if ctx.g.json {
            println!(
                "{}",
                json!({"status": "paused", "reason": "no-space", "waiting": not_started, "detail": space_json(s)})
            );
        } else if !ctx.space_said.swap(true, Ordering::SeqCst) {
            ctx.note(warn(&space_line(s)));
        }
    }
    if let Some(at) = person {
        let id = site.template.id.clone();
        let msg = if site.template.session_mode() == SessionMode::Browser {
            format!(
                "{} wants a person to confirm. Open {at} in your browser, clear the check, copy the Cookie header for {}, then run `pelickan session set {id}` and get again.",
                site.template.name,
                at.host_str().unwrap_or("the portal")
            )
        } else {
            format!(
                "{} is blocking app downloads. Open {at} in your browser instead.",
                site.template.name
            )
        };
        ctx.note(warn(&msg));
        return Ok(7);
    }
    Ok(if failed > 0 || short.is_some() { 6 } else { 0 })
}

// ── queue ────────────────────────────────────────────────────────────────

fn state_word(s: JobState) -> String {
    match s {
        JobState::Queued => dim("queued"),
        JobState::Done => good("done"),
        JobState::Failed => bad("failed"),
        JobState::NeedsPerson => warn("needs you"),
        JobState::BlockedHost => warn("new host"),
    }
}

async fn queue_cmd(ctx: &Ctx, action: QueueAction) -> Result<u8> {
    let queue = Queue::open(&ctx.dirs.data)?;
    let store = ctx.store()?;
    // With --site, only that site; otherwise every site in the queue.
    let site_id: Option<String> = match &ctx.g.site {
        Some(k) => Some(store.find(k)?.id().to_string()),
        None => None,
    };
    let sid = site_id.as_deref();
    match action {
        QueueAction::List { all } => {
            let counts = queue.counts(sid)?;
            let jobs: Vec<_> = queue
                .list(sid, &[])?
                .into_iter()
                .filter(|j| j.state != JobState::Done)
                .collect();
            if ctx.g.json {
                ctx.out_json(json!({
                    "counts": counts.iter().map(|(s, n)| json!({"state": s.as_str(), "count": n})).collect::<Vec<_>>(),
                    "jobs": jobs.iter().map(|j| json!({"site": j.site_id, "dataset": j.dataset, "file": j.label, "dest": j.dest, "state": j.state.as_str(), "error": j.error})).collect::<Vec<_>>(),
                }));
                return Ok(0);
            }
            if counts.is_empty() {
                ctx.say("The queue is empty. `pelickan get` fills it.");
                return Ok(0);
            }
            let summary: Vec<String> = counts
                .iter()
                .map(|(s, n)| format!("{} {}", fmt::count(*n), state_word(*s)))
                .collect();
            ctx.say(summary.join(dim(" · ").as_str()));
            for j in jobs.iter().take(if all { usize::MAX } else { 40 }) {
                ctx.say(format!(
                    "  {}  {}  {}  {}",
                    pad(&state_word(j.state), 10),
                    pad(&dim(&j.site_id), 18),
                    fmt::truncate_middle(&j.label, 50),
                    j.error
                        .as_deref()
                        .map(|e| dim(&fetch::redact_urls(e)))
                        .unwrap_or_default()
                ));
            }
            if !all && jobs.len() > 40 {
                ctx.say(dim(&format!("  … and {} more (--all)", jobs.len() - 40)));
            }
            Ok(0)
        }
        QueueAction::Clear { all } => {
            let n = queue.clear(sid, all)?;
            ctx.say(format!("Forgot {n} file{}.", if n == 1 { "" } else { "s" }));
            Ok(0)
        }
        QueueAction::Run { parallel } => {
            let waiting = queue.list(sid, &[JobState::Queued, JobState::Failed, JobState::NeedsPerson])?;
            if waiting.is_empty() {
                ctx.note("nothing waiting");
                return Ok(0);
            }
            let mut sites: Vec<String> = waiting.iter().map(|j| j.site_id.clone()).collect();
            sites.sort();
            sites.dedup();
            let mut code = 0u8;
            for id in sites {
                let installed = match store.find(&id) {
                    Ok(s) => s,
                    Err(_) => {
                        ctx.note(warn(&format!("{id} is no longer installed; skipping its files")));
                        continue;
                    }
                };
                let site = Site::new(installed.template.clone());
                let policy = Arc::new(SitePolicy::from_template(
                    &site.template,
                    &installed.approved_file_hosts,
                ));
                let items: Vec<(i64, FileJob)> = waiting
                    .iter()
                    .filter(|j| j.site_id == id)
                    .map(|j| (j.id, FileJob::from_queue(j)))
                    .collect();
                ctx.note(format!(
                    "{} {} · {} files",
                    bold("Resuming"),
                    site.template.name,
                    items.len()
                ));
                let c = run_jobs(ctx, &site, &queue, policy, items, parallel).await?;
                code = code.max(c);
            }
            let blocked = queue.list(sid, &[JobState::BlockedHost])?.len();
            if blocked > 0 {
                ctx.note(warn(&format!(
                    "{blocked} file{} on hosts you have not allowed; run `pelickan get` on them to be asked",
                    if blocked == 1 { " is" } else { "s are" }
                )));
            }
            Ok(code)
        }
    }
}

fn bar(p: Progress) -> String {
    const W: usize = 24;
    match p.total {
        Some(t) if t > 0 => {
            let frac = (p.written as f64 / t as f64).clamp(0.0, 1.0);
            let filled = (frac * W as f64).round() as usize;
            format!(
                "{}{} {:>3}% {}",
                accent(&"━".repeat(filled)),
                dim(&"─".repeat(W - filled)),
                (frac * 100.0) as u32,
                dim(&format!("{}/{}", fmt::bytes(p.written), fmt::bytes(t)))
            )
        }
        _ => format!("{} {}", accent("…"), fmt::bytes(p.written)),
    }
}

fn outcome_line(job: &FileJob, o: &Outcome, page: &str) -> String {
    let name = fmt::truncate_middle(&job.label, 60);
    match o {
        Outcome::Done { bytes, resumed_from } => format!(
            "{} {}  {}{}",
            good("✓"),
            name,
            dim(&fmt::bytes(*bytes)),
            if *resumed_from > 0 {
                dim(&format!(" (resumed at {})", fmt::bytes(*resumed_from)))
            } else {
                String::new()
            }
        ),
        Outcome::AlreadyThere => format!("{} {}  {}", dim("="), name, dim("already on disk")),
        Outcome::NeedsPerson { .. } => {
            format!("{} {}  {}", warn("!"), name, warn("needs a person to confirm"))
        }
        Outcome::NewHost { rule } => format!(
            "{} {}  {}",
            warn("!"),
            name,
            warn(&format!("on a host this site does not list: {rule}"))
        ),
        Outcome::Unavailable { status } => {
            format!(
                "{} {}  {}",
                bad("✗"),
                name,
                bad(&ops::unavailable_text(*status, page))
            )
        }
        Outcome::NoLink => format!("{} {}  {}", bad("✗"), name, bad("no link")),
        Outcome::Busy(e) => format!(
            "{} {}  {}",
            warn("!"),
            name,
            warn(&format!("{e}; still queued, run `pelickan queue run` later"))
        ),
        Outcome::NoSpace(short) => format!(
            "{} {}  {}",
            warn("‖"),
            name,
            warn(&format!(
                "waiting: the drive is nearly full ({} free); still queued",
                fmt::bytes(short.free)
            ))
        ),
        Outcome::Held(why) => format!(
            "{} {}  {}",
            warn("‖"),
            name,
            warn(&format!("held: {why}; still queued"))
        ),
        Outcome::Failed(e) => format!("{} {}  {}", bad("✗"), name, bad(e)),
    }
}

/// The one line a run prints when it stops for space.
fn space_line(short: &space::Short) -> String {
    format!(
        "Paused: the drive is nearly full ({} free, Pelickan keeps {} spare). Free up space or move the library (`pelickan library move`), then run `pelickan queue run` again.",
        fmt::bytes(short.free),
        fmt::bytes(short.reserve)
    )
}

fn outcome_json(job: &FileJob, o: &Outcome) -> serde_json::Value {
    let (status, detail) = match o {
        Outcome::Done { bytes, resumed_from } => {
            ("done", json!({"bytes": bytes, "resumedFrom": resumed_from}))
        }
        Outcome::AlreadyThere => ("exists", json!(null)),
        Outcome::NeedsPerson { at } => ("needs-person", json!({"at": at.as_str()})),
        Outcome::NewHost { rule } => ("new-host", json!({"host": rule})),
        Outcome::Unavailable { status } => ("unavailable", json!({"status": status})),
        Outcome::NoLink => ("no-link", json!(null)),
        Outcome::Busy(e) => ("busy", json!({"error": e})),
        Outcome::NoSpace(short) => ("no-space", space_json(short)),
        Outcome::Held(why) => ("held", json!({"reason": why})),
        Outcome::Failed(e) => ("failed", json!({"error": e})),
    };
    json!({"file": job.label, "dataset": job.dataset_name, "dest": job.dest, "status": status, "detail": detail})
}

fn space_json(short: &space::Short) -> serde_json::Value {
    json!({"need": short.need, "free": short.free, "reserve": short.reserve, "at": short.at})
}

// ── library ──────────────────────────────────────────────────────────────

/// The libraries, with a library for every queued or finished file an older
/// version left without one, and the queue they were counted from.
fn open_libraries(ctx: &Ctx) -> Result<(Libraries, Vec<pelickan_core::queue::Job>)> {
    let mut libs = Libraries::open(&ctx.dirs.data);
    let jobs = Queue::open(&ctx.dirs.data)?.list(None, &[])?;
    let store = ctx.store().ok();
    let depth = |site: &str| {
        store
            .as_ref()
            .and_then(|s| s.find(site).ok())
            .map(|s| library::layout_depth(&s.template))
            .unwrap_or(4)
    };
    libs.adopt(&jobs, &depth)
        .context("remembering the folders older downloads went to")?;
    Ok((libs, jobs))
}

/// How a library is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LibStatus {
    Ok,
    NearlyFull,
    NotConnected,
    MoveUnfinished,
}

impl LibStatus {
    pub(crate) fn of(l: &library::Library, s: &library::Stats) -> LibStatus {
        if l.moving_from.is_some() {
            LibStatus::MoveUnfinished
        } else if s.missing {
            LibStatus::NotConnected
        } else if !s.fits {
            LibStatus::NearlyFull
        } else {
            LibStatus::Ok
        }
    }
    /// For people.
    pub(crate) fn text(self) -> &'static str {
        match self {
            LibStatus::Ok => "ok",
            LibStatus::NearlyFull => "nearly full",
            LibStatus::NotConnected => "not connected",
            LibStatus::MoveUnfinished => "move didn't finish",
        }
    }
    /// For `--json`.
    fn key(self) -> &'static str {
        match self {
            LibStatus::Ok => "ok",
            LibStatus::NearlyFull => "nearly-full",
            LibStatus::NotConnected => "not-connected",
            LibStatus::MoveUnfinished => "move-unfinished",
        }
    }
}

/// A library by name, id or path, or a "not found" that says where to look.
fn pick_library(libs: &Libraries, key: &str) -> Result<library::Library> {
    libs.find(key).cloned().ok_or_else(|| {
        Exit(
            4,
            format!("no library called “{key}” (see `pelickan library list`)"),
        )
        .into()
    })
}

/// A library error in plain words.
fn lib_error(name: &str, e: library::LibError) -> anyhow::Error {
    use library::LibError as E;
    let text = match e {
        E::NotFound(k) => return Exit(4, format!("no library called “{k}” (see `pelickan library list`)")).into(),
        E::NotAFolder(p) => format!("{} is not a folder. Make it first, or pick one that is there.", p.display()),
        E::Inside => format!("{name} cannot move into a folder inside itself."),
        E::Missing(p) => format!(
            "{name}'s folder is not there ({}). Is the drive connected? If you moved it by hand, run `pelickan library find \"{name}\" <folder>`.",
            p.display()
        ),
        E::NoRoom(s) => format!(
            "There isn't room for {name} there: it needs {}, the drive has {} free, and Pelickan keeps {} spare.",
            fmt::bytes(s.need),
            fmt::bytes(s.free),
            fmt::bytes(s.reserve)
        ),
        E::NotThere(p) => format!(
            "None of {name}'s finished files are in {}. Point at the library's folder, or the folder that holds it.",
            p.display()
        ),
        E::Io(e) => format!("{name}: a file could not be read or written ({e})."),
        E::Queue(e) => format!("{name}: the download queue could not be updated ({e})."),
    };
    Exit(1, text).into()
}

fn plural(n: impl Into<u64>, one: &str, many: &str) -> String {
    let n = n.into();
    format!("{} {}", fmt::count(n), if n == 1 { one } else { many })
}

async fn library_cmd(ctx: &Ctx, action: LibraryAction) -> Result<u8> {
    let (mut libs, jobs) = open_libraries(ctx)?;
    match action {
        LibraryAction::List => {
            let rows = libs.stats(&jobs);
            if ctx.g.json {
                ctx.out_json(json!(rows
                    .iter()
                    .map(|(l, s)| json!({
                        "id": l.id, "name": l.name, "path": l.path,
                        "movingFrom": l.moving_from,
                        "status": LibStatus::of(l, s).key(),
                        "files": s.files, "done": s.done, "left": s.left, "stuck": s.stuck,
                        "bytesDone": s.bytes_done, "bytesLeft": s.bytes_left,
                        "free": s.free, "reserve": s.reserve, "fits": s.fits,
                        "missing": s.missing, "sites": s.sites,
                    }))
                    .collect::<Vec<_>>()));
                return Ok(0);
            }
            if rows.is_empty() {
                ctx.say("No libraries yet. `pelickan get` makes one in the download folder.");
                return Ok(0);
            }
            let name_w = rows
                .iter()
                .map(|(l, _)| l.name.chars().count())
                .max()
                .unwrap_or(4)
                .clamp(4, 28);
            ctx.say(dim(&format!(
                "  {}  {:>13}  {:>10}  {:>10}  {}  {}",
                pad("NAME", name_w),
                "FILES",
                "SIZE",
                "FREE",
                pad("STATUS", 18),
                "PATH"
            )));
            for (l, s) in &rows {
                let status = LibStatus::of(l, s);
                let status_txt = match status {
                    LibStatus::Ok => good(status.text()),
                    LibStatus::NearlyFull | LibStatus::MoveUnfinished => warn(status.text()),
                    LibStatus::NotConnected => bad(status.text()),
                };
                ctx.say(format!(
                    "  {}  {:>13}  {:>10}  {:>10}  {}  {}",
                    pad(&fmt::truncate(&l.name, name_w), name_w),
                    format!("{}/{}", fmt::count(s.done), fmt::count(s.files)),
                    fmt::bytes(s.bytes_done),
                    s.free.map(fmt::bytes).unwrap_or_else(|| "—".into()),
                    pad(&status_txt, 18),
                    dim(&l.path.display().to_string())
                ));
            }
            for (l, s) in &rows {
                match LibStatus::of(l, s) {
                    LibStatus::NearlyFull => ctx.say(warn(&format!(
                        "  {}: {} still to get, and its drive has {} free (Pelickan keeps {} spare). Free up space or `pelickan library move \"{}\" <folder>`.",
                        l.name,
                        fmt::bytes(s.bytes_left),
                        s.free.map(fmt::bytes).unwrap_or_default(),
                        fmt::bytes(s.reserve),
                        l.name
                    ))),
                    LibStatus::NotConnected => ctx.say(warn(&format!(
                        "  {}: its folder is not there. Connect the drive, or if you moved it, `pelickan library find \"{}\" <folder>`.",
                        l.name, l.name
                    ))),
                    LibStatus::MoveUnfinished => ctx.say(warn(&format!(
                        "  {}: a move did not finish. Run `pelickan library move \"{}\"` to finish it; its downloads wait until then.",
                        l.name, l.name
                    ))),
                    LibStatus::Ok => {}
                }
            }
            Ok(0)
        }
        LibraryAction::Move { library: key, into } => {
            let l = pick_library(&libs, &key)?;
            let into = match (into, l.moving_from.is_some()) {
                (Some(p), _) => p,
                (None, true) => l.path.clone(),
                (None, false) => {
                    return Err(Exit(
                        2,
                        format!(
                            "say where to move {}: `pelickan library move \"{}\" <folder>`",
                            l.name, l.name
                        ),
                    )
                    .into())
                }
            };
            if l.moving_from.is_some() {
                ctx.note(format!(
                    "{} the move of {} to {}",
                    bold("Finishing"),
                    l.name,
                    l.path.display()
                ));
            } else {
                ctx.note(format!(
                    "{} {} from {} into {}",
                    bold("Moving"),
                    l.name,
                    l.path.display(),
                    into.display()
                ));
            }
            let (json_out, quiet) = (ctx.g.json, ctx.g.quiet);
            let tty = std::io::stderr().is_terminal() && !json_out && !quiet;
            let (id, name) = (l.id.clone(), l.name.clone());
            let moved = tokio::task::spawn_blocking(move || {
                let mut last = std::time::Instant::now() - std::time::Duration::from_secs(10);
                let mut on = |step: MoveStep| {
                    if json_out {
                        println!("{}", serde_json::to_string(&step).expect("json"));
                        return;
                    }
                    if quiet {
                        return;
                    }
                    match step {
                        MoveStep::Waiting { files } => eprintln!(
                            "{} waiting for {} downloading into it to finish…",
                            dim("·"),
                            plural(files as u64, "file", "files")
                        ),
                        MoveStep::Copying {
                            files_done,
                            files,
                            bytes_done,
                            bytes,
                        } => {
                            let end = files_done == files;
                            let every = if tty { 150 } else { 5000 };
                            if !end && last.elapsed().as_millis() < every {
                                return;
                            }
                            last = std::time::Instant::now();
                            let line = format!(
                                "  copying {} of {} files · {} of {}",
                                fmt::count(files_done),
                                fmt::count(files),
                                fmt::bytes(bytes_done),
                                fmt::bytes(bytes)
                            );
                            if tty {
                                eprint!("\r\x1b[2K{line}");
                                if end {
                                    eprintln!();
                                }
                            } else {
                                eprintln!("{line}");
                            }
                        }
                        MoveStep::Updating => eprintln!("{} pointing the queue at the new place…", dim("·")),
                    }
                };
                libs.move_to(&id, &into, &mut on)
            })
            .await
            .context("the move stopped unexpectedly")?
            .map_err(|e| lib_error(&name, e))?;
            if ctx.g.json {
                println!("{}", json!({"moved": moved}));
                return Ok(0);
            }
            ctx.say(format!(
                "{} Moved {} to {}: {} ({}){}.",
                good("✓"),
                name,
                moved.to.display(),
                plural(moved.files, "file", "files"),
                fmt::bytes(moved.bytes),
                if moved.renamed {
                    ", in one step on the same drive"
                } else {
                    ""
                }
            ));
            if !moved.kept.is_empty() {
                ctx.say(warn(&format!(
                    "{} stayed in the old folder because a different file of the same name was already in the new one:",
                    plural(moved.kept.len() as u64, "file", "files")
                )));
                for k in moved.kept.iter().take(10) {
                    ctx.say(format!("  {}", dim(&k.display().to_string())));
                }
                if moved.kept.len() > 10 {
                    ctx.say(dim(&format!("  … and {} more", moved.kept.len() - 10)));
                }
            }
            ctx.say(dim(
                "Downloads still to get carry on there: `pelickan queue run`.",
            ));
            Ok(0)
        }
        LibraryAction::Find { library: key, folder } => {
            let l = pick_library(&libs, &key)?;
            let found = libs.relink(&l.id, &folder).map_err(|e| lib_error(&l.name, e))?;
            let now = libs.find(&l.id).cloned().unwrap_or(l.clone());
            if ctx.g.json {
                ctx.out_json(json!({"id": now.id, "name": now.name, "path": now.path, "found": found}));
                return Ok(0);
            }
            ctx.say(format!(
                "{} {} is at {} now: {} of its finished files are there.",
                good("✓"),
                l.name,
                now.path.display(),
                fmt::count(found)
            ));
            Ok(0)
        }
        LibraryAction::Stop { library: key } => {
            let l = pick_library(&libs, &key)?;
            let n = libs.forget_rest(&l.id).map_err(|e| lib_error(&l.name, e))?;
            if ctx.g.json {
                ctx.out_json(json!({"id": l.id, "name": l.name, "dropped": n}));
                return Ok(0);
            }
            ctx.say(format!(
                "Stopped getting the rest of {}: {} dropped from the queue. Files already downloaded stay.",
                l.name,
                plural(n as u64, "file", "files")
            ));
            Ok(0)
        }
        LibraryAction::Forget { library: key } => {
            let l = pick_library(&libs, &key)?;
            let n = libs.forget(&l.id).map_err(|e| lib_error(&l.name, e))?;
            if ctx.g.json {
                ctx.out_json(json!({"id": l.id, "name": l.name, "dropped": n}));
                return Ok(0);
            }
            ctx.say(format!(
                "Removed {} from Pelickan: {} dropped from the queue. Its files stay on disk in {}.",
                l.name,
                plural(n as u64, "file", "files"),
                l.path.display()
            ));
            Ok(0)
        }
    }
}

// ── session / status / template ──────────────────────────────────────────

fn session_host(t: &Template) -> String {
    Url::parse(t.site_url())
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_default()
}

fn session(ctx: &Ctx, action: SessionAction) -> Result<u8> {
    let store = ctx.store()?;
    let sessions = Sessions::new(&ctx.dirs.data);
    let pick = |s: &Option<String>| store.pick(s.as_deref().or(ctx.g.site.as_deref()));
    match action {
        SessionAction::Status { site } => {
            let s = pick(&site)?;
            let host = session_host(&s.template);
            let held = sessions.get(&host);
            if ctx.g.json {
                ctx.out_json(json!({"site": s.id(), "host": host, "held": held.is_some(), "setAt": held.as_ref().map(|h| h.set_at), "mode": s.template.session_mode()}));
            } else {
                match held {
                    Some(h) => ctx.say(format!(
                        "{} session held for {host}, set {} ago",
                        good("●"),
                        fmt::ago(Some(&iso(h.set_at)))
                    )),
                    None => ctx.say(format!("{} no session for {host}", dim("○"))),
                }
                if s.template.session_mode() != SessionMode::Browser {
                    ctx.say(dim(
                        "  This site's template does not use portal sessions, so none is sent.",
                    ));
                }
            }
            Ok(0)
        }
        SessionAction::Set { site } => {
            let s = pick(&site)?;
            let host = session_host(&s.template);
            if std::io::stdin().is_terminal() {
                eprintln!(
                    "Clear {}'s check in your browser, copy the request's Cookie header for {host}, paste it here, then press Ctrl-D.",
                    s.template.name
                );
            }
            let mut buf = String::new();
            std::io::stdin().read_to_string(&mut buf)?;
            if buf.trim().is_empty() {
                bail!(Exit(2, "no Cookie header on stdin".into()));
            }
            sessions.set(&host, &buf)?;
            ctx.say(format!(
                "{} session stored for {host}; it is sent only to {host}, never to file hosts",
                good("✓")
            ));
            Ok(0)
        }
        SessionAction::Clear { site } => {
            let s = pick(&site)?;
            let host = session_host(&s.template);
            let had = sessions.clear(&host)?;
            ctx.say(if had {
                format!("{} forgot the session for {host}", good("✓"))
            } else {
                format!("no session for {host}")
            });
            Ok(0)
        }
    }
}

fn iso(unix: u64) -> String {
    // Enough for `fmt::ago`: render as an ISO date-time.
    let days = (unix / 86_400) as i64;
    let secs = unix % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}",
        secs / 3600,
        (secs / 60) % 60,
        secs % 60
    )
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn status(ctx: &Ctx) -> Result<u8> {
    let store = ctx.store()?;
    let sessions = Sessions::new(&ctx.dirs.data);
    let default = store.pick(None).ok().map(|s| s.id().to_string());
    if ctx.g.json {
        ctx.out_json(json!({
            "version": env!("CARGO_PKG_VERSION"),
            "dataDir": ctx.dirs.data, "downloadDir": ctx.dirs.downloads,
            "default": default,
            "sites": store.sites().iter().map(|s| json!({"id": s.id(), "session": sessions.get(&session_host(&s.template)).is_some()})).collect::<Vec<_>>(),
        }));
        return Ok(0);
    }
    ctx.say(format!(
        "{} {}",
        style::bold("pelickan"),
        dim(env!("CARGO_PKG_VERSION"))
    ));
    ctx.say(format!("  data       {}", ctx.dirs.data.display()));
    ctx.say(format!("  downloads  {}", ctx.dirs.downloads.display()));
    ctx.say(format!("  sites      {}", store.sites().len()));
    for s in store.sites() {
        let sess = if sessions.get(&session_host(&s.template)).is_some() {
            good(" · session held")
        } else {
            String::new()
        };
        let mark = if Some(s.id()) == default.as_deref() {
            accent("●")
        } else {
            dim("○")
        };
        ctx.say(format!("    {mark} {}{sess}", s.id()));
    }
    ctx.say(dim("  The local cache and stored download queue are not built yet; interrupted gets resume from .part files."));
    Ok(0)
}

async fn template_cmd(ctx: &Ctx, action: TemplateAction) -> Result<u8> {
    match action {
        TemplateAction::Lint { file } => {
            let src =
                std::fs::read_to_string(&file).with_context(|| format!("reading {}", file.display()))?;
            let lint = template::lint_str(&src);
            if ctx.g.json {
                ctx.out_json(json!(lint));
            } else {
                for e in &lint.errors {
                    ctx.say(format!("{} {e}", bad("error")));
                }
                for w in &lint.warnings {
                    ctx.say(format!("{} {w}", warn("warning")));
                }
                if lint.ok() {
                    ctx.say(format!(
                        "{} {} is valid{}",
                        good("✓"),
                        file.display(),
                        dim(" (offline checks; live checks are not built yet)")
                    ));
                }
            }
            Ok(if lint.ok() { 0 } else { 1 })
        }
        TemplateAction::Init { url, output } => {
            let t = probe::probe(&url).await?;
            let body = t.to_json_pretty() + "\n";
            match output {
                Some(p) => {
                    std::fs::write(&p, body).with_context(|| format!("writing {}", p.display()))?;
                    ctx.note(format!("{} wrote {}", good("✓"), p.display()));
                }
                None => print!("{body}"),
            }
            Ok(0)
        }
    }
}

// ── feedback ─────────────────────────────────────────────────────────────

fn feedback(ctx: &Ctx, kind: &str, print: bool) -> Result<u8> {
    use pelickan_core::feedback::{open_in_browser, url, Kind};
    let k = Kind::parse(kind).ok_or_else(|| anyhow::anyhow!("kind must be bug, idea, portal or feedback"))?;
    let u = url(k, "cli", ctx.g.site.as_deref());
    if print || open_in_browser(&u).is_err() {
        println!("{u}");
    } else {
        ctx.note(
            "Opened a prefilled GitHub issue in your browser. Nothing is sent until you submit it there.",
        );
    }
    Ok(0)
}
