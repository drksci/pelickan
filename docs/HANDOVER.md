# Handover

For whoever picks up Pelickan next, human or agent. Read this first, then [docs/README](README.md). Written 13 December 2026.

## State in one paragraph

Pelickan has its first code. This repository (`drksci/pelickan`, public, MIT) holds the complete design and, since 13 December 2026, the Rust core: `crates/pelickan-core` with the template engine (`schema/template.v1.json`, closed placeholders and filters, semantic lint), the CKAN client (`/api/3/action/` or the template's path, honest user agent, paging, facets, retry on 429/503 and dropped connections), the bare-URL probe, the generic file fetch promoted from `prototypes/fetch` (hop-by-hop resolve against `hosts`, challenge reported and never passed, session cookie only to `hosts.api`, Range resume, re-resolve on expiry), safe `files.layout` paths, a JSON site store and portal-session store, and the sources directory `templates/` with GSQ and data.gov.au. The stack is decided: a Rust core, a Tauri 2 app for Android, iOS, Windows, macOS and Linux, and one Ratatui terminal executable. The terminal executable (`crates/pelickan-cli`) is built on it: a clap CLI and a Ratatui TUI styled after Charm's Bubble Tea ([Terminal](cli.md)). GSQ downloads from a home connection need no session; from a challenged address a person clears the check once and the core reuses the session ([File fetch](architecture.md#file-fetch)), which is still not proven on GSQ.

## Desktop app and installers (14 December 2026 thread)

The Tauri desktop app now has the main journey: Find (portal, search, examples), one plan card (N files in M datasets, type chips, folder, Follow, Download new files automatically, **Get all N files**), and Activity (progress, per-file state, Retry failed, Open folder, followed searches). Logic is in core: `ops` (moved from the CLI), `runner` (background queue with live progress) and `watch` (watches.json, scan, diff, queue new files). Follows are scanned at launch and every ten minutes while the app runs, each on its own interval (a day by default). Installers: `.github/workflows/desktop-release.yml` attaches `Pelickan-mac.dmg`, `Pelickan-windows-setup.exe` and `Pelickan-windows.msi` to the tag's release. Unsigned; what users see and what signing needs is in [Desktop downloads](desktop-downloads.md). Verified by running the real app under Xvfb with xdotool against live GSQ and data.gov.au (14 December): the journey works, real files download. Found and fixed: report-type picker, progress, cap warning, PDF-first default, approval of other file hosts, and pause only on the portal's own check. Known gaps: files that redirect to an unapproved host still show Skipped (needs an Allow in Activity); a third-party check holds back only that file; the Mac/Windows windows themselves are untested by a person (Gatekeeper and SmartScreen warnings not yet seen on real machines; Remote Control on the iMac lacks Screen Recording). Open: in-app portal check window for GSQ (today: pass the check in a browser, then Retry failed), Windows signing wiring, a real-device pass of the journey, bumping the app version is automatic from the tag. Since 16 December releases need no tag push: merging a version bump to `main` tags and releases it ([Development](development.md#releases)).

## Owner

Blake (GitHub org `drksci`) decides scope, naming and anything public. Ask before anything outward-facing: contacting GSQ, publishing to stores, registering domains, changing repository visibility.

## Settled, do not reopen without the owner

Full list with reasons in [Decisions](decisions.md). In short:

- Name **Pelickan**; CLI `pelickan`; template files `*.pelickan.json`; env var `PELICKAN_DOWNLOAD_DIR`.
- MIT for code, CC0 for registry templates. No Pelickan account or server between users and data.
- Rust core + Tauri 2 + Ratatui. No web version.
- API path `/api/3/action/`. User agent `Pelickan/<version> (+url)`. No browser impersonation, no WAF evasion: a person clears a portal's check in a visible window and the app reuses that session. No hidden or headless browsers, no challenge solvers.
- Pelickan is for any CKAN portal. Per-portal behaviour, downloads included, goes in the site template, never in code. The sources directory (registry) is this repository's `templates/` folder.
- Templates are JSON data only, no code.
- Keys: `↵` is the main action, `:`/ctrl-k opens a command palette, `?` help; see [TUI keys](cli.md#tui-keys).
- AI is optional and user-connected (OpenRouter sign-in, API keys, local models). Claude is API-key only. The model proposes, the user confirms.
- `geobambi` and `gsq-sync` are deprecated and left untouched. Do not offer to fix them.

## Where things are

| Need | Document |
|---|---|
| What the app is and how it looks | [Product](product.md) |
| Template format, examples, registry, trust | [Site templates](templates.md), [Template schema reference](template-schema.md) |
| How it is built | [Architecture](architecture.md), [Development](development.md) |
| Portal differences | [CKAN compatibility](ckan-compatibility.md) |
| GSQ specifics, observed live | [GSQ portal reference](gsq.md) |
| Terminal commands | [Terminal: TUI and CLI](cli.md) |
| Privacy and threat model | [Security and privacy](security-and-privacy.md) |
| Every feature and its phase | [Features](features.md), [Roadmap](roadmap.md) |
| Where it came from | [History](history.md) |
| Terms | [Glossary](glossary.md) |

## Next steps, in order

Done on 13 December 2026: workspace scaffold and CI (fmt, clippy, test), the template engine and schema, fixtures for GSQ and data.gov.au, the CKAN client with contract tests, the download worker's fetch (no stored queue yet), the bare-URL probe. Live checks (`cargo test -p pelickan-core --test live -- --ignored`) pass from the cloud environment against data.gov.au (list, show, download) and GSQ (report types and reports; downloads are challenged there, as expected).

Also done that day: the terminal executable with the commands and TUI listed in [Terminal](cli.md) ("Built so far"). Checked live from the cloud environment: list, search, show and get on data.gov.au (a 52.8 MiB file in about three seconds, resume, "already on disk"); list, search and show on GSQ, where `get` stops with exit code 7 and the `pelickan session set` instruction, as designed; `sites add demo.ckan.org` by probing. The same evening, from home-imac-01 (a home connection, Remote Control, Blake's go-ahead): `pelickan get cr169600/1 --site gsq` downloaded the report with no session and no challenge (3,667,519 bytes, `%PDF-1.6`, sha256 `a4e97a24…291a`), a rerun said "already on disk", about four GSQ requests in all. That is the Phase 0 GSQ download from the CLI with no GSQ-specific code, from a home address; the session path on a challenged address is still unproven. Rust was installed there with rustup for that run (`~/.cargo/bin/rustup self uninstall` removes it); the checkout is `/Users/blake/remote/pelickan-cli-test`.

1. **Prove session reuse on GSQ, from a challenged address.** From a home connection GSQ does not challenge at all, so this needs an address that is challenged (a cloud machine or a VPN) plus a person at a browser on that same address. There: clear the check in a browser, copy the `Cookie` header for `geoscience.data.qld.gov.au`, and run `pelickan session set gsq` then `pelickan get` (or `prototypes/fetch` with `--session-stdin`). Record whether it resolves and how long the session lasts in [gsq.md](gsq.md#access). If it is refused, GSQ uses link capture ([File fetch](architecture.md#file-fetch)). Do not try to get past the WAF any other way.
2. **Stored download queue and bulk get: done for the CLI** (`pelickan get --query/--filter/--since/--collection` plans every match; `pelickan queue run` resumes). Done 13 December 2026: the TUI reads and writes the same queue (downloads survive a restart, resumed items show in the panel) and `b` on a dataset list plans every match behind a confirm step (`ops::plan_bulk` is shared with `get --query`). Detail of the queue: (`pelickan_core::queue`, `queue.db`, `pelickan queue`). Next: the SQLite metadata cache with FTS5 for offline browsing and text search. The core keeps installed sites in `sites.json` and sessions in `sessions/<host>.json` (mode 0600) in the data folder.
3. **More fixtures**: demo.ckan.org and a portal using groups; `scheming_dataset_schema_show` for GSQ, to label fields on bare URLs.
4. **Template engine extras**: `files.downloadUrl` rewrite (`downloadUrlMode`) is validated but not yet applied by the fetch; live lint checks (`status_show`, sample file resolve).
5. **Terminal polish**: `preview` (text previews), `watch`/`sync`, `--offline`, `get --browser`, a mouse in the TUI. Releases are done: `v0.1.0` (13 December 2026) is published with archives for Linux, macOS and Windows plus shell and PowerShell installers; the tag was pushed from home-imac-01 because the cloud session's proxy refuses tag pushes. Not done: Homebrew (Blake said skip), Windows arm64, static musl (the Linux binary is about 16 MB, glibc), npm.
6. **Phase 0 acceptance** ([Roadmap](roadmap.md)): GSQ report types, reports and a download from the CLI with no GSQ-specific code; a bare URL for a second portal; a clean-machine run on each OS. If session reuse fails on GSQ, take the terminal download test from data.gov.au and say so.

## Smart bulk gets, viewers, watch and Activity (spec 13 December 2026)

Spec: [smart-bulk-and-viewers.md](specs/smart-bulk-and-viewers.md). Built: task 1 (`--name`, `--exclude`, `--ext`, `pelickan_core::filter`), task 2 (`--to`, `file.stem`, `file.ext`, `resource.format`, collision suffix), task 3 (TUI plan sheet on `b`: `n` `e` `t` `d`, live count; PR 21) and the first slice of task 11 (TUI Activity overlay on `t` with sections, pause, cancel, retry; PR 22). Left in task 11: `ActivityBus`, toasts, pause that survives a restart, mouse click on the indicator. Next, one PR each, in order: 4 `geo.rs` map links and `show --map`; 5 viewer trait and CSV table preview; 6 more placeholders, `--latest`, `--max-size`; 7 `ViewCursor` and the file-level view; 8 conversions; 9 app plan sheet and viewers (Opus for the viewer prototype); 10 recipes; 11 `ActivityBus`, TUI status-bar indicator and toasts, then the Activity screen; 12 watches and delta scan; 13 watch toggles and rules; 14 app Activity and mobile notifications. Models and effort per task are in the spec's table.

## Waiting on the owner

- **Store and signing accounts**, minimum OS versions, default local model.
- **Trademark search and domains** for "Pelickan". Neither done.
- **Registry review**: who reviews pull requests to `templates/`, and whether it is open or curated.

## Unverified claims to settle by prototype

Marked **not verified** in the docs; listed here so none is forgotten:

- GSQ accepting a session reused from the core's HTTP client on a challenged address (above); how long a session lasts; which addresses besides datacentres are challenged, and whether many requests from home start a challenge.
- Tauri link capture (`on_navigation` catching a redirect to a file host) on Android and iOS.
- MapLibre GL JS and PDF.js performance in iOS and Android webviews (Phase 1).
- Keychain access from Rust on Android and iOS; the `keyring` crate's behaviour there.
- iOS background URL sessions, background refresh, exposing Documents in the Files app.
- Saving into Android's shared Downloads.
- The mobile background-transfer plugin as a whole.
- App Store and Google Play review of an app that downloads arbitrary files and installs community templates.
- Rust crates for PDF text, DOCX, XLSX, shapefile, GeoTIFF and LAS parsing.
- Static musl build of the terminal executable with the final dependencies.
- OpenRouter PKCE callback forms (custom scheme, loopback).
- Small local models' multi-step tool use.
- CKAN spatial search and field layouts on portals other than GSQ.

## Things that will catch you out

- GSQ's unversioned `/api/action/` path returns 403 to non-browser clients. Always use `/api/3/action/`.
- GSQ's resource `url` (S3) is refused to everyone, browsers too. Use `download_url`, which redirects to a signed S3 link valid for an hour. Borehole files have no `download_url` and are portal-only.
- The first cloud environment used on 13 December 2026 could not reach GSQ, data.gov.au or demo.ckan.org, so the first portal checks ran in a desktop browser. A new cloud environment set up later that day reaches GSQ and data.gov.au: the fetch prototype downloaded and resumed real data.gov.au files there, and was challenged on GSQ's `/download/` hop. The same prototype run from a home connection that evening was not challenged and downloaded GSQ reports in full ([Fetch prototype](../prototypes/fetch/README.md#live-results-13-december-2026)). Develop and test GSQ downloads from a home address, or expect the challenge.
- GSQ has one organisation and one group, so collections must come from the `georesource_report_type` facet.
- GSQ resource `size` is null; the size is a string like `6.25 MB` in `resource:size`, and its MB are binary (a "3.5 MB" PDF is 3,667,519 bytes). The core reads KB/MB/GB as 1024-based estimates.
- GSQ resource ids are not UUIDs (`geo-doc1295812-cr121031`).
- GSQ geometry is GDA2020 (`EPSG:7844`).
- Custom fields on GSQ are top-level keys with names like `extra:identifier`; other portals use `extras`.
- `package_search` counts all dataset types (193,355 on GSQ); reports alone are 107,676. Use `fq=type:report` for the report collections.

## Working in a cloud session

A cloud session started on this repository gets a fresh clone. Commit and push to a branch before the session ends; the container is not kept. The GitHub GraphQL API is not available from those sessions, so use `git` and `gh api` (REST) rather than `gh repo clone` or `gh pr create`.

## Series-test rough edges (13 December 2026, PR 28 and follow-up)

Found by fetching the 138 GSQ annual reports from a home connection.

- Fixed: signed S3 URLs no longer appear in output, `queue.db` errors or `queue` rows (`fetch::redact_urls`). Progress and queue rows use a middle ellipsis so `…for 1905.pdf` and `…for 1906.pdf` differ. Transient failures (connection, timeout, short body, 408/425/429/5xx) retry 4 times with 2s/4s/8s waits via `fetch::get_with_retry`. A 403 on a file now says it was refused and gives the dataset page to open in a browser.
- Installer checksums on macOS: cargo-dist 0.34's shell installer only knows `sha256sum` (see `verify_checksum` in the generated `pelickan-installer.sh`), and macOS ships `shasum` instead. There is no `dist-workspace.toml` option for this, and patching the generated installer or `release.yml` would be overwritten on the next `dist init`. Documented the manual `shasum -a 256 -c` check in the README. Revisit if a later cargo-dist adds a `shasum` fallback.
- Not done: retry count and backoff are not user settings yet (`RetryPolicy::default()`).

## Long runs that stall (16 December 2026)

A user's desktop run of the Queensland Government Mining Journal (about 4,000 files) from home stopped halfway and never carried on. The cause, reproduced against a mock portal in `crates/pelickan-core/tests/runner.rs`: a check on the portal's first hop stopped the run with the rest queued and nothing to restart it short of a relaunch or Retry failed, and a busy spell or dropped connection marked every remaining file Failed after four quick retries. Now the run pauses with everything still queued, and the desktop app waits and resumes by itself (1 to 30 minutes, Try now in Activity); see [Large downloads](architecture.md#large-downloads). Activity also has an Open log folder link. In 0.3.3: the desktop app checks the latest GitHub release at start and every six hours (`pelickan_core::update`) and offers the installer for the system once it is attached; it downloads nothing itself, and in-place updates (Tauri's updater, which needs a signing key as a repository secret) are not wired. It turned out the user had picked a drive that filled up. In 0.3.4: a run pauses before a drive is full and carries on once there is room (`pelickan_core::space`), and download folders are libraries that the app, `pelickan library` and the TUI show and that can be moved to another drive without downloading again (`pelickan_core::library`; see [Libraries](architecture.md#libraries)). What GSQ itself did on that run is not known yet; whether many requests from home start a challenge or a rate limit is still open ([gsq.md](gsq.md)).

## Tap to preview (16 December 2026, 0.3.5)

Asked for from the Android test build: results were cards with nothing to tap, and the phone's status bar covered the header. Now tapping a search result opens a sheet with the dataset's details and files, and tapping a file looks inside it without saving anything ([Previews](architecture.md#previews)); the TUI has the same on `v` and the CLI as `pelickan preview`. Finished downloads open the same way: tap one in Activity, `v` in the TUI's downloads panel, or `pelickan preview <path>`. The status bar fix is Pelickan's own `MainActivity.kt` ([Android test builds](android-releases.md#notes)). CI now also compiles the desktop crate on every pull request, on macOS, and builds the APK for pull requests that touch the app. The sheet's back-gesture handling on Android uses Tauri's `onBackButtonPress` and has not been tried on a phone yet.
