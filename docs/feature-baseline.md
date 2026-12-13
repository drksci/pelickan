# Feature baseline

Pelickan has to do everything its two predecessors did: [gsq-sync](https://github.com/drksci/gsq-sync), a Python terminal app, and geobambi, its TypeScript successor (now deprecated). Nothing on this list may be dropped silently. "Kept" means the same behaviour in the desktop app, the CLI or both; anything changed says how.

## From geobambi

| # | Capability | In Pelickan |
|---|---|---|
| 1 | Splash with animated Eureka flag, quote, 5 s auto-advance, skip with `Space`/`↵`, quit with `q` | Kept in the TUI shell. GUI shows the template's tagline on the site home while cached data loads; no forced wait |
| 2 | Random message of the day | `branding.motd` in the template; shown in the site home footer |
| 3 | Collections from a CKAN facet, with counts | Site home; `collections` in the template (also organisations, groups, tags) |
| 4 | Catalogue columns: new count, packages, remote size, local size, updated, status | Site home columns, same set |
| 5 | Live filter of collections (`/`), `Esc` clears | Search box on site home filters collections as you type and offers "search all datasets" |
| 6 | Sort by recent / count / name (`1/2/3`) | Sort menu, same keys |
| 7 | Filter tabs All / New / Watching / Getting (`Tab`) | Same tabs, same key |
| 8 | Row mode none / get / watch, persisted; watch with `Space` | Watch and Get buttons per collection; stored per site |
| 9 | Get-collection confirmation modal | Preflight dialog ([Screens](product.md#screens)). Changed: it now starts the download; in geobambi the flag is set but no worker reads it |
| 10 | Watched and get rows pinned; new and updated rows first; new-record count from count delta | Kept. New/changed also computed per dataset from `metadata_modified` (row 63) |
| 11 | Refresh all (`r`), refresh one collection (`R`) | Kept, same keys, plus a button |
| 12 | Auto-refresh every 15 min; sync on boot; once-a-day index marker | Kept; interval is a user setting, template suggests a default. Also runs with the window closed if "keep in sync" is on (tray) |
| 13 | Per-collection status and progress, activity line, last sync time | Status column and footer |
| 14 | One refresh at a time per target (singleton locks) | Kept in core |
| 15 | Drill into a collection; page through all packages (50 per page, newest first); sum remote size | Dataset list. First page shows at once, the rest index in the background |
| 16 | Package table: ID, title, format badges, file count, updated, status pill | Dataset list rows; columns from template |
| 17 | Package search (`/`) on title, name, notes | Search box in a collection: server search online, local index offline |
| 18 | Full-text index (SQLite FTS5) for package search in the CLI | Offline index ([Offline, cache, index](architecture.md#offline-cache-index)). Changed: indexes every cached dataset, where geobambi's FTS path only returns downloaded ones |
| 19 | Detail rail with Info and Files tabs: name, ID, updated, file count, status, files with size and local tick | Dataset page |
| 20 | Filter files by format (`0`–`3`), with counts | Format chips on the dataset page, same keys; also a site-wide File type filter |
| 21 | Get whole package (`g`) | "Get all" / `g` |
| 22 | Get selected file (`Space` on packages) | "Get" on a file. Changed key: `Space` ticks files, `g` gets the ticked ones |
| 23 | ZIP contents listed as nested files; preview one file inside an archive | Kept; expandable rows. Uses range requests to read the ZIP index without fetching the whole archive where the host allows |
| 24 | Preview runs as tracked jobs: fetch, convert, outline | Kept; shown under Downloads as "Previewing" |
| 25 | Markdown preview | Rendered Markdown |
| 26 | PDF text extraction | Real pages in the GUI; text extraction kept for CLI/TUI and for search-in-document |
| 27 | DOCX preview | Kept (mammoth → sanitised HTML in GUI, text in CLI) |
| 28 | CSV / TSV / JSON / XLSX as a table | Scrollable grid, all sheets selectable (geobambi shows the first sheet only). DataStore-backed tables page from the API |
| 29 | Images as ASCII art | Actual image in GUI; ASCII kept in CLI/TUI |
| 30 | TIFF / GeoTIFF preview | Rendered raster; if georeferenced, drawn on the map with its bounds |
| 31 | Shapefile inside a ZIP: geometry summary and attribute table | Features on the map plus attribute table; text summary kept in CLI/TUI |
| 32 | GeoJSON: geometry types, feature count, bounds, attribute table | Same, plus map |
| 33 | LAS well-log: header, curves, first rows | Header and data table, plus curve plot; chosen by `files.formats` so a LiDAR `.las` elsewhere is not misread |
| 34 | Archive listing preview | Tree view |
| 35 | Plain text / XML with word wrap | Kept |
| 36 | "Can't preview this" card for HTML and PPTX | Kept, with "Get" and "Open in default app" |
| 37 | Hex dump fallback for unknown formats | Kept |
| 38 | Format detection by MIME type, then extension | Kept, plus template `files.formats` aliases |
| 39 | Outline panel from headings; page count and current page; `n`/`p` page; scroll; line numbers | Outline rail, clickable; same keys |
| 40 | Fullscreen preview (`Tab`) | "Full" button; `Tab` in preview |
| 41 | Image zoom 1–4× (`[` `]`) and pan | Kept; also pinch and scroll zoom |
| 42 | Table versus document presentation | Kept (previewer kind) |
| 43 | Preview cache: 20 in memory, 100 on disk, keyed by content hash | Kept; size cap in settings |
| 44 | Preview never crashes the app | Kept; previewers run in a worker with caps |
| 45 | Get the file being previewed (`g`) | Kept |
| 46 | Tasks overlay (`t`, or `q` off the splash) with jobs grouped by kind and nested | Downloads panel, `t` |
| 47 | Pause/resume (`Space`), cancel (`x`), retry (`r`) | Kept, same keys, plus buttons |
| 48 | Progress, rate, ETA, 60 s throughput sparkline, last/avg/peak, session totals | Kept |
| 49 | Streaming download to `.part`, HTTP Range resume, 3 tries with backoff on 5xx | Kept in core |
| 50 | Local size tracking, reconciled with disk at start; "got" marks | Kept |
| 51 | Download folder override (`GEOBAMBI_DOWNLOAD_DIR`, `--dir`) | Folder picker per site; `--dir` and `PELICKAN_DOWNLOAD_DIR` |
| 52 | Help overlay (`?`) | Kept; generated from the real key map so it cannot drift |
| 53 | Key hints in the footer per view | Kept |
| 54 | Starts from the local cache; works while refresh runs | Kept |
| 55 | Mouse: click to select, activate a row | Everything is clickable |
| 56 | Dark theme (lavender accent) and voice strings | Light and dark themes; voice strings move to `branding` (the open question on voice in the [roadmap](roadmap.md#open-questions)) |
| 57 | CLI: `list [--followed]`, `search`, `packages [--search]`, `status`, `sync`/`refresh [--collection]`, `get`/`download [--dir]`, `preview <url>`, `watch` | Section 1.6; same names |
| 58 | Browser user agent on API calls; direct S3 download URL | Changed: no browser user agent. geobambi needed one only because it calls `/api/action/`; GSQ's documented `/api/3/action/` accepts any client. `files.downloadUrl` kept as an option |
| 59 | Runs over SSH / in a terminal | TUI shell kept on the shared core (Phase 5; the open question on a TUI in the [roadmap](roadmap.md#open-questions)) |

Three behaviours were advertised in geobambi but never wired up: "get collection" sets a flag that nothing acts on (row 9); the preview footer offers `o outline` with no key bound; the catalogue header says "auto-refresh 180s" while the scheduler runs every 15 minutes. Pelickan implements the intent in each case.

## Extra in gsq-sync

| # | Capability | In Pelickan |
|---|---|---|
| 60 | First-run setup: choose the sync folder | Step 2 of first launch |
| 61 | Mirror a whole report type | "Get collection" + "Keep in sync" |
| 62 | Preflight: reports, files, size, ETA, free-disk check, target override | Preflight dialog |
| 63 | Delta sync: scan only what changed since the last scan; re-fetch only changed files (size + ETag) | Kept in core |
| 64 | ETag verification after download; SHA-256 recorded | Kept |
| 65 | `.meta.json` sidecar per file | Optional "write sidecar files" setting; the same data is always in the database |
| 66 | BibTeX file per report | "Cite" on the dataset page (copy or save); optional sidecar on sync; format from template `citation` |
| 67 | `index.xlsx` with Reports, Files and Retrieval Log sheets | "Export index" (XLSX or CSV), and automatic on sync if enabled |
| 68 | Folder layout `{type}/{report-id}/…`; filename sanitising, Windows long paths, case collisions | `files.layout`; `fsutil` rules ported |
| 69 | Search all reports on the server (`?`), debounced; switch to local-only (`Ctrl+L`) | Global search; "Search this computer only" toggle, same key |
| 70 | Sync filters: min/max size, filename contains, dataset IDs, state | Preflight options, saved per collection |
| 71 | Concurrency (8) and scan-interval settings | Settings, capped by the app-wide ceiling |
| 72 | Sound effects, mutable | Off by default; optional "sounds" setting. Changed: OS notification on finished gets and new items replaces most of them |
| 73 | Self-update from GitHub Releases | Built-in updater |
| 74 | Native window wrapping the TUI | Superseded by the real GUI |
| 75 | Lifetime and per-type stats | "About this site" panel; `pelickan status` |
| 76 | Rotating debug log | Kept; "Open log" in Help |
| 77 | `--headless-scan`, `--sync-root`, `--reset-config`, `--mute`, `--version` | `pelickan sync --scan-only`, `--dir`, `pelickan reset`, setting, `--version` |
| 78 | Sort cycle in a collection: updated / remote size / ready / title | Sort menu in the dataset list |
| 79 | Report types changed in the last 7 days | Drives the "New" tab without a full scan |
| 80 | Fall back to CKAN groups when the facet is empty | `collections.fallback`, and the default for bare URLs |
| 81 | Retrieval (scan) log | "History" tab in Downloads; in the index export |
| 82 | Config in the OS app-data folder; corrupt config moved aside | Kept |
| 83 | PDF preview via external `pdftotext` | Dropped on purpose: no external binary is needed (row 26) |
