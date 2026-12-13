# Product

## Idea

Pelickan is an app for finding, previewing and downloading open data from CKAN portals, for people who have never opened a terminal and for people who rarely leave one. It runs on Android, iOS, Windows, macOS and Linux, and in a terminal as a TUI with a CLI. All six share one core, one cache format and one set of features.

Everything specific to a portal lives in a **site template**: a small declarative file that says how one CKAN portal is organised and how to present it. Templates can be published, so the next portal needs a config file and no new code. A portal with no template still works from its bare URL.

A template is a lens on a site, with no state of its own. Watches, downloads and tokens belong to the user and the site URL, so swapping or updating a template loses nothing.

## Who it is for

| Person | What they want | What they must never need |
|---|---|---|
| Geologist, analyst, student, journalist (non-technical) | Find the reports or tables for a place or topic, look before downloading, end up with files in a folder or on a phone | The words "CKAN", "API", "facet", "Solr" |
| Regular user of one portal | Be told when something new lands in the collections they follow; keep a local mirror current | Re-running searches by hand |
| Power user | Keyboard for everything, a TUI over SSH, scripting from a CLI, the same data and cache as the GUI | The mouse |
| Template author (portal staff, or one keen user) | Make their portal pleasant for everyone else in an afternoon | Writing code |

## Words on screen

CKAN's nouns are *organization/group*, *package* and *resource*. Pelickan's defaults are **Collection → Dataset → File**, and a template may rename them (GSQ: report type → report → file). "Get" is the verb for download everywhere: button, key and command.

## Platforms

| Form | Where | Input | Install |
|---|---|---|---|
| Desktop app | Windows, macOS, Linux | Mouse and keyboard | One installer or app bundle per platform |
| Mobile app | Android, iOS (phone and tablet) | Touch; hardware keyboard where attached | App store, or an APK on Android |
| Terminal | Windows, macOS, Linux, including over SSH | Keyboard; mouse where the terminal reports it | One executable, `pelickan` |

Nothing has to be installed first on any of them: no runtime, no interpreter, no external tools. The detail and its limits are in [Architecture](architecture.md#install-and-distribution).

Features that are not on every form:

| Feature | Desktop | Mobile | Terminal |
|---|---|---|---|
| Template editor with live preview | Yes | No: templates are installed and used, not authored | `pelickan template init` and `lint` |
| Continuous "keep in sync" with the window closed | Yes (tray) | No: the OS decides when a background check may run ([Background work on mobile](#background-work-on-mobile)) | `pelickan sync` under cron or a service manager |
| Choosing any folder as the download root | Yes | No: one Pelickan folder per device ([Files on a phone](#files-on-a-phone)) | Yes |
| Map with footprints, draw-to-filter, spatial file preview | Yes | Yes | Text summary only |
| Rendered PDF pages, images, curve plots | Yes | Yes | Text, tables and ASCII renderings |
| CLI and scripting | Through the terminal executable | No | Yes |

## Path from first launch to having the data

1. **Pick a site.** First launch shows a search box and a few featured templates. The user picks "Geological Survey of Queensland", or pastes any portal address.
2. **Pick a folder.** On desktop and in the terminal, one prompt with a sensible default (`Documents/Pelickan/<site>`). On a phone there is nothing to pick. This is the only setup.
3. **Browse.** The site home lists collections with counts, what is new, and how big each is. Cached data shows first, then refreshes in place.
4. **Search and filter.** One search box, always in the same place. On the home screen it searches the whole site; inside a collection it searches that collection, with a one-step "search everywhere instead". Filters are checkboxes with counts: a left rail on desktop, a bottom sheet on a phone.
5. **Drill down.** Collection → dataset list → dataset page → file. Each level is a breadcrumb on desktop and a pushed screen on a phone; Back always works.
6. **Preview.** Open a file to see it: PDF pages, a table, an image, a map, a well log. Previewing saves nothing to the user's folder.
7. **Get.** "Get" on a file, a ticked set of files, a whole dataset, or a whole collection. Anything large asks first and shows size, free space and where it will go.
8. **Keep current.** "Watch" a collection to be told about new and changed datasets. "Keep in sync" turns a watched collection into a mirror that only fetches what changed.

These eight steps are the path for someone who knows nothing about the portal. Most people know something: an ID, a link, a place, a series. The search box (the smart box) takes those directly, the file most people want is pre-ticked, and **Continue** and **Start here** shorten the path for returning and first-time users. The personas, their click budgets and the anticipation rules are in [Personas and pleasure paths](design/personas.md).

An optional ninth step, [Ask](#ask-optional-ai-assistance), lets a connected AI model do steps 4 to 6 on the user's behalf and propose step 7.

## Desktop screens

Numbers in the wireframes are illustrative.

**Site picker (first launch, and `Cmd/Ctrl+O` later)**

```
┌ Pelickan ────────────────────────────────────────────────────────────┐
│  Where do you want to look?                                          │
│  [ Search sites, or paste a data portal address…                  ]  │
│                                                                      │
│  Featured                                                            │
│  ┌────────────────────────────┐  ┌────────────────────────────┐      │
│  │ Geological Survey of Qld   │  │ Example City Open Data     │      │
│  │ Reports, maps, well logs   │  │ Budgets, transport, assets │      │
│  │ Verified · v1.0.0          │  │ Community · v0.3.1         │      │
│  └────────────────────────────┘  └────────────────────────────┘      │
│                                                                      │
│  Your portal isn't listed? Paste its address. Pelickan works with    │
│  any CKAN site, template or not.                                     │
└──────────────────────────────────────────────────────────────────────┘
```

**Site home**

```
┌ GSQ ▾ │ [ /  Search 104,806 reports…           ] │ Ask │ Downloads 2 │ ? ┐
│ All 31 · New 3 · Watching 2 · Getting 1                 Sort: Recent ▾   │
├──────────────────────────────────────────────────────────────────────────┤
│   Report type                  New   Reports    Online    On disk  Upd.  │
│ ◉ Well completion report       +12     8,412   310 GiB    4.1 GiB   2h   │
│ ↓ Mining journal                 0     1,930    22 GiB     22 GiB   3d   │
│   Permit report, annual         +3    41,220   1.2 TiB        —     5h   │
│   Seismic survey report          0     2,104   640 GiB        —     2w   │
├──────────────────────────────────────────────────────────────────────────┤
│ Checked 4 min ago · next check in 11 min      ↵ open  ␣ watch  g get     │
└──────────────────────────────────────────────────────────────────────────┘
```

**Dataset list with filters**

```
┌ GSQ › Well completion report │ [ /  cameron                     × ] │ … ┐
│ FILTERS             │ 214 of 8,412 reports   Sort: Updated ▾  [List|Map]│
│ File type           ├───────────────────────────────────────────────────│
│  ☑ PDF        198   │ CR122290  Cameron 132 well completion report      │
│  ☐ LAS         41   │           PDF XLSX LAS · 7 files · Jan 2021 · got │
│  ☐ XLSX        37   │ CR139813  Cameron 140 appendix data workbook      │
│ Updated             │           XLSX · 2 files · Mar 2022               │
│  ○ any  ● this year │ CR147375  Cameron East annual report              │
│ Area                │           PDF ZIP · 4 files · Feb 2023 · new      │
│  [ Draw on map ]    │                                                   │
│ + More filters      │ ↵ open   g get   ␣ tick   ← back                  │
└─────────────────────┴───────────────────────────────────────────────────┘
```

**Dataset page**

```
┌ ‹ Back │ Cameron 132 well completion report      [ Get all 7 ] [ Watch ] ┐
│ CR122290 · updated 12 Jan 2021 · CC-BY 4.0 · View on GSQ ↗               │
│ ┌ About ──────────────────────────────┐ ┌ Where ──────────────────────┐  │
│ │ Description text, rendered as       │ │                             │  │
│ │ Markdown.                           │ │      (map footprint)        │  │
│ │ Report type   Well completion       │ │                             │  │
│ │ + All fields                        │ └─────────────────────────────┘  │
│ └─────────────────────────────────────┘                                  │
│ Files    All 7 · PDF 3 · XLSX 1 · LAS 2 · ZIP 1                          │
│  ☐ report-body.pdf           PDF     4.2 MiB     [ Preview ] [ Get ]     │
│  ☐ cmrt-ldm.las              LAS     2.0 MiB     [ Preview ] [ Get ]     │
│  ☐ ▾ geometry_shp.zip        ZIP     1.1 MiB     [ Preview ] [ Get ]     │
│        wells.shp · wells.dbf · wells.prj                                 │
│ [ Get ticked ]  [ Cite ▾ ]                                               │
└──────────────────────────────────────────────────────────────────────────┘
```

**Preview**

```
┌ ‹ report-body.pdf · 4.2 MiB · 38 pages         [ Get ] [ Open ] [ Full ] ┐
│ OUTLINE            │                                                     │
│ ▸ 1 Summary        │                                                     │
│   2 Geology        │                (page rendering)                     │
│   3 Drilling       │                                                     │
│   4 Results        │                                                     │
│                    │                                                     │
├────────────────────┴─────────────────────────────────────────────────────┤
│ page 3 of 38 · 100% · cached          n/p page  [ ] zoom  esc back       │
└──────────────────────────────────────────────────────────────────────────┘
```

**Downloads (opens over any screen with `t`)**

```
┌ Downloads ────────────────────────────────────────────────────── esc ┐
│ 2 running · 5 queued · 1 failed           12.4 MiB/s  ▁▃▅▇▆▅▇█▆▅     │
│ GETTING                                                              │
│  report-body.pdf        ████████░░░░  68%   2.9/4.2 MiB   4 s left   │
│  geometry_shp.zip       ██░░░░░░░░░░  14%   paused      [ Resume ]   │
│  survey-data.tif        failed: HTTP 503                [ Retry ]    │
│ CHECKING                                                             │
│  Well completion report   page 34 of 169                             │
│ This session: 41 files · 1.8 GiB · peak 22 MiB/s                     │
│ ␣ pause/resume   x cancel   r retry   [ Open folder ]                │
└──────────────────────────────────────────────────────────────────────┘
```

**Before a large get**

```
┌ Get "Mining journal"? ───────────────────────────────────────────────┐
│ 1,930 reports · 5,412 files · 22 GiB                                 │
│ Save to   ~/Documents/Pelickan/GSQ/mining-journal        [ Change ]  │
│ Free      410 GiB  ✓                                                 │
│ ☐ Keep in sync (fetch new and changed files automatically)           │
│ ☐ Only files under [ 500 MiB ]    ☐ Only types [ PDF, XLSX ]         │
│                                          [ Cancel ]  [ Get 22 GiB ]  │
└──────────────────────────────────────────────────────────────────────┘
```

**Installing a template from outside the featured list**

```
┌ Add "Example City Open Data"? ───────────────────────────────────────┐
│ Community template · v0.3.1 · by a.person · not reviewed             │
│ This template lets Pelickan contact:                                 │
│   data.example.org           (catalogue)                             │
│   files.example-cdn.net      (file downloads)                        │
│ It cannot run code, read your files, or see tokens for other sites.  │
│                                        [ Cancel ]  [ Add template ]  │
└──────────────────────────────────────────────────────────────────────┘
```

## Phone and tablet

A phone gets its own layouts, built for one thumb, in place of a shrunken desktop window. The rules:

- One column. Each level of the drill-down is a full screen; the system back gesture goes up one level.
- Search is a field at the top of every list. Tapping it opens the keyboard and recent searches.
- Filters open as a bottom sheet from a "Filters" button that carries the count of active filters. Active filters also show as removable chips under the search field. The sheet has "Show 214 reports" as its confirm button, so the result count is visible before it closes.
- A bottom bar holds Browse, Ask (when an AI provider is connected), Downloads and Sites.
- Every target is at least 44 points high. Row actions that are keys on desktop become a swipe (swipe a collection to watch it, swipe a file to get it) and a long-press menu; both also exist as visible buttons on the next screen in.
- "Get" is a button fixed to the bottom of the dataset page and the preview. Ticking files changes its label ("Get 3 files · 7.3 MiB").
- Pull down to refresh a list.
- Tablets in landscape, and any window 900 points or wider, use the desktop layouts with touch-sized targets. A hardware keyboard gets the desktop key map.

**Site home (phone)**

```
┌──────────────────────────────────┐
│ GSQ ▾                         ⋯  │
│ [ Search 104,806 reports…      ] │
│ All · New 3 · Watching 2         │
├──────────────────────────────────┤
│ ◉ Well completion report    +12  │
│   8,412 reports · 310 GiB · 2h   │
│ ↓ Mining journal                 │
│   1,930 reports · 22 GiB · 3d    │
│   Permit report, annual      +3  │
│   41,220 reports · 1.2 TiB · 5h  │
│   Seismic survey report          │
│   2,104 reports · 640 GiB · 2w   │
├──────────────────────────────────┤
│ Browse    Ask   Downloads  Sites │
└──────────────────────────────────┘
```

**Dataset list and filter sheet (phone)**

```
┌──────────────────────────────────┐  ┌──────────────────────────────────┐
│ ‹ Well completion report         │  │ ‹ Well completion report         │
│ [ cameron                    × ] │  │ [ cameron                    × ] │
│ [ Filters 2 ] PDF ×  This year × │  ├──────────────────────────────────┤
│ 214 of 8,412 · Updated ▾ · Map   │  │ Filters                   Clear  │
├──────────────────────────────────┤  │ File type                        │
│ Cameron 132 well completion      │  │  ☑ PDF  198   ☐ LAS  41          │
│ report                           │  │  ☐ XLSX  37   + more             │
│ CR122290 · PDF XLSX LAS · 7      │  │ Updated                          │
│ files · Jan 2021 · got           │  │  ○ any   ● this year             │
│ Cameron 140 appendix data        │  │ Area                             │
│ workbook                         │  │  [ Draw on map ]                 │
│ CR139813 · XLSX · 2 files ·      │  │ + More filters                   │
│ Mar 2022                         │  │                                  │
├──────────────────────────────────┤  │ [       Show 214 reports       ] │
│ Browse    Ask   Downloads  Sites │  └──────────────────────────────────┘
└──────────────────────────────────┘
```

**Dataset page (phone)**

```
┌──────────────────────────────────┐
│ ‹ Back                 Watch  ⋯  │
│ Cameron 132 well completion      │
│ report                           │
│ CR122290 · 12 Jan 2021 · CC-BY   │
│ [ About ] [ Files 7 ] [ Where ]  │
├──────────────────────────────────┤
│ All 7 · PDF 3 · XLSX 1 · LAS 2   │
│ ☑ report-body.pdf                │
│   PDF · 4.2 MiB                › │
│ ☑ cmrt-ldm.las                   │
│   LAS · 2.0 MiB                › │
│ ☐ geometry_shp.zip               │
│   ZIP · 1.1 MiB · 3 inside     › │
├──────────────────────────────────┤
│ [    Get 2 files · 6.2 MiB     ] │
└──────────────────────────────────┘
```

Tapping a file row opens its preview; the tick box selects it. About, Files and Where are tabs on one screen so the map footprint is one tap away without scrolling past the file list.

**Preview (phone)**

```
┌──────────────────────────────────┐
│ ‹ report-body.pdf       Outline  │
├──────────────────────────────────┤
│                                  │
│                                  │
│         (page rendering)         │
│                                  │
│                                  │
│                                  │
├──────────────────────────────────┤
│ 3 of 38 · cached                 │
│ [ Get · 4.2 MiB ]    [ Share ]   │
└──────────────────────────────────┘
```

Pages scroll vertically, pinch zooms, and a tap hides the bars. Tables scroll in both directions with the header row and first column fixed. The outline is a sheet. Rotating to landscape gives the page the full screen.

**Get (phone)**

```
┌──────────────────────────────────┐
│ Get "Mining journal"?            │
│ 1,930 reports · 5,412 files      │
│ 22 GiB · this phone has 41 GiB   │
│ free                             │
│                                  │
│ Saves to  Pelickan › GSQ         │
│ ☑ Wi-Fi only                     │
│ ☐ Only files under [ 100 MiB ]   │
│ ☐ Only types [ PDF, XLSX ]       │
│ Large gets pause when Pelickan   │
│ is closed for long. Details      │
│                                  │
│ [ Cancel ]        [ Get 22 GiB ] │
└──────────────────────────────────┘
```

The sheet appears for anything over the preflight threshold, which on mobile is lower than on desktop (default 200 MiB or 50 files) and always applies on a metered connection. Wi-Fi only is on by default.

### Files on a phone

Downloaded files go to one Pelickan folder per device, with a subfolder per site laid out by the template's `files.layout`. A system folder picker is not offered, because the framework's dialog plugin has no folder picker on Android or iOS ([Architecture](architecture.md#verified-and-not-verified)).

| Platform | Where files go | How the user reaches them |
|---|---|---|
| iOS, iPadOS | The app's Documents folder inside its sandbox | Files app, under "On My iPhone › Pelickan"; "Share" on any file hands it to another app or to iCloud Drive. Deleting the app deletes the folder, and Pelickan says so in Settings. Exposing the folder to the Files app: **not verified** with the chosen framework |
| Android | `Download/Pelickan/<site>` in shared storage | Any file manager, and other apps' open dialogs. Files survive uninstalling Pelickan. Writing there on current Android versions without a broad storage permission: **not verified** with the chosen framework; the fallback is app-private storage plus "Save a copy to…" through the system picker for each file |

"Open" passes a downloaded file to whichever app the OS offers for its type. Free-space checks read the device's storage, and Settings shows how much Pelickan's files, cache and index each take, with a clear button for the last two.

### Background work on mobile

Both mobile systems suspend an app soon after it leaves the screen, so the design does not depend on Pelickan running unseen.

| Need | iOS | Android |
|---|---|---|
| A get that is in progress when the user leaves the app | Handed to the system's background transfer service, which continues without the app and wakes it when files finish. Force-quitting the app cancels the transfers. Behaviour: **not verified** | Runs as a user-initiated data transfer job on Android 14 and later, with a progress notification, for as long as system conditions allow; the system may stop it for heat or low memory and retry later. Older versions fall back to a foreground service through WorkManager |
| Checking watched collections for new data | When the app is opened, and in background refresh slots whose timing the system chooses. No interval is promised | When the app is opened, and as periodic background work whose timing the system may defer. No interval is promised |
| "Keep in sync" | New and changed files are queued at each check and fetched under the rule in the first row | Same |

Three consequences are shown to the user in plain words:

- The download queue is stored, so a get that the system stops resumes from where it was the next time Pelickan is opened, using a range request where the host supports one.
- "Keep in sync" on a phone means "catch up whenever the phone allows", and each watched collection shows when it was last checked. A mirror that must stay current to the hour belongs on a desktop or a server running `pelickan sync`.
- A whole-collection get in the tens of gigabytes is allowed on a phone, with a warning that it will take several sessions.

Neither background mechanism has an official plugin in the chosen framework; both need native code in a Pelickan plugin ([Architecture](architecture.md#large-downloads)).

### When a portal asks "are you a person?"

Some portals put their files behind a check for people. When a get reaches one and the site's template says the portal does this, that site's downloads pause and a banner says, in plain words: "GSQ wants to confirm you're a person before it hands out files. [Confirm]". Confirm opens a small window showing the portal's own check. Once it passes, the window closes and every queued file for that site carries on in the background, including files Ask proposed and the person confirmed. The banner returns only when the portal asks again, typically after its session runs out. Files the portal does not offer through its API at all (GSQ's borehole files) show "Only available on the portal" with a button that opens the dataset page in the browser. Details in [Architecture](architecture.md#file-fetch).

### Notifications

Notifications are local, raised by the app on the device. Pelickan runs no server, so there is no push. The app asks for permission the first time the user watches a collection or leaves during a get, not at launch.

| Event | Notification |
|---|---|
| Get finished or failed | "41 files saved to Pelickan › GSQ", or the failure and a Retry action |
| Get in progress (Android) | The ongoing progress notification the system requires, with Pause |
| New or changed datasets in a watched collection | "12 new well completion reports", grouped per site, opening the collection's New tab |
| Template update that needs approval | "GSQ template wants to change its download host" |
| A portal wants a person to confirm before files continue | "GSQ needs you to confirm you're a person. 38 files waiting", opening the check window |

On a phone a watch notification arrives when a check runs, which may be hours after the portal changed. Desktop notifications follow the refresh interval while the app or its tray icon is running.

## Ask (optional AI assistance)

Pelickan works in full with no AI connected. Nothing is sent to any AI provider until the user connects one, and Pelickan has no account or server of its own in between: requests go from the device straight to the provider the user chose.

### Connecting

"Ask" in the header (or the bottom bar on a phone) opens a short connect screen the first time.

```
┌ Connect an AI model (optional) ──────────────────────────────────────┐
│ Ask questions in plain language and let a model search, read and     │
│ shortlist for you. Pelickan works the same without this.             │
│                                                                      │
│  [ Sign in with OpenRouter ]     one account, many models            │
│  [ Use a model on this computer ]   found: Ollama · llama3.1         │
│  [ Paste an API key ▾ ]          Anthropic · OpenAI · Google · other │
│                                                                      │
│ What gets sent, and what it costs →                                  │
└──────────────────────────────────────────────────────────────────────┘
```

| Provider | How the user connects | Basis |
|---|---|---|
| OpenRouter | "Sign in with OpenRouter": the browser opens, the user approves, and the app receives a key the user controls and can revoke. One sign-in reaches models from many vendors, billed to the user's OpenRouter credits | OpenRouter documents an OAuth PKCE flow for this, checked 13 December 2026 |
| Local model | Pelickan looks for an OpenAI-compatible endpoint on the device (Ollama's default address) and lists its models; any other address can be typed in, including a machine on the local network | Ollama documents an OpenAI-compatible endpoint with streaming and tools, checked 13 December 2026 |
| Anthropic (Claude) | Paste an API key from the Claude Console; a link opens the page that creates one | Anthropic's terms do not permit third-party apps to offer sign-in with a Claude.ai account, checked 13 December 2026 |
| OpenAI (GPT) | Paste an API key. "Sign in with ChatGPT" is added if OpenAI admits Pelickan | OpenAI documents Sign in with ChatGPT, with plan usage open to open-source partners and commercial use in limited trial, checked 13 December 2026. Whether Pelickan qualifies: **not verified** |
| Google (Gemini) | Paste an API key from Google AI Studio | Google documents OAuth for the Gemini API, but as a per-developer cloud project set-up; consumer sign-in for a third-party app: **not verified** |
| Any OpenAI-compatible service | Base URL and key | — |

Keys are stored in the OS keychain, one entry per provider, and never in a template, a log or the cache database. Several providers can be connected at once; a model menu in the Ask panel picks between them. On a phone, sign-in returns to the app through a deep link, and pasting a key works with the system paste button or a password manager. In the terminal, `pelickan ai connect` prints a URL for the sign-in flow or reads a key from standard input.

### What Ask does

Ask is a panel beside the current screen on desktop (`a`), a tab on a phone and a pane in the TUI. The model works through the same operations the user has (search, filter, open, preview, read rows), and every step it takes is listed and can be opened.

- **Plain-language search.** "Well completion reports near Roma since 2019 with LAS logs" becomes a search with filters. The filters appear as the same chips the user would have set by hand, so the result can be adjusted without asking again.
- **Drilling on the user's behalf.** The model walks collections and datasets, opens the likely ones, and returns a shortlist with a reason beside each ("has a porosity table in appendix 3"). Each row opens the dataset.
- **Summarising and comparing.** It reads files through the previewers and DataStore tables through paged row queries, and answers with citations that name the file and the page or row range. A citation opens the preview at that place.
- **Explaining fields.** "What is `georesource_report_type`?" is answered from the template's labels, the portal's schema where it publishes one, and the values seen.
- **Following a question across datasets.** "Which of these wells reached basement, and at what depth?" runs over a ticked set or a shortlist and comes back as a table with one cited row per dataset.
- **Drafting a download set.** The model proposes files to get, with sizes and reasons. The proposal lands in the normal ticked-files view and preflight.

```
┌ Ask · claude-sonnet via OpenRouter ▾ ──────────────────────── esc ┐
│ Which Cameron wells have porosity logs?                           │
│                                                                   │
│  Searched "cameron" · File type LAS · 41 reports      [ Open ]    │
│  Read 6 LAS headers, 2 PDF summaries                  [ Steps ]   │
│                                                                   │
│ Three reports include porosity curves:                            │
│  CR122290  Cameron 132   NPHI, DPHI in cmrt-ldm.las  [rows 1–40]  │
│  CR139813  Cameron 140   NPHI in c140-log.las        [rows 1–38]  │
│  CR147375  Cameron East  porosity table, p. 14       [page 14]    │
│                                                                   │
│  [ Tick these 3 files ]   2.1 k tokens sent · about US$0.01       │
│ [ Ask a follow-up…                                              ] │
└───────────────────────────────────────────────────────────────────┘
```

The model proposes and the user decides. Ask cannot start a get, change a watch, install a template or alter settings. It may read previews within the normal preview cap (25 MiB per file); anything larger, and any run that would read more than a set number of files (default 20), stops and asks first.

### What is sent

"What gets sent" is one tap from the connect screen and from every answer. It lists, for the current site and provider: the question, the names and descriptions of the operations the model may call, and the results of the calls it makes (dataset metadata, text extracted from previewed files, table rows). Portal tokens, keys for other providers, local file paths and files the user has not opened or asked about are not sent.

- Each site has a setting: Off, Local models only, or Any connected provider. A template may set a lower ceiling for its portal and cannot raise the user's choice ([Site templates](templates.md#ai-policy)).
- Datasets fetched with an API token (private datasets) default to Local models only.
- A local model is the private option: with one selected, no question or data leaves the device or the chosen local address.
- For paid providers the panel shows tokens sent and received for each answer and for the session, and a cost where the provider reports prices. A per-session spending or token limit can be set; reaching it stops the run and asks.
- Conversation history is stored on the device, per site, and can be cleared.

Ask needs a network connection to reach a hosted provider. Offline it works only with a local model, and then only over cached and downloaded data.

## Keyboard, TUI and CLI

On desktop and in the TUI every action has a key, and on desktop also a visible button: `/` search, arrows, `→`/`↵` open, `←`/`Esc` back, `Space` watch (or tick, on files), `g` get, `t` downloads, `a` ask, `?` help, `r` refresh all, `R` refresh this collection, `1/2/3` sort, `Tab` cycle filter tabs, `[` `]` zoom, `n`/`p` page, `x` cancel, `Home`/`End`. `Cmd/Ctrl+K` opens a command palette that lists every action with its key. `↵` always opens and `g` always gets, on every screen.

The terminal form is one executable. Run with no arguments it opens the TUI, which has the same screens as the desktop app drawn in text: collections, dataset list with a filter pane, dataset page, text previews, downloads and Ask. Run with a command it is the CLI, and every command takes `--site` and `--json`:

```
pelickan                  open the TUI
pelickan sites            list | add <url|template-id> | remove
pelickan list             collections for a site
pelickan search <q>       server search, --local for the offline index
pelickan packages <coll>  datasets in a collection
pelickan show <dataset>   metadata and files
pelickan preview <file>   text preview in the terminal
pelickan get <target>     file, dataset or collection
pelickan watch <coll>     / unwatch
pelickan sync             refresh and fetch for watched collections
pelickan status           counts, sizes, paths
pelickan template         init <url> | lint | install | update | publish-check
pelickan ai               connect | disconnect | status
pelickan ask <question>   answer with citations; never downloads without --get and a confirmation
```

The desktop app and the terminal executable on the same machine use the same database and download folder, so a collection watched in one is watched in the other.
