# Architecture

## Stack

One core written in Rust, used by two front ends: a Tauri 2 app for Android, iOS, Windows, macOS and Linux, and a terminal executable that is both TUI (Ratatui) and CLI.

```
┌───────────────────────────────────────────┐  ┌──────────────────────┐
│ Pelickan app (Tauri 2)                    │  │ pelickan executable  │
│ Windows · macOS · Linux · Android · iOS   │  │ TUI (Ratatui) · CLI  │
│ UI in the system webview (TypeScript)     │  │                      │
└──────────────────┬────────────────────────┘  └──────────┬───────────┘
        Tauri commands and events                 direct function calls
┌──────────────────┴──────────────────────────────────────┴───────────┐
│ pelickan-core (Rust library, no UI)                                 │
│  templates │ ckan client │ domain state │ ai: providers, tools      │
│  sync: refresh, scheduler, download queue                           │
│  cache: SQLite + FTS5 per site     preview: parsers → model         │
└─────────────────────────────────────────────────────────────────────┘
        platform services behind traits: keychain, notifications,
        background transfer, file locations, updater
```

The core is an ordinary Rust library with no dependency on Tauri. The app links it and exposes its operations to the webview as Tauri commands, with progress and state changes sent as events. The terminal executable links the same library and calls it directly. Both compile the core to native code for each target, so there is one implementation of templates, the CKAN client, sync, cache, previews and AI tools on all six forms, and no second runtime to ship.

What differs by platform sits behind a small set of traits in the core (store a secret, raise a notification, continue a transfer in the background, find the download folder, check for an update). The Tauri app implements them with plugins; the terminal executable implements them with plain filesystem and terminal equivalents.

Tauri 2 was chosen over Flutter, the nearest alternative that also covers all five GUI platforms. Tauri's application code is Rust, so the GUI and the terminal executable share the core as a library with no bridge between languages, and Rust has a mature TUI library in Ratatui. With Flutter the core would be Dart, the TUI would need a Dart terminal library of less certain quality, or the core would be Rust behind a foreign-function bridge, which is the Tauri arrangement with an extra layer. The comparison rests on Tauri's and Ratatui's documentation; Flutter's side of it is **not verified**.

The cost of Tauri is that the UI runs in each system's webview: WebView2 on Windows, WebKitGTK on Linux, and the platform webviews on macOS, iOS and Android. Rendering differences between them, and WebGL map performance on phones, are the main technical risk and are tested first ([Roadmap](roadmap.md)).

UI layer in the webview: TypeScript and React with a virtualised list, in two layout sets (desktop and phone) over the same commands. This is a light preference; nothing else in the design depends on it.

## Install and distribution

The target is one download per platform and nothing to install first.

| Platform | What the user installs | Dependencies |
|---|---|---|
| iOS, iPadOS | App Store | None |
| Android | Google Play, or an APK from the releases page | None beyond the system WebView that ships with Android |
| macOS | Signed and notarised DMG; App Store as an option | None |
| Windows | One installer; Microsoft Store as an option | WebView2, which is part of Windows 11 and of Windows 10 from the April 2018 release. The installer embeds the offline WebView2 installer (about 127 MB larger) so older or stripped systems need no download |
| Linux | AppImage; Flatpak, `.deb` and `.rpm` as options | The AppImage bundles its dependencies (70 MB or more) and needs only a compatible glibc. The `.deb` and `.rpm` declare WebKitGTK 4.1 and the package manager installs it |
| Terminal (Windows, macOS, Linux) | One executable from the releases page, or a one-line shell or PowerShell installer, Homebrew, npm or an MSI | None: SQLite and TLS are compiled in; Linux builds are statically linked (static musl build: **not verified** against the final dependency set) |

Desktop builds update themselves with Tauri's updater plugin, which is desktop-only. Mobile builds update through their stores. The terminal executable has a `pelickan update` command and otherwise updates through whichever installer put it there.

## Network

All HTTP goes through the core, never the webview, on every platform. That removes CORS from the picture ([CKAN compatibility](ckan-compatibility.md)), lets the host allowlist be enforced in one place, and keeps tokens and AI keys out of page context. One client per site sends Pelickan's own user agent and applies the template's page size and concurrency, plus app-wide ceilings, retry with backoff, and `Retry-After` on 429 or 503. On mobile the client also knows whether the connection is metered and honours "Wi-Fi only".

## File fetch

Getting a file is the same three steps on every portal. Nothing in this path is specific to GSQ; a site template supplies the values ([Template schema](template-schema.md#files)).

1. **Resolve.** Take the resource's link: CKAN's `url` by default, or `download_url` when the template sets `files.link`. Request it with Pelickan's user agent and automatic redirects turned off, asking for one byte. Follow each redirect by hand, checking every hop against the site's `hosts`. A hop to anywhere else stops with "this file is on a host this site does not list".
2. **Classify.** A 200 or 206 means the link is ready. 401, 403, 404 or 410 means the file is not available through the API, and the app offers "View on portal", which opens the dataset page in the system browser. A recognised bot challenge (`x-amzn-waf-action: challenge` or `captcha` from AWS WAF, `cf-mitigated: challenge` from Cloudflare) stops with a challenge result. The core never tries to answer one.
3. **Download.** Fetch the resolved URL with no cookies: stream to `.part`, resume with `Range` and `If-Range` (the stored ETag), and check the total length. If a signed link that worked while resolving is refused part-way (it expired), resolve again once and resume.

On a plain portal such as data.gov.au, step 1 returns the file on the first hop and step 3 is an ordinary resumable download. On GSQ from a home connection, step 1 redirects straight to a signed S3 link with no session. From a datacentre address it hits the firewall on the portal's `/download/` hop, and once that is cleared it redirects to a signed S3 link that is valid for an hour ([GSQ portal reference](gsq.md#access)).

### When a portal asks for a person

A template may set `files.session: "browser"`, saying the portal's firewall checks for a person and that clearing it in a browser is expected. With that set, a challenge result does not fail the get. Instead:

- The site's queue pauses and the app shows "GSQ wants to confirm you're a person" with a button. Other sites keep downloading.
- The button opens a small, visible window on the link that was challenged, using the system webview. The person completes whatever the portal shows. Pelickan does not automate, hide or speed up that window.
- When the window's page reaches the file (or the portal's normal page), the app closes the window, keeps the session for that portal host, and resumes the queue. The session is used **only** for resolve hops to the portal's own `hosts.api`; it is never sent to file hosts, redirect targets or AI providers.
- The session stays in memory and in the site's data folder until it expires. When the portal challenges again, the queue pauses and the app asks again. In practice that is one confirmation per session, not one per file, which is what lets a get of many files, or an Ask-proposed download set the person has confirmed, run in the background.

Two ways to carry the session, chosen per platform:

| Way | How | Where |
|---|---|---|
| Cookie reuse | Read the portal host's cookies from the webview cookie store (Tauri `cookies_for_url`, which includes HTTP-only cookies) and send them as a `Cookie` header on resolve hops only | Windows, macOS, Linux, iOS. Tauri documents that reading cookies deadlocks on Windows from a synchronous command, so it runs from an async command on its own thread |
| Link capture | Keep the visible window open and let it open each queued link itself. A navigation handler (`on_navigation`) catches the redirect to an allowed file host, cancels it, and hands that URL to the core's download worker | Android, where Tauri's cookie reading always returns nothing. Also the fallback anywhere cookie reuse is refused by the portal |

Link capture keeps the window on screen with a count ("Getting links: 14 of 41"), because the person is the one using the portal there. Neither way is run in a hidden window.

Whether a portal accepts a cookie from the webview when it arrives from the core's own HTTP client with a different user agent is **not verified**. AWS WAF may tie its token to more than the cookie. If it does, that portal uses link capture on every platform.

### In the terminal

The terminal executable has no webview. In order of preference:

1. **The desktop app's session.** On a machine with both, the terminal reads the session the app stored for that site ([Shared state](cli.md#shared-state)).
2. **A session the user supplies.** `pelickan session set <site>` reads a `Cookie` header from stdin that the person copied from their own browser after clearing the portal's check. Stored like an app session, used the same way, dropped on expiry.
3. **Open in browser.** `pelickan get --browser` opens each challenged link in the system browser and watches the download folder for the file. No resume or checks, so it is the last resort.

A get that meets a challenge with none of these exits with code 7 and says which command to run.

## Offline, cache, index

- **Cache as you go.** Every dataset and collection the user sees is stored (raw JSON plus extracted columns). The app opens on cached data and refreshes in place.
- **Index on request.** "Make this collection available offline" pages through the whole collection and indexes it. Watching a collection implies it. Incremental scans ask only for `metadata_modified` since the last scan, so a re-scan of a large collection is a few requests.
- **Search.** Online: server-side `package_search` with facets, so results cover the whole site. Offline or `--local`: SQLite FTS5 over title, name, description, tags and the template's `searchFields`, with a banner saying how much of the site is indexed locally ("searching 8,412 of 104,806").
- **Deletions.** A full ID sweep on a slow schedule marks datasets that vanished upstream as "withdrawn"; local files are never deleted automatically.
- **Storage.** One database per site, plus the preview cache, in the OS app-data folder (the app's sandbox on mobile). Downloaded files live in the folder the user chose on desktop and in the fixed Pelickan folder on mobile ([Files on a phone](product.md#files-on-a-phone)). Settings show the size of each with a "clear" button for the caches.

SQLite is compiled into the core through `rusqlite` with its bundled build, which enables FTS5, so the same engine and schema run on all platforms and no system SQLite is relied on. On a phone the default index scope is smaller: watched collections only, with a size cap in Settings.

## Large downloads

The download worker streams to `.part`, resumes with Range when the host supports it, verifies size and ETag, records SHA-256, and retries with backoff. The queue is stored in SQLite so it survives quit, crash and the OS suspending the app. A preflight with a free-space check runs before anything over a threshold (desktop default 1 GiB or 100 files; mobile default 200 MiB or 50 files). Other controls: per-host concurrency (default 4) and an optional speed limit.

A long run pauses and carries on by itself rather than ending ([runner](../crates/pelickan-core/src/runner.rs)). Two things pause it: the portal's own check on its first hop, and three files in a row that still meet a busy server (408, 425, 429, 5xx) or a dropped connection after their quick retries. Either way the file that hit it, and the rest, stay queued, so nothing is marked failed and nothing finished is fetched again. The desktop app then waits 1, 2, 5, 10, 15 and then 30 minutes between tries, says when it will try next in Activity, and offers Try now. The wait resets once a file downloads. At startup the app puts back in the queue any file an older version left waiting on a check or failed with a busy or dropped-connection error. The terminal leaves the files queued and says to run `pelickan queue run` later.

A full drive pauses the run the same way ([space](../crates/pelickan-core/src/space.rs)). Pelickan keeps room spare on every drive it writes to: 2% of the drive, at least 1 GB and at most 10 GB. Before each file it checks that the file's remaining bytes still leave that room, and a write that fails because the drive is full counts the same. Either way the run stops with everything still queued and reports how much is free and how much is kept spare. The desktop app checks again every minute and carries on by itself once there is room; the terminal says so and exits with code 6. The desktop plan card and `pelickan get` also say up front when a plan will not fit.

### Libraries

A library is a folder Pelickan downloads into, usually the one picked before a get, with every queued or finished file under it ([library](../crates/pelickan-core/src/library.rs)). Libraries are kept in `libraries.json` in the data folder, and a queue from an older version gets them at start: each file's library is the folder its site's layout puts it under. For each library the app and `pelickan library list` show files done and left, size, the drive's free space and whether the rest fits.

Moving a library moves the folder and everything under it, then points the queue at the new place, so nothing is downloaded again. Files downloading into it finish first, and the rest are held until the move is done. On the same drive it is one rename; between drives each file is copied to a temporary name, its size checked, put in place and the original deleted, so a move cut short loses nothing and can be finished later (the library remembers where it was moving from, and holds its files until then). A folder that already has some of the files is merged: a file already there with the same size is kept, and a different file with the same name stays in the old folder and is reported.

A library whose folder is not there (an unplugged drive, or a folder moved by hand) holds its files rather than recreating the folder somewhere else; Find it… (`pelickan library find`) points it at the new place after checking its finished files are there. Stopping a library drops its unfinished files from the queue; removing it also forgets the finished ones. Neither deletes anything on disk.

On desktop and in the terminal the worker runs for as long as the process does; the desktop app can keep running from the tray. On mobile the worker runs while the app is on screen, and a get that outlives that is passed to the operating system: a background URL session on iOS, a user-initiated data transfer job on Android 14 and later with a WorkManager foreground service on older versions. Tauri has no official plugin for either, so both are written as native code (Swift and Kotlin) inside a Pelickan Tauri plugin behind the core's background-transfer trait. When the system hands a finished file back, the core runs the same size, ETag and hash checks on it. The system transfer is given the resolved URL ([File fetch](#file-fetch)); because a signed link can expire before the system gets to it (GSQ's last an hour), a refused system transfer goes back to the core to be resolved again and resumed. This plugin is the largest piece of platform-specific work in the design and is **not verified** by prototype.

Previews do not need whole files. The core fetches ranges where it can (ZIP central directory, PDF page ranges, the first N MiB of a CSV), caps a preview fetch at 25 MiB unless the user says to continue, and for DataStore resources pages rows from `datastore_search` without downloading anything.

## Previews

Each previewer in the core returns a structured model: document, table, image, features, log, tree, text or hex. Front ends render the model; they do not parse files.

| Model | App (desktop and mobile) | TUI and CLI |
|---|---|---|
| Document (PDF, DOCX, Markdown) | PDF pages rendered in the webview; DOCX and Markdown as sanitised HTML | Extracted text with outline and page numbers |
| Table (CSV, TSV, JSON, XLSX, DataStore) | Virtualised grid, all sheets selectable | Aligned text table |
| Image (PNG, JPEG, TIFF) | The image, with zoom and pan | ASCII rendering |
| Features (GeoJSON, shapefile) and raster (GeoTIFF) | Map with attribute table | Geometry types, feature count, bounds, first rows |
| Log (LAS well log) | Header, data table and curve plot | Header, curves, first rows |
| Tree (ZIP and other archives) | Expandable tree | Indented listing |
| Text, hex | Wrapped text; hex dump for unknown formats | Same |

As built (0.3.5): `pelickan_core::preview` lists a dataset's files and looks inside one without saving it. It reads by range request: a ZIP's central directory from the end of the file (ZIP64 too), so a large archive's contents cost a few small requests; the first 64 KiB of a file to sniff its type and show a CSV or TSV as a table or text as lines; an image whole if it is 8 MiB or less, for the app to show; a PDF's header for its version and page count. A host that ignores ranges is read only for files up to 8 MiB. Every request goes through the site's host rules (`fetch::resolve`), with the portal session where one is set, and gives up after 45 seconds. It returns `Peek` (archive, table, text, image, pdf, other), which the app draws in a sheet that opens when a search result is tapped, and the TUI (`v` on a dataset page) and `pelickan preview` draw as text. `peek_file` reads a file on disk the same way, for finished downloads: tapping one in the app's Activity list, `v` in the TUI's downloads panel, or `pelickan preview <path>`. PDF pages, XLSX sheets as tables, DOCX text, maps and LAS are not built yet; an XLSX or DOCX shows the files inside it.

Previewers run off the UI thread with size and time caps and no network access of their own, so a malformed file cannot stall or crash the app. The Rust crates for PDF text, DOCX, XLSX, shapefile, GeoTIFF and LAS parsing are a TODO; none has been evaluated. PDF page rendering in the webview assumes PDF.js, which is **not verified** in the mobile webviews.

## Map and spatial preview

MapLibre GL JS in the webview on desktop and mobile, with a small bundled world basemap so the map works offline; online tiles are optional (the open question on basemaps in the [roadmap](roadmap.md#open-questions)). MapLibre GL JS renders with WebGL; its behaviour and performance inside the iOS and Android system webviews are **not verified** and are prototyped in Phase 1. If they fall short on phones, the fallback is a static footprint image drawn by the core, keeping the interactive map for desktop and tablets.

- **Dataset footprint** on the dataset page, when a dataset has geometry. The template's `spatial.geometryField` names the field; bare-URL sites use `spatial` if present.
- **Results on a map.** The List/Map switch plots footprints for the current results.
- **Filter by area.** Draw a box with the mouse or a finger. If the site supports spatial search the box goes to the server; otherwise it filters the locally indexed footprints and says so.
- **File preview.** GeoJSON and shapefile features draw on the map with the attribute table beneath (reprojected from the `.prj` when not WGS84). GeoTIFF draws as a raster at its bounds. Large files show a sampled subset with a count.
- **TUI and CLI** show a text summary: geometry types, feature count, bounds, first rows.

KML, WKT and point clouds are on the later list.

## AI assistance

AI is optional and lives in the core, so the app on every platform and the terminal executable get the same behaviour ([Ask](product.md#ask-optional-ai-assistance)).

- **One provider interface.** A provider takes messages and tool definitions and returns a stream of text and tool calls. Adapters: the OpenAI-compatible chat API (covers OpenAI, OpenRouter, Ollama and other local or hosted endpoints with a base URL), Anthropic's API and Google's Gemini API. Whether the vendors' own OpenAI-compatible endpoints would make the last two adapters unnecessary: **not verified**.
- **Tools are the app's own operations.** The model is offered a fixed set of read-only functions that map onto core calls the UI already uses: list collections, search with filters, show a dataset, list an archive, read a preview model by page or row range, query DataStore rows, describe a field. Two more produce proposals and change nothing: "propose filters" and "propose a download set". There is no tool that downloads, writes, deletes, changes settings or makes a request outside the site's `hosts`.
- **Same limits as the user.** Tool calls go through the per-site HTTP client, so the host allowlist, rate ceilings and preview cap apply. A run has budgets for tool calls, files read and tokens; reaching one pauses the run for the user to continue or stop.
- **Citations.** Preview and DataStore tools return content with its location (file, page, row range). The model is instructed to cite those, and the UI only renders a citation whose location was returned by a tool call in that run.
- **Streaming.** Text and each tool step are sent to the front end as they arrive; the user can stop a run at any point.
- **Secrets.** One key per provider in the OS keychain through the core's secret-store trait. OpenRouter sign-in uses its PKCE flow, returning through a deep link on mobile and desktop; the terminal executable prints the URL and accepts the returned code. Which callback URL forms OpenRouter accepts (custom scheme, loopback): **not verified**.
- **Policy.** Before each run the core resolves the site's setting, the template's `ai.policy` ceiling and whether the data came through a portal token, and refuses a hosted provider when the result is "local only" or "off". Templates carry that one policy value and nothing else about AI: no prompts, no endpoints, no keys.
- **Offline.** A hosted provider needs the network. A local model works offline over the cache and downloaded files. Running a model on the phone itself is out of scope; a phone reaches a local model by its address on the local network.

Tool calling over Ollama's OpenAI-compatible endpoint is documented (the `tools` field is supported; `tool_choice` is not). The quality of small local models at multi-step tool use is **not verified**, so the local path is tested with a stated minimum model before it is advertised.

## Verified and not verified

Checked on 13 December 2026 against each project's own documentation.

| Claim | Status |
|---|---|
| Tauri 2 builds for Windows, macOS, Linux, Android and iOS | Verified (Tauri documentation) |
| Tauri plugins for filesystem, dialog, notification, deep link and upload/download list Android and iOS as supported | Verified (plugin pages). Filesystem access on mobile is restricted to the application folder by default; Android shared directories need storage permissions |
| Dialog plugin: no folder picker on Android or iOS; file paths come back as content URIs on Android | Verified (plugin page) |
| Notification plugin: actions on mobile only, channels on Android, Windows notifications only for installed apps | Verified (plugin page). Scheduled notifications: **not verified** |
| Deep-link plugin: custom schemes on all five; verified app links and universal links on mobile; runtime registration on Windows and Linux only | Verified (plugin page) |
| Updater plugin is desktop-only | Verified (plugin page) |
| No official Tauri plugin for background transfers or periodic background work on mobile | Verified by absence from the plugin index. A community plugin may exist: **not verified** |
| Windows: WebView2 is part of Windows 10 (April 2018 on) and 11; installers can embed the offline WebView2 installer | Verified (Tauri Windows installer page) |
| Linux: AppImage bundles its dependencies; Flatpak, Snap, `.deb`, `.rpm` and AUR are documented routes | Verified (Tauri distribution pages). The page does not name WebKitGTK as part of the AppImage bundle |
| Distribution through the App Store, Google Play and Microsoft Store | Verified as documented routes. Store review of an app that downloads arbitrary files: **not verified** |
| `rusqlite` bundled build compiles SQLite with FTS5 | Verified (build script) |
| Ratatui with the Crossterm backend, including mouse capture | Verified (Ratatui documentation). Windows console coverage is Crossterm's claim: **not verified** here |
| cargo-dist generates shell, PowerShell, Homebrew, npm and MSI installers | Verified (cargo-dist book). Its target list: **not verified** |
| Android user-initiated data transfer jobs: Android 14 and later, need a notification, must be scheduled while the app is visible, may be stopped by the system | Verified (Android developer documentation) |
| iOS background URL sessions and background refresh behaviour; exposing the Documents folder in the Files app | **Not verified** (Apple's page could not be read) |
| OS keychain access from Rust on Android and iOS | **Not verified**. The `keyring` crate builds for both targets; which store it uses there was not confirmed. Fallback: a small native plugin over Keychain and Android Keystore |
| MapLibre GL JS and PDF.js in mobile webviews | **Not verified** |
| Tauri `Webview::cookies_for_url` returns all cookies for a URL, including HTTP-only; deadlocks on Windows in synchronous commands; returns nothing on Android | Verified (docs.rs, Tauri 2) |
| Tauri `on_navigation` can cancel a navigation by returning false | Verified (docs.rs, Tauri 2) |
| GSQ `/download/` redirects to a signed S3 link (1 hour, host-only signature) that supports Range and ETag | Verified live, 13 December 2026 ([GSQ](gsq.md#access)) |
| GSQ download from a home connection with no session | **Verified** 13 December 2026: two reports saved in full by `prototypes/fetch` |
| A webview session reused from the core's HTTP client passes GSQ's firewall on a challenged address | **Not verified**. Prototype: `prototypes/fetch` with `--session-stdin` |
| OpenRouter OAuth PKCE; Ollama OpenAI-compatible endpoint with streaming and tools; Anthropic's rule against third-party Claude.ai sign-in; OpenAI's Sign in with ChatGPT and its eligibility | Verified (each provider's documentation) |
