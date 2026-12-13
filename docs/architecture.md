# Architecture

## Stack

A TypeScript core running on Bun, with three thin shells: **Electrobun** desktop app, CLI, and the existing Rezi TUI.

```
┌──────────────┐  ┌───────┐  ┌───────┐
│ Desktop UI   │  │  CLI  │  │  TUI  │    shells: no I/O of their own
│ (webview)    │  │       │  │ (Rezi)│
└──────┬───────┘  └───┬───┘  └───┬───┘
  typed RPC           │ direct   │ direct
┌──────┴──────────────┴──────────┴──────────────────────────────────┐
│ core (Bun)                                                        │
│  templates  │ ckan client │ domain (reducer, selectors)           │
│  sync: refresh, scheduler, download, pipeline                     │
│  cache: SQLite + FTS5 per site      preview: parsers → model      │
└───────────────────────────────────────────────────────────────────┘
```

**Why Electrobun over Tauri 2 (the nearest alternative).** geobambi's core is already TypeScript on Bun and uses `bun:sqlite`. Electrobun's main process is Bun, so the sync, cache, archive and preview modules run in the desktop app unchanged, and the CLI and TUI import the same modules. Tauri would mean either porting sync and cache to Rust or shipping the Bun core as a sidecar process next to a Rust shell: two runtimes and an extra IPC layer to end up in the same place. geobambi's own spec already names Electrobun. Electrobun's documented targets are macOS 14+, Windows and Linux, x64 and arm64, using the system webview with optional bundled Chromium.

What Tauri has that Electrobun does not is a mobile target. If phones matter (the open question on platforms in the [roadmap](roadmap.md#open-questions)), the fallback is Tauri with the core as a sidecar on desktop. The typed RPC boundary between UI and core is what keeps that door open: the UI does not know which shell hosts it.

UI layer in the webview: React with a virtualised table. This is a light preference; nothing else in the design depends on it.

## Code carried over from geobambi

| Module | Carries over | Change |
|---|---|---|
| `src/domain/` (reducer, selectors, types) | Yes | Add site and template to state; generalise names (`reportTypeUri` → collection key); add facet and query state |
| `src/api/ckan-client.ts` | Structure | Constructor takes a template; queries built from it; adds search with facets, organisation/group lists, DataStore, schema probe |
| `src/api/gsq.ts` | Becomes data | Constants move into the built-in GSQ template; the transforms become generic mappers |
| `src/cache/` | Yes | One database per site in the OS app-data folder (gsq-sync's approach) in place of `~/.geobambi`; adds resources, files, watches, jobs and scan-log tables from gsq-sync's `store.py` |
| `src/sync/` | Yes | Download worker gains ETag/size delta and hashing from gsq-sync; jobs persist across restarts (they are in memory today); per-host concurrency |
| `src/archive/` | Yes | Range-request reader for ZIP indexes |
| `src/preview/` parsers | Yes | Each previewer returns a structured model (document, table, image, features, log, tree, text, hex). The current `string[]` terminal rendering becomes the text renderer for that model, used by the CLI and TUI |
| `src/cli/` | Yes | `--site`, `--json`, new commands |
| `src/tui/` | Yes, later | Re-pointed at the generalised core |
| Tests and preview fixtures | Yes | The GSQ fixtures become the regression suite for the template engine |

From gsq-sync, the logic is ported (delta sync, preflight, manifest writers, filename rules, updater flow), not the Python.

## Network

All HTTP goes through the core, never the webview. That removes CORS from the picture on desktop ([CKAN compatibility](ckan-compatibility.md)), lets the host allowlist be enforced in one place, and keeps tokens out of page context. One client per site applies the template's user agent, page size and concurrency, plus app-wide ceilings, retry with backoff, and `Retry-After` on 429 or 503.

## Offline, cache, index

- **Cache as you go.** Every dataset and collection the user sees is stored (raw JSON plus extracted columns). The app opens on cached data and refreshes in place, as geobambi does.
- **Index on request.** "Make this collection available offline" pages through the whole collection and indexes it. Watching a collection implies it. Incremental scans ask only for `metadata_modified` since the last scan (gsq-sync's method), so a re-scan of a large collection is a few requests.
- **Search.** Online: server-side `package_search` with facets, so results cover the whole site. Offline or `--local`: SQLite FTS5 over title, name, description, tags and the template's `searchFields`, with a banner saying how much of the site is indexed locally ("searching 8,412 of 104,806").
- **Deletions.** A full ID sweep on a slow schedule marks datasets that vanished upstream as "withdrawn"; local files are never deleted automatically.
- **Storage.** Database, preview cache and index live in the OS app-data folder. Downloaded files live in the folder the user chose. Settings show the size of each with a "clear" button for the caches.

## Large downloads

Stream to `.part`, resume with Range when the host supports it, verify size and ETag, record SHA-256, retry with backoff: geobambi's worker plus gsq-sync's checks. Additions: the queue is stored in SQLite so it survives quit and crash; a preflight with a free-space check before anything over a threshold (default 1 GiB or 100 files); per-host concurrency (default 4); optional speed limit; remaining-space check during long syncs, pausing the queue before the disk fills.

Previews do not need whole files. geobambi fetches the entire resource into memory to preview it, and the entire ZIP to list it. Pelickan fetches ranges where it can (ZIP central directory, PDF page ranges, the first N MiB of a CSV), caps a preview fetch at 25 MiB unless the user says to continue, and for DataStore resources pages rows from `datastore_search` without downloading anything.

## Map and spatial preview

MapLibre GL JS in the webview, with a small bundled world basemap so the map works offline; online tiles are optional (the open question on basemaps in the [roadmap](roadmap.md#open-questions)).

- **Dataset footprint** on the dataset page, when a dataset has geometry. The template's `spatial.geometryField` names the field; bare-URL sites use `spatial` if present.
- **Results on a map.** The List/Map switch plots footprints for the current results.
- **Filter by area.** Draw a box. If the site supports spatial search the box goes to the server; otherwise it filters the locally indexed footprints and says so.
- **File preview.** GeoJSON and shapefile features draw on the map with the attribute table beneath (reprojected from the `.prj` when not WGS84). GeoTIFF draws as a raster at its bounds. Large files show a sampled subset with a count.
- **CLI and TUI** keep geobambi's text summary: geometry types, feature count, bounds, first rows.

geobambi's spatial spec deferred map rendering to avoid binary bloat in a terminal app. A webview has a renderer already, so that reason no longer applies. KML, WKT and point clouds stay on the later list, as in that spec.
