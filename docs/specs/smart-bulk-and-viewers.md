# Spec: smart bulk downloads and built-in viewers

Status: agreed direction, 13 December 2026. Builds on [releases, queue, series](releases-queue-series.md). Fourteen small tasks, in order; the first two are built with this spec. Sections I and J add watch, notifications, automations and the Activity screen, which a researcher using Pelickan on report series asked for.

## Why

Blake's brief: for sets and repeating data (a series of annual reports, hundreds of tiles, monthly CSVs) a person should choose which files to take (by name pattern, by type), where they go, and in what format. Where a set is better looked at than downloaded, there should be a "view": one infinite-scrolling list of every result, with built-in viewers for documents, images, tables and spatial data, and "open in Google Maps" links. Everything native, no browser dependency, the same model in the terminal and the app.

## Principles

1. **Plan first, then act.** Every bulk get shows the plan (files, size, destinations, new hosts) before any byte moves. Selection, destination and format are all part of the plan, so `--dry-run` shows them.
2. **Closed vocabulary.** Names, folders and conversions use the same closed placeholder and filter set as site templates ([placeholders](../template-schema.md#placeholders-and-filters)). No expressions, no code. Safe-path rules (`paths::sanitize_segment`) apply to every rendered segment.
3. **Templates give defaults, the person overrides.** A site template's `files.layout` is the default; flags and app settings override it for one run, and a saved "recipe" (task H) keeps the choice.
4. **Never leave the download root by accident.** An override may name another folder, but only as a literal leading path the person typed.
5. **View before get.** Viewers read ranges or the first pages where the host allows; a view never queues a download by itself.

## A. Choosing files (selection)

Applies to one dataset, `--collection`, `--query`, and to the app's ticked list.

| Control | CLI | Meaning |
|---|---|---|
| Name pattern | `--name GLOB` (repeatable) | Keep files whose saved name matches any glob. `*` and `?`, case-insensitive. |
| Exclude | `--exclude GLOB` (repeatable) | Drop files matching any glob. Wins over `--name`. |
| Extension | `--ext pdf,csv` | Keep files whose saved name ends in one of these (leading dot optional). |
| Format | `--formats` (exists) | CKAN `format` field, upper-cased. Use `--ext` when the format field is wrong or empty. |
| Size | `--max-size 50MB`, `--min-size` | Task F. Unknown sizes are kept and flagged. |
| Newest only | `--latest N` | Task F. Per dataset, the N most recently modified resources (for repeating data). |

Matching is on `paths::file_name`, the name the file would be saved as, so what the plan shows is what the pattern sees. All filters combine with AND; the plan prints how many files each removed.

## B. Choosing where files go (destination)

`--to PATTERN` replaces the template's `files.layout` for this run.

- Relative: under the site folder of the download root, as the layout is today.
- Absolute (`/data/mines/{dataset.name}/`): the leading segments with no `{` are the literal root; later segments are rendered and sanitised.
- A trailing `/` means "append `{file.name}`". A pattern whose last segment has neither `{file.name}` nor `{file.stem}` gets `{file.name}` appended, so the last segment is always a folder or a full file name and two files cannot collide.
- Two files that render to the same path: the second gets `-2`, `-3` before the extension, and the plan shows it.

Template keys available to `--to` (and later to templates, once frozen in schema v1): the existing `site.url`, `collection.slug`, `dataset.id`, `dataset.name`, `resource.id`, `resource.url`, `file.name`, plus new:

| Key | Value |
|---|---|
| `file.stem` | `file.name` without its extension |
| `file.ext` | extension without the dot, lower case |
| `resource.format` | CKAN format as given, empty if none |

Task E adds `dataset.title`, `dataset.year` (from `metadata_modified`) and `resource.index` (1-based position) after checking they are stable across portals. New filters `lower`, `upper` arrive with them.

## C. Choosing the format (conversion)

`--as FORMAT` converts after download; the original is kept unless `--replace`. Planned conversions, each a separate small task, all in-process Rust:

- CSV ⇄ XLSX (read XLSX first sheet), CSV → JSON Lines, CSV → Parquet (later).
- Shapefile / KML / GPX → GeoJSON.
- PDF → text (searchable index, shared with Phase 4b).
- Images → PNG/JPEG thumbnails only (for views, not for the output tree).

A conversion has a name (`csv->jsonl`), is listed in the plan, and fails per file without stopping the run. Nothing converts that the person did not ask for.

## D. Views: infinite paging over results

A **view** is a lazily paged list of results of the current search or collection, with a detail pane. The data source is the core's paged `DatasetQuery`; a view never loads more than two pages ahead.

- Core: `ViewCursor { query, page, rows }` with `next_page()` and an in-memory window (default 500 rows, older pages evicted, re-fetched on scroll back). Pure data; the UI owns rendering.
- TUI: the dataset list already scrolls; it fetches the next page when the cursor is within five rows of the end, and shows `n of N` in the footer. `G` (another thread) queues every match.
- App: virtualised list, same cursor over the Tauri command `view_next_page`. Selection state survives paging.
- A view of **files** (not datasets) flattens resources: one row per file, with name, format, size, date, and the same filters as section A applied live. Ticking rows, or "select all N matches", feeds the plan screen.
- Repeating data: when many resources in a dataset share a stem differing by a date or number (`report-2019.pdf`, `report-2020.pdf`), the view groups them as a series row with a count, and `--name` is pre-filled with the common pattern.

## E. Viewers

One `Viewer` trait in core (`probe(range) -> Kind`, `render(range) -> Page`), with a terminal renderer and an app renderer per kind. Chosen by extension, then sniffed magic bytes. Not all are native in the terminal; the TUI offers "open with system viewer" instead.

| Kind | App | TUI | Notes |
|---|---|---|---|
| Document (PDF) | PDF.js in the webview, or pdfium via Rust (decided by the Phase 1 prototype) | Text of page N, with a "page 3 of 120" line | Range requests to fetch first pages only. |
| Image | `<img>` with zoom | Half-block render, or sixel/kitty when the terminal says it can | Thumbnails cached beside the metadata cache. |
| Table (CSV, TSV, XLSX, DataStore) | Virtualised grid, sort, column types | Scrollable table, same widget as lists | First 1000 rows streamed; full read is explicit. |
| Spatial (GeoJSON, shapefile, KML, GeoTIFF extent) | MapLibre GL JS: footprint and features, basemap | Bounding box and feature count as text, plus the map link | Never loads a whole large file: shapefile `.shp` header gives the extent; GeoJSON streams. |
| Archive (ZIP) | Tree of members, open one | Listing | Central directory by range request. |
| Text / JSON | Syntax-coloured text | Plain text with paging | Hex dump fallback. |

### Map links

For any dataset or file with a bounding box or point, a **Map** action builds a link and opens it in the system browser. No tiles or keys are loaded by Pelickan for this.

- Point: `https://www.google.com/maps/search/?api=1&query=<lat>,<lon>`
- Extent: the centre point with the same URL (Google's URL scheme takes no boxes), and the box printed beside it.
- Alternatives offered in settings: OpenStreetMap (`https://www.openstreetmap.org/?minlon=..&minlat=..&maxlon=..&maxlat=..&box=yes`), and a `geo:` URI on mobile.
- Core: `pelickan_core::geo::{Extent, map_link(provider)}`; the extent comes from CKAN's `spatial` field (GeoJSON) or the template's `fields.extent` mapping. CLI: `pelickan show <dataset> --map` prints the link.

## I. Watch, notifications and automations

Builds on [Watch and mirror](../features.md#watch-and-mirror). A **watch** is a saved scope (a collection, a search with filters, or a series) with a state; an **automation** is a rule attached to a watch.

**Watch.** `pelickan watch add <name> --query … --collection …` stores the scope in `watches.json` per site. A scan runs the scope's `DatasetQuery` sorted by modified date, newest first, stops at the first dataset seen on the last scan (delta scan), and records new and changed datasets and files in the watch's inbox. A scan is metadata only unless the watch says otherwise.

**Notify.** Per watch toggle **Notify** (default on). New matches raise: the New badge in the app and TUI (`Tab` All / New / Watching / Getting); a desktop or mobile notification, one per scan, saying "3 new files in *Annual reports*"; and an entry in Activity. Notifications never contain file contents. Mobile notifications need the background-check plugin (Phase 4); until then a scan runs when the app opens or from `pelickan sync` under cron.

**Auto-download.** Per watch toggle **Get new files** (default off). When on, new matches are planned with the watch's own selection (section A), destination (B) and conversion (C), then queued without asking again. The first run after turning it on shows the plan once (the "approve this rule" step). New hosts are still always asked, never auto-accepted, and a challenged portal falls to `needs_person` as today.

**Keep in sync.** Per watch toggle **Mirror**: also re-fetch files whose size or ETag changed, and report files removed upstream (never deleted locally unless `--prune`).

**Automations: simple rules, no scripting.** Each watch carries a short list of rules, each `when → do`, from a closed vocabulary:

| When | Do |
|---|---|
| `schedule: hourly / daily 07:00 / weekly mon 07:00` | scan |
| `new file matches <glob / ext / size>` | get, notify, or skip |
| `scan finds nothing for N runs` | notify once |
| `download fails N times` | pause the watch and notify |
| `get done` | convert (C), then run the "open folder" or no action |

No shell commands and no webhooks in v1 (a person can add `pelickan sync` to their own cron). Schedules run in the app's tray or background task, or under an OS scheduler for the terminal; every scheduled run writes an Activity entry. A recipe (task 10) and a watch share one `Selection { filter, to, convert }` struct.

CLI: `pelickan watch add|list|pause|resume|rm|run`, `pelickan sync [--scan-only] [name]`, `pelickan rules add <watch> "daily 07:00 → scan"`.

## J. Activity screen

One screen, **Activity**, for everything Pelickan is doing or has done, in TUI (`a`, also the status bar badge `↓ 3 · 2 new`) and app (a tab on desktop, a tab bar item on phones). It has four sections, all from the same stored tables, so a restart shows them:

| Section | Shows | Actions |
|---|---|---|
| **Now** | Running downloads with bytes, rate, ETA; scans in progress; conversions; background tasks | pause, cancel |
| **Queue** | Queued, `needs_person`, `blocked_host`, failed jobs, grouped by watch or by request | retry, retry all failed, skip, move up, clear finished, open the portal's check |
| **Watches** | Each watch: scope, last scan, next run, new items waiting, toggles (Notify, Get new files, Mirror), its rules | run now, pause, edit, open the inbox, remove |
| **History** | Finished runs, scheduled and manual: when, what, files and bytes, errors | open folder, re-run, copy command |

Rules: one line per job in the TUI, with the same colours as lists (accent for running, orange for warnings, red for failed); a header line summarises totals ("2 running · 41 queued · 3 failed · next scan 07:00"). Pause is per job, per watch, and global ("Pause all", remembered across restarts). Desktop and phone get a banner and an OS-level progress notification while a get runs in the background. No new tables beyond the queue (task B in the earlier spec): `runs` (watch, started, finished, counts, error) and `watches`.

### J2. The quiet indicator

People should always be able to tell what is happening under the hood without a screen of logs. Activity has a small, calm presence everywhere else.

- **TUI status bar** (right end, always shown): a braille spinner (the one the downloads overlay uses), a count and a thin bar, e.g. `⠹ 3 running · 12 queued ▰▰▰▱▱▱`. The bar is the whole queue's bytes done, or files done when sizes are unknown. Idle and empty: nothing is shown. Something needs a person: the text turns orange (`warn`) and reads `needs you · 4 waiting`. New watch results add `· 2 new`. Spinner and bar update at most 4 times a second; with `--no-color` or a non-TTY the spinner is replaced by a static `…`. `a` or a click on it opens Activity.
- **App header**: a small pill beside Downloads, same content (a ring instead of a spinner, the count, a hairline progress bar under it). Click or tap opens a popover with the three busiest items and "Open Activity". It sits still when idle (hidden) and never bounces, flashes or badges in red; failures use orange text, not red alerts.
- **Toasts**: at most one visible, bottom-left on desktop and above the tab bar on phones, three seconds, no sound. Written for people: "Got 61 files from Annual reports", "2 files failed · Retry". A burst is merged into one toast ("12 files done"); toasts never stack, and nothing a person has not caused or subscribed to (a watch they set) toasts at all. Each has one quiet action (Open, Retry, Undo). The TUI shows the same text on the status bar's left for three seconds.
- **Reduce motion** and screen readers: the spinner is replaced by a static glyph, and the pill has a polite live-region label ("3 downloads running, 12 queued"), announced only on change of state, not on progress.
- **Core**: one `ActivityBus` in `pelickan-core` (a `tokio::sync::watch` channel of `ActivitySummary { running, queued, needs_person, failed, new_items, bytes_done, bytes_total }`, plus a broadcast of `ActivityEvent` for toasts) fed by the queue, scans and conversions. The TUI, the app (as a Tauri event) and `pelickan status --json` read the same summary, so none computes its own.

## F. UX summary

**TUI.** `a` opens Activity ([section J](#j-activity-screen)); `w` watches the current search. `g` gets, as today. On a search result list, `G` opens the plan screen; there `n` edits name patterns, `e` the leave-out patterns, `t` the extensions, `d` the destination, `c` the conversion (task 8), `↵` starts. Name, leave-out and type edits recount in memory; a new destination walks the pages again (the paths change), and the old sheet comes back if that finds nothing. Each line shows live counts ("212 files → 61 after filters"). `v` opens the viewer for the current file; `m` prints and opens the map link. Same plan screen for CLI `--dry-run`.

**App.** The plan is a sheet with four sections (Which files, Where, What format, Summary) and a live file list under it, grouped by series. Chips for common types (Documents, Tables, Images, Maps), a text field for name patterns with a "matches 61 of 212" hint, a folder picker plus a destination pattern field with a preview of the first three paths. The viewer is a split pane on desktop and a full screen on phones; swiping pages through results.

Phone: the destination folder is the app's folder or Files/Downloads where the OS allows it; a pattern is advanced, hidden under "Folders".

## G. Core API sketch

```rust
// pelickan_core::filter  (task 1)
pub struct FileFilter { pub names: Vec<String>, pub exclude: Vec<String>, pub exts: Vec<String> }
impl FileFilter { pub fn matches(&self, saved_name: &str) -> bool; pub fn is_empty(&self) -> bool }
pub fn glob_match(pattern: &str, text: &str) -> bool; // * and ?, case-insensitive

// pelickan_core::paths  (task 2)
pub fn override_path(layout: &str, default_root: &Path, ctx: &Context) -> Result<PathBuf, LayoutError>;

// later
pub struct ViewCursor { /* query, page, window */ }
pub trait Viewer { fn kinds(&self) -> &[Kind]; fn open(&self, src: Source) -> Result<Page>; }
pub mod geo { pub struct Extent {..} pub fn map_link(e: &Extent, p: MapProvider) -> Url; }
pub enum Convert { CsvToJsonl, XlsxToCsv, ShpToGeoJson, PdfToText }
```

## H. Ordered tasks

Model and effort follow [working rules](../HANDOVER.md): Sonnet by default, Haiku for mechanical edits, Opus only for hard design.

| # | Task (one PR each) | Model / effort |
|---|---|---|
| 1 | **Filename and type filters**: `filter.rs`, `--name`, `--exclude`, `--ext`, plan shows counts. *Built with this spec.* | Sonnet, low |
| 2 | **Destination template**: `file.stem`, `file.ext`, `resource.format`; `--to`; collision suffix. *Built with this spec.* | Sonnet, medium |
| 3 | TUI plan sheet with the same filters and destination. *Built (`b` on a search).* | Sonnet, medium |
| 4 | `geo.rs`: extent from `spatial`, map links, `show --map`; TUI `m` | Haiku, low |
| 5 | Viewer trait; table viewer (CSV/TSV) in TUI and a `pelickan preview` command | Sonnet, medium |
| 6 | More placeholders and filters (`dataset.title`, `dataset.year`, `resource.index`, `lower`, `upper`); `--latest`, `--max-size` | Sonnet, low |
| 7 | `ViewCursor` and the file-level view with series grouping (TUI first) | Sonnet, high |
| 8 | Conversions: CSV→JSONL, XLSX→CSV, then shapefile→GeoJSON | Sonnet, medium each |
| 9 | App: plan sheet, viewers (PDF, image, grid, MapLibre) after the Phase 1 prototypes | Opus, high for the viewer prototype; Sonnet after |
| 10 | Saved recipes: name, filters, destination, conversion in `recipes.json`; `pelickan get --recipe NAME` | Sonnet, low |
| 11 | *First slice built:* TUI Activity overlay (`t`) over the stored queue with pause, cancel, retry and grouped sections; pause is per session (a restart resumes paused files), cancel removes the stored row. Remaining: `ActivityBus` and the status-bar indicator and toasts in the TUI, then the Activity screen in the TUI over the stored queue (Now, Queue, retry/pause/cancel, header totals), after the TUI-queue thread lands | Sonnet, medium |
| 12 | Watches: `watches.json`, `runs` table, `pelickan watch`, delta scan, New badge, `sync --scan-only` | Sonnet, high |
| 13 | Watch toggles and rules: Notify, Get new files (plan approval once), Mirror; schedule rules; desktop notifications | Sonnet, medium |
| 14 | App header pill, popover, toasts, Activity tab, notifications on mobile, background scheduling (needs the Phase 4 plugin) | Sonnet, high |

## Not decided

- PDF engine: PDF.js versus pdfium (size, mobile webview cost); settled by the Phase 1 prototype.
- Whether recipes may live in site templates. Today they stay local; a template with a recipe is a data risk to review.
- Whether schedules need a dedicated background service in the terminal build, or stay OS cron plus `pelickan sync`.
- Google Maps terms for links: plain links only, no embedding, no Maps API key.
