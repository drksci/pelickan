//! `pelickan`: one executable. With no command it opens the TUI; with a
//! command it runs it and exits. Reference: `docs/cli.md`.

mod cli;
mod crash_ui;
mod fmt;
mod peek;
pub use pelickan_core::ops;
mod style;
mod tui;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "pelickan",
    version,
    about = "Browse, search and download from CKAN open-data portals.",
    long_about = "Browse, search and download from CKAN open-data portals.\n\nRun with no command to open the terminal app.",
    after_help = "Docs: https://github.com/drksci/pelickan/blob/main/docs/cli.md"
)]
pub struct Cli {
    #[command(flatten)]
    pub global: Global,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Args, Debug, Clone)]
pub struct Global {
    /// Site to act on: an id, a short name (gsq) or a portal URL.
    #[arg(long, global = true, value_name = "ID|URL")]
    pub site: Option<String>,
    /// Machine-readable output: one JSON document per command (NDJSON for get).
    #[arg(long, global = true)]
    pub json: bool,
    /// Errors only.
    #[arg(short, long, global = true)]
    pub quiet: bool,
    /// More detail.
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,
    /// Database and cache folder. Default: the OS app-data folder.
    #[arg(long, global = true, value_name = "PATH", env = "PELICKAN_DATA_DIR")]
    pub data_dir: Option<PathBuf>,
    /// Download root.
    #[arg(long, global = true, value_name = "PATH", env = "PELICKAN_DOWNLOAD_DIR")]
    pub download_dir: Option<PathBuf>,
    /// No colour (NO_COLOR is honoured too).
    #[arg(long, global = true)]
    pub no_color: bool,
    /// Start with defaults: don't resume the stored queue or open the default
    /// site. Used automatically after two crashes in a row.
    #[arg(long, global = true)]
    pub safe: bool,
    /// Let `--site <address>` reach a portal on a private or local network
    /// (refused by default so a pasted link can't probe your own network).
    #[arg(long, global = true)]
    pub allow_private_network: bool,
    /// Accept preflight prompts. Never accepts a new host.
    #[arg(short, long, global = true)]
    pub yes: bool,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// List, add, remove or choose sites.
    Sites {
        #[command(subcommand)]
        action: Option<SitesAction>,
    },
    /// Collections for the site, with counts.
    List {
        /// Sort by count or name.
        #[arg(long, default_value = "count", value_parser = ["count", "name"])]
        sort: String,
        #[arg(long)]
        limit: Option<usize>,
    },
    /// Show the request log: every request Pelickan made to a portal.
    Log {
        /// How many of the newest lines to show.
        #[arg(long, short = 'n', default_value_t = 40)]
        lines: usize,
        /// Print where the log file is and stop.
        #[arg(long)]
        path: bool,
        /// Empty the log.
        #[arg(long)]
        clear: bool,
    },
    /// What is on this portal: dataset count, top organisations and formats.
    Stats {
        /// Ask the portal again instead of using today's saved overview.
        #[arg(long)]
        refresh: bool,
    },
    /// Search the whole site on the server.
    Search {
        /// Search words (Solr syntax works too).
        query: Vec<String>,
        #[command(flatten)]
        opts: ListOpts,
    },
    /// Datasets in a collection.
    Packages {
        /// Collection slug or name, as shown by `pelickan list`.
        collection: String,
        /// Optional search words within the collection.
        #[arg(long, short = 's')]
        search: Option<String>,
        #[command(flatten)]
        opts: ListOpts,
    },
    /// A dataset's details and files.
    Show {
        /// Dataset name or id.
        dataset: String,
        /// `all` to show every field.
        #[arg(long)]
        fields: Option<String>,
    },
    /// Look inside a dataset's files without downloading them, or inside a
    /// file already on disk.
    Preview {
        /// Dataset name or id, or the path of a file on disk.
        dataset: String,
        /// File number (as `show` lists them) or part of its name. Without
        /// one, lists the files.
        file: Option<String>,
    },
    /// Download a file, a dataset or a collection.
    Get {
        /// `<dataset>` or `<dataset>/<file>` (file name, id or number from `show`).
        target: Option<String>,
        /// Get every dataset in this collection instead.
        #[arg(long, value_name = "SLUG")]
        collection: Option<String>,
        /// Get every dataset that matches this search (with or without --collection).
        #[arg(long, value_name = "TEXT")]
        query: Option<String>,
        /// With a search: filter as field=value (repeatable), e.g. res_format=PDF.
        #[arg(long = "filter", value_name = "FIELD=VALUE")]
        filters: Vec<String>,
        /// With a search: only datasets modified since this date (YYYY-MM-DD).
        #[arg(long)]
        since: Option<String>,
        /// Only these formats, e.g. pdf,las.
        #[arg(long, value_delimiter = ',')]
        formats: Vec<String>,
        /// Only files whose saved name matches this glob (`*`, `?`; repeatable).
        #[arg(long = "name", value_name = "GLOB")]
        names: Vec<String>,
        /// Skip files whose saved name matches this glob (repeatable).
        #[arg(long = "exclude", value_name = "GLOB")]
        exclude: Vec<String>,
        /// Only files with these extensions, e.g. pdf,csv.
        #[arg(long = "ext", value_delimiter = ',')]
        exts: Vec<String>,
        /// Where files go: a pattern like `{resource.format}/{dataset.name}/`
        /// (see docs/cli.md). Absolute paths work; `{file.name}` is appended if missing.
        #[arg(long, value_name = "PATTERN")]
        to: Option<String>,
        /// Print the plan and stop.
        #[arg(long)]
        dry_run: bool,
        /// Files at a time (capped by the site's limit).
        #[arg(long, default_value_t = 2)]
        parallel: usize,
        /// With a collection or search: at most this many datasets.
        #[arg(long)]
        limit: Option<u64>,
    },
    /// The stored download queue: what is waiting, resuming it, clearing it.
    Queue {
        #[command(subcommand)]
        action: Option<QueueAction>,
    },
    /// The folders Pelickan downloads into: how far along each is, its drive's
    /// free space, and moving one to another drive.
    #[command(alias = "libraries")]
    Library {
        #[command(subcommand)]
        action: Option<LibraryAction>,
    },
    /// Hold, show or forget a portal session you cleared in your browser.
    Session {
        #[command(subcommand)]
        action: SessionAction,
    },
    /// Sites, sessions and folders.
    Status,
    /// Report a bug, suggest an idea, request a portal or send feedback (opens a prefilled GitHub issue).
    Feedback {
        /// bug, idea, portal or feedback
        #[arg(default_value = "feedback")]
        kind: String,
        /// Print the link instead of opening a browser.
        #[arg(long)]
        print: bool,
    },
    /// Review the last crash report and choose whether to send it (opens a prefilled GitHub issue).
    Crash {
        /// Print the report that would be sent and stop.
        #[arg(long)]
        print: bool,
        /// Panic on purpose, to check crash capture.
        #[arg(long, hide = true)]
        test_panic: bool,
    },
    /// Write and check site templates.
    Template {
        #[command(subcommand)]
        action: TemplateAction,
    },
}

#[derive(Args, Debug, Clone, Default)]
pub struct ListOpts {
    /// Filter as field=value (repeatable), e.g. res_format=PDF.
    #[arg(long = "filter", value_name = "FIELD=VALUE")]
    pub filters: Vec<String>,
    /// Only datasets modified since this date (YYYY-MM-DD).
    #[arg(long)]
    pub since: Option<String>,
    /// Solr sort, e.g. "title_string asc".
    #[arg(long)]
    pub sort: Option<String>,
    /// Bounding box minx,miny,maxx,maxy (portals with spatial search).
    #[arg(long)]
    pub bbox: Option<String>,
    /// Rows per page.
    #[arg(long, default_value_t = 20)]
    pub limit: u32,
    /// Page number, from 1.
    #[arg(long, default_value_t = 1)]
    pub page: u64,
}

#[derive(Subcommand, Debug)]
pub enum SitesAction {
    /// List installed sites.
    List,
    /// Add a portal by URL (probes it), a template id, or a file.
    Add {
        /// Portal URL or template id.
        source: Option<String>,
        /// A .pelickan.json file.
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Remove a site. Downloaded files are kept.
    Remove { id: String },
    /// Make a site the default.
    Use { id: String },
}

#[derive(Subcommand, Debug)]
pub enum QueueAction {
    /// Show what is queued, failed or waiting for you (the default).
    List {
        /// Show every file, not the first 40.
        #[arg(long)]
        all: bool,
    },
    /// Get everything still waiting, picking up where a stopped run left off.
    Run {
        /// Files at a time (capped by each site's limit).
        #[arg(long, default_value_t = 2)]
        parallel: usize,
    },
    /// Forget finished files; with --all, forget everything.
    Clear {
        #[arg(long)]
        all: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum LibraryAction {
    /// Every library: files done, size, free space on its drive (the default).
    #[command(alias = "ls")]
    List,
    /// Move a library into another folder (say, a bigger drive). Files that
    /// are done move with it; the rest download there. With no folder,
    /// finishes a move that was cut short.
    Move {
        /// Library name, id or path, as shown by `pelickan library list`.
        library: String,
        /// The folder to move it into. It keeps its name there.
        into: Option<PathBuf>,
    },
    /// The library's folder is somewhere else now (moved by hand, or the
    /// drive came back under another name): point Pelickan at it.
    Find {
        library: String,
        /// The library's folder, or the folder that holds it.
        folder: PathBuf,
    },
    /// Stop getting the rest of a library. Files already downloaded stay.
    Stop { library: String },
    /// Remove a library from Pelickan. Its files stay on disk.
    Forget { library: String },
}

#[derive(Subcommand, Debug)]
pub enum SessionAction {
    /// Whether a session is held for a site.
    Status { site: Option<String> },
    /// Read a Cookie header from stdin, copied from your own browser after clearing the portal's check.
    Set { site: Option<String> },
    /// Forget the session.
    Clear { site: Option<String> },
}

#[derive(Subcommand, Debug)]
pub enum TemplateAction {
    /// Validate a template file.
    Lint { file: PathBuf },
    /// Probe a portal and write a starting template.
    Init {
        url: String,
        /// Write here instead of stdout.
        #[arg(long, short)]
        output: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    // `pelickan queue | head` should end quietly, not with a panic message.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if info.to_string().contains("Broken pipe") {
            std::process::exit(0);
        }
        default_hook(info);
    }));
    let cli = Cli::parse();
    style::init_color(cli.global.no_color);
    {
        let dirs = pelickan_core::store::Dirs::resolve(cli.global.data_dir.clone(), None);
        let surface = if cli.command.is_none() { "tui" } else { "cli" };
        pelickan_core::reqlog::init(&dirs.data);
        pelickan_core::probe::allow_private_network(cli.global.allow_private_network);
        pelickan_core::crash::install_hook(surface, dirs.data, tui::restore_terminal);
        pelickan_core::crash::note(&format!("start {surface}"));
    }
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    let result = rt.block_on(async {
        match cli.command {
            None => tui::run(cli.global).await,
            Some(cmd) => cli::run(cli.global, cmd).await,
        }
    });
    match result {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            let code = cli::exit_code(&e);
            eprintln!("{} {e:#}", style::bad("error:"));
            ExitCode::from(code)
        }
    }
}
