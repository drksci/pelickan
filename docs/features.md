# Features

Every feature Pelickan is specified to have, and where it lives. "App" means the desktop and mobile app; where phone and desktop differ, both are given. "Terminal" means the TUI and CLI. Keys apply on desktop, in the TUI, and on a tablet with a keyboard; the phone equivalents are in [Phone and tablet](product.md#phone-and-tablet).

## Sites and start-up

| Feature | Where |
|---|---|
| Site picker: featured templates, search, or paste any portal address | App first launch and `Cmd/Ctrl+O`; `pelickan sites` |
| First-run choice of download folder | Desktop and terminal; fixed Pelickan folder on mobile |
| Starts from the local cache and stays usable while a refresh runs | All |
| Template tagline shown on the site home while cached data loads, with no forced wait | App |
| Splash with animated flag and quote, 5 s auto-advance, skip with `Space`/`↵`, quit with `q` | TUI |
| Random message of the day from `branding.motd` | Site home footer; TUI splash |
| Light and dark themes; accent colour and voice strings from the template's `branding` | App; TUI uses the accent |
| Help overlay (`?`), generated from the real key map so it cannot drift | App, TUI |
| Key hints in the footer for the current view | Desktop, TUI |
| Everything reachable by click or tap | App; TUI supports mouse selection where the terminal reports it |
| Command palette (`Cmd/Ctrl+K`) | Desktop |
| **Continue** strip on the site home: last dataset, unfinished gets, new items in watched searches | App, TUI |
| **Start here** strip: featured searches from the template's `starters`, with built-in ones when it has none | Site home |
| Open a pasted or shared portal link in the app, using the template's `links` | App, `pelickan open <url>` |

## Collections

| Feature | Where |
|---|---|
| Collections from a CKAN facet, organisations, groups or tags, with counts | Site home; `collections` in the template; `pelickan list` |
| Fall back to CKAN groups when the facet is empty | `collections.fallback`; the default for bare URLs |
| Columns: new count, datasets, online size, size on disk, updated, status | Site home (two-line rows on a phone) |
| Filter collections as the user types (`/`), `Esc` clears, with an offer to search all datasets | Search box on the site home |
| Sort by recent, count or name (`1/2/3`) | Sort menu |
| Tabs All / New / Watching / Getting (`Tab`) | Site home |
| Watch (`Space`) and Get (`g`) per collection, stored per site | Site home; swipe or long-press on a phone; `pelickan watch`, `pelickan get` |
| Watched and getting collections pinned; new and updated ones listed first | Site home |
| New count from the change in dataset count, and per dataset from `metadata_modified` | Core |
| Collections changed in the last 7 days drive the New tab without a full scan | Core |
| Refresh all (`r`), refresh one collection (`R`); pull to refresh on a phone | App, TUI; `pelickan sync` |
| Automatic refresh on start and on an interval (user setting; the template suggests a default, 15 minutes for GSQ) | Desktop and TUI while running; on mobile when the OS allows ([Background work on mobile](product.md#background-work-on-mobile)) |
| Refresh with the window closed when "keep in sync" is on | Desktop tray; `pelickan sync` under a scheduler |
| Status and progress per collection, activity line, time of last check | Status column and footer |
| One refresh at a time per target | Core |
| Lifetime and per-collection statistics | "About this site" panel; `pelickan status` |

## Datasets and search

| Feature | Where |
|---|---|
| Open a collection and page through all its datasets, newest first; first page shows at once and the rest index in the background; online size summed | Dataset list; `pelickan packages` |
| Rows: ID, title, format badges, file count, updated, status; columns from the template | Dataset list |
| Sort by updated, online size, ready on disk, or title | Sort menu |
| Search inside a collection (`/`) on title, name and description | Server search online, local index offline |
| Search the whole site on the server, debounced | Search box on the site home; `pelickan search` |
| Smart box: portal links, identifiers (`identifiers`), DOIs, then words, with the interpretation shown as a chip; type-ahead from `search.suggest` and recent searches | Search box; `pelickan open` |
| Save a search and **Watch this search**: new matches raise the New badge and a notification | Search results; `pelickan watch --search` |
| Save an area and watch it | Map filter |
| Basket: tick datasets across lists and searches within one site, then one preflight | App, TUI |
| Series view (`starters.series`): oldest first, grouped, **Get series**, **Keep in sync** | Collections and starters |
| Thumbnails in lists (first PDF page, footprint) where the preview cache has them | App |
| Licence column and filter | Dataset list |
| "Search this device only" (`Ctrl+L`) | Toggle beside the search box; `--local` |
| Filters with counts (file type, date range, template-defined facets) | Left rail on desktop, bottom sheet on a phone, pane in the TUI |
| Filter by area drawn on a map | App |
| Full-text offline index (SQLite FTS5) over every cached dataset | Core ([Offline, cache, index](architecture.md#offline-cache-index)) |
| Dataset page: name, ID, updated, licence, description, fields, files with size and "got" marks, footprint | Dataset page (tabs on a phone); `pelickan show` |
| Filter files by format with counts (`0`–`3`) | Format chips on the dataset page |
| Cite a dataset: copy or save BibTeX, RIS, CSL JSON or a plain source line, formats from the template's `citation.formats` | Dataset page; `pelickan cite` |
| **Copy source line** (title, publisher, date, licence, link) in one action | Dataset page, preview |
| **Copy as code**: Python, R or `curl` that fetches the file or DataStore query; **Copy as command**: the `pelickan` command for the current view | Dataset page, lists |

## Preview

| Feature | Where |
|---|---|
| Format detection by MIME type, then extension, then the template's `files.formats` aliases | Core |
| PDF | Rendered pages in the app; extracted text in the terminal and for search within the document |
| Markdown | Rendered in the app; text in the terminal |
| DOCX | Sanitised HTML in the app; text in the terminal |
| CSV, TSV, JSON, XLSX as a table, all sheets selectable; DataStore tables paged from the API | Grid in the app; text table in the terminal |
| Images, with zoom 1–4× (`[` `]`), pan, pinch and scroll zoom | App; ASCII rendering in the terminal |
| TIFF and GeoTIFF; georeferenced rasters drawn on the map at their bounds | App; summary in the terminal |
| Shapefile inside a ZIP, and GeoJSON: features on the map with an attribute table | App; geometry types, feature count, bounds and first rows in the terminal |
| LAS well log: header, curves, data table, curve plot; chosen through `files.formats` so a LiDAR `.las` on another portal is not misread | App; header, curves and first rows in the terminal |
| ZIP contents listed as nested files, with preview of one file inside an archive; the index is read by range request where the host allows | Expandable rows and tree view |
| Plain text and XML with word wrap | All |
| Hex dump for unknown formats | All |
| "Can't preview this" card for HTML and PPTX, with Get and "Open in default app" | All |
| Outline from headings, clickable; page count and current page; `n`/`p` page; line numbers | Outline rail on desktop, sheet on a phone, pane in the TUI |
| Full-screen preview (`Tab`) | App, TUI |
| Table and document presentations chosen by previewer kind | All |
| Preview runs as tracked jobs (fetch, convert, outline) | Listed under Downloads as "Previewing" |
| Preview cache keyed by content hash: 20 in memory, 100 on disk by default, cap in Settings | Core |
| A failing previewer never takes the app down | Previewers run off the UI thread with size and time caps |
| Get the file being previewed (`g`) | All |
| `pelickan preview <file>` | CLI |

## Getting files

| Feature | Where |
|---|---|
| Get one file, ticked files (`Space` ticks, `g` gets), a whole dataset, or a whole collection | App, TUI; `pelickan get` |
| Get a series: every dataset in a search or collection in one go, with a dry-run plan, a stored queue that resumes, and `--formats` to take only PDFs | Dataset list and search results; `pelickan get --query <text> --formats pdf`, `pelickan queue run` |
| Choose files by name pattern, extension and type, and where they go by a pattern (`--name`, `--exclude`, `--ext`, `--to`); later also what format (conversion) | Plan screen; `pelickan get` ([spec](specs/smart-bulk-and-viewers.md)) |
| Infinite-scrolling view of all results, with built-in viewers for documents, images, tables and maps, and open-in-map links | Planned: Phase 2 ([spec](specs/smart-bulk-and-viewers.md)) |
| **Get** on a dataset fetches its primary files (`files.primary`), pre-ticked; **Get all** fetches everything; named presets from `files.presets` | Dataset page |
| Noise files collapsed under "Other files" (`files.hide`) | Dataset page |
| Small gets start at once with an Undo toast; large ones go through the preflight | All |
| Last folder and last preflight filters remembered per site and collection | All |
| Preflight before a large get: datasets, files, size, time estimate, free-space check, target folder | Dialog on desktop, sheet on a phone, prompt in the terminal |
| Preflight filters, saved per collection: minimum and maximum size, filename contains, file types, dataset IDs, state | Preflight |
| Streaming download to `.part`, HTTP Range resume, 3 tries with backoff on 5xx | Core |
| ETag and size verification after download; SHA-256 recorded | Core |
| Download queue stored on disk, surviving quit, crash and OS suspension | Core |
| Downloads panel (`t`): jobs grouped by kind and nested | App, TUI |
| Pause and resume (`Space`), cancel (`x`), retry (`r`) | Downloads panel |
| Progress, rate, time left, 60 s throughput sparkline, last, average and peak rate, session totals | Downloads panel |
| History of scans and retrievals | "History" tab in Downloads; included in the index export |
| Size on disk tracked and reconciled with the folder at start; "got" marks | Core |
| Download folder: picker per site on desktop; `--dir` and `PELICKAN_DOWNLOAD_DIR` in the terminal | Desktop, terminal |
| Folder layout from `files.layout` (GSQ: `{collection}/{dataset-id}/…`); filename sanitising, Windows long paths, case collisions | Core |
| Direct download URL rewrite (`files.downloadUrl`) | Template |
| Link resolution hop by hop against the site's hosts; "View on portal" for files the API refuses | Core |
| Portal person check: clear it once in a visible window, then gets continue in the background until the session expires (`files.session`) | App; terminal reuses the app's session or `pelickan session set` |
| Per-host concurrency and scan interval settings, capped by app-wide ceilings | Settings |
| Wi-Fi only, and continuation when the app leaves the screen | Mobile ([Background work on mobile](product.md#background-work-on-mobile)) |

## Library: full-text search of what you got

Everything downloaded becomes a searchable library, so a series of scanned reports can be searched like a newspaper archive ([Use cases](use-cases.md#compile-a-historic-record-from-a-report-series)).

| Feature | Where |
|---|---|
| Text extracted from every downloaded PDF, DOCX, TXT and table into the local library index (SQLite FTS5), in the background | Core |
| OCR on the device for scans with no usable text layer (PDF and TIFF), page by page, resumable, with per-page confidence; nothing is uploaded | Core; `pelickan text` |
| Search every page of every file at once, with snippets, filters by collection, dataset, year and file type, and a click through to that page | Library view; `pelickan find <words>` |
| Re-OCR a file or a whole series with another language or engine setting | Library view; `pelickan text --redo` |
| Export hits or the whole library index as CSV | Library view; `pelickan find --csv` |
| Ask across the library: answers with a page citation for every figure, tables of values pulled from many documents | Ask, when a provider is connected ([Ask](#ask-optional)) |

## Watch and mirror

| Feature | Where |
|---|---|
| Watch a collection and be told about new and changed datasets | App, TUI; `pelickan watch` |
| "Keep in sync": mirror a whole collection to the download folder | Preflight option; `pelickan sync` |
| Delta sync: scan only what changed since the last scan; re-fetch only files whose size or ETag changed | Core |
| Datasets that vanish upstream marked "withdrawn"; local files never deleted automatically | Core |
| OS notification for finished gets and new items | Desktop and mobile ([Notifications](product.md#notifications)) |
| Optional sound effects, off by default | Setting |
| `.meta.json` sidecar per file | Optional setting; the same data is always in the database |
| BibTeX file per dataset on sync | Optional setting |
| Index export with Datasets, Files and Retrieval Log sheets (XLSX or CSV) | "Export index"; automatic on sync if enabled |
| Per-watch toggles: Notify, Get new files (with the watch's own file selection, destination and conversion), Mirror; simple schedule and rule automations | Watch settings; `pelickan watch`, `pelickan rules` ([spec](specs/smart-bulk-and-viewers.md#i-watch-notifications-and-automations)) |
| A quiet always-visible activity indicator (spinner, count, thin bar) that opens Activity, and brief toasts on completion or failure | TUI status bar, app header pill ([spec](specs/smart-bulk-and-viewers.md#j2-the-quiet-indicator)) |
| **Activity** screen: running and queued downloads, scans, scheduled runs, watches and history, with pause, retry and cancel | App tab, TUI `a` ([spec](specs/smart-bulk-and-viewers.md#j-activity-screen)) |
| Scan without fetching | `pelickan sync --scan-only` |

## Templates

| Feature | Where |
|---|---|
| Any CKAN portal from its bare URL, through a generated default template | All |
| Install from the directory, a file or a URL, with a consent screen for unlisted templates | App; `pelickan template install` |
| Template editor with live preview and linter | Desktop; `pelickan template init`, `lint` |
| Sources directory in this repository: one folder per CKAN source with its template and observed notes | `templates/` ([Site templates](templates.md#publishing-discovery-versioning-updates)) |
| Updates, with approval for changes to hosts and download URLs | All |

Detail in [Site templates](templates.md).

## Ask (optional)

| Feature | Where |
|---|---|
| Connect a provider: OpenRouter sign-in, API key for Anthropic, OpenAI or Google, a local model, or any OpenAI-compatible endpoint | App; `pelickan ai connect` |
| Plain-language question turned into a search with visible, editable filters | Ask panel; `pelickan ask` |
| Shortlist of datasets with reasons | Ask |
| Summaries and comparisons of files and tables with page and row citations that open the preview | Ask |
| Field explanations | Ask |
| One question followed across several datasets, answered as a table | Ask |
| Questions over downloaded files in the [library](#library-full-text-search-of-what-you-got), with page citations | Ask; `pelickan ask --library` |
| Proposed download set, handed to the normal preflight for confirmation | Ask |
| "What gets sent", per-site setting, token and cost display, spending limit | Ask; Settings |

Detail in [Ask](product.md#ask-optional-ai-assistance).

## App housekeeping

| Feature | Where |
|---|---|
| Updates | Built-in updater on desktop; stores on mobile; `pelickan update` |
| Config, database and caches in the OS app-data folder; a corrupt config is moved aside and a fresh one started | Core |
| Rotating debug log | "Open log" in Help |
| Storage panel with sizes and clear buttons for caches | Settings |
| `pelickan reset`, `--version`, `--json`, `--site`, `--dir` | CLI |
| Use over SSH | TUI and CLI |
| Optional API token per site, kept in the OS keychain | Settings (Phase 6) |
