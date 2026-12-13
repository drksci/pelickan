# Spec: smart bulk downloads and built-in viewers

Status: agreed direction, 13 December 2026. Builds on [releases, queue, series](releases-queue-series.md). Eight small tasks, in order; the first two are built with this spec.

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
- A trailing `/` means "append `{file.name}`". A pattern without any `file.*` placeholder gets `{file.name}` appended too, so two files cannot collide on one name.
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

## F. UX summary

**TUI.** `g` gets, as today. On a search result list, `G` opens the plan screen; there `n` edits name patterns, `t` the extensions, `d` the destination, `c` the conversion, `↵` starts. Each line shows live counts ("212 files → 61 after filters"). `v` opens the viewer for the current file; `m` prints and opens the map link. Same plan screen for CLI `--dry-run`.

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
| 3 | TUI plan screen with the same filters and destination (waits for the `G` thread) | Sonnet, medium |
| 4 | `geo.rs`: extent from `spatial`, map links, `show --map`; TUI `m` | Haiku, low |
| 5 | Viewer trait; table viewer (CSV/TSV) in TUI and a `pelickan preview` command | Sonnet, medium |
| 6 | More placeholders and filters (`dataset.title`, `dataset.year`, `resource.index`, `lower`, `upper`); `--latest`, `--max-size` | Sonnet, low |
| 7 | `ViewCursor` and the file-level view with series grouping (TUI first) | Sonnet, high |
| 8 | Conversions: CSV→JSONL, XLSX→CSV, then shapefile→GeoJSON | Sonnet, medium each |
| 9 | App: plan sheet, viewers (PDF, image, grid, MapLibre) after the Phase 1 prototypes | Opus, high for the viewer prototype; Sonnet after |
| 10 | Saved recipes: name, filters, destination, conversion in `recipes.json`; `pelickan get --recipe NAME` | Sonnet, low |

## Not decided

- PDF engine: PDF.js versus pdfium (size, mobile webview cost); settled by the Phase 1 prototype.
- Whether recipes may live in site templates. Today they stay local; a template with a recipe is a data risk to review.
- Google Maps terms for links: plain links only, no embedding, no Maps API key.
