<p align="center">
  <img src="site/src/assets/pelickan.svg" alt="" width="88">
</p>

<h1 align="center">Pelickan</h1>

<p align="center">
  <strong>Find, preview and download open data from CKAN portals.</strong><br>
  For people who have never heard the word "CKAN", and for people who rarely leave a terminal.
</p>

<p align="center">
  <a href="https://github.com/drksci/pelickan/releases/latest"><strong>Download</strong></a> ·
  <a href="https://drksci.github.io/pelickan/">Website</a> ·
  <a href="https://drksci.github.io/pelickan/guide/getting-started/">Getting started</a> ·
  <a href="https://drksci.github.io/pelickan/guide/user-guide/">User guide</a> ·
  <a href="https://drksci.github.io/pelickan/templates/portals/">Supported portals</a> ·
  <a href="docs/README.md">Docs</a>
</p>

<p align="center">
  <a href="https://github.com/drksci/pelickan/releases/latest"><img src="https://img.shields.io/github/v/release/drksci/pelickan?include_prereleases&label=download&color=FFC72C&labelColor=18181B&style=flat-square" alt="Download the latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-FFC72C?labelColor=18181B&style=flat-square" alt="MIT licence"></a>
</p>

<p align="center">
  <img src="docs/images/pelickan-tour.gif" alt="The Pelickan terminal app browsing the Geological Survey of Queensland portal: report types, the Queensland Government Mining Journal series, a dataset and a site-wide search" width="900">
</p>

> **Status.** The Rust core and the terminal app (TUI and CLI) are built and work against live portals. The desktop app is in test (downloads above); the phone app is a test build for Android only. Everything below is marked **Built**, **Designed** or **Planned**.

## Install

**Download the app** (free, no terminal needed):

<p>
  <a href="https://github.com/drksci/pelickan/releases/latest/download/Pelickan-mac.dmg"><strong>Download for Mac</strong></a> (.dmg, Apple silicon and Intel) ·
  <a href="https://github.com/drksci/pelickan/releases/latest/download/Pelickan-windows-setup.exe"><strong>Download for Windows</strong></a> (installer, 64-bit)
</p>

Open the file and follow the prompts. The first release is not code-signed yet, so your computer asks you to confirm once: see [what to expect](docs/desktop-downloads.md).

### For terminal users

Download the single-file terminal app for your system:

| System | Download |
|---|---|
| macOS, Apple Silicon | [pelickan-aarch64-apple-darwin.tar.xz](https://github.com/drksci/pelickan/releases/latest/download/pelickan-aarch64-apple-darwin.tar.xz) |
| macOS, Intel | [pelickan-x86_64-apple-darwin.tar.xz](https://github.com/drksci/pelickan/releases/latest/download/pelickan-x86_64-apple-darwin.tar.xz) |
| Windows, 64-bit | [pelickan-x86_64-pc-windows-msvc.zip](https://github.com/drksci/pelickan/releases/latest/download/pelickan-x86_64-pc-windows-msvc.zip) |
| Linux, x86-64 | [pelickan-x86_64-unknown-linux-gnu.tar.xz](https://github.com/drksci/pelickan/releases/latest/download/pelickan-x86_64-unknown-linux-gnu.tar.xz) |
| Linux, ARM64 | [pelickan-aarch64-unknown-linux-gnu.tar.xz](https://github.com/drksci/pelickan/releases/latest/download/pelickan-aarch64-unknown-linux-gnu.tar.xz) |

Or paste a one-liner. **macOS and Linux:**

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/drksci/pelickan/releases/latest/download/pelickan-installer.sh | sh
```

**Windows (PowerShell):**

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/drksci/pelickan/releases/latest/download/pelickan-installer.ps1 | iex"
```

Then run `pelickan`. All builds are on the [releases page](https://github.com/drksci/pelickan/releases/latest).

> **Checksums on macOS.** The installer script (made by cargo-dist) checks the download against a checksum it carries, but only with the `sha256sum` command, which macOS does not have. On a Mac it says "skipping sha256 checksum verification" and carries on. To check by hand, download the archive and its `.sha256` file from the releases page and run `shasum -a 256 -c pelickan-aarch64-apple-darwin.tar.xz.sha256`.

> Prefer to build it yourself? `cargo install --git https://github.com/drksci/pelickan pelickan` (Rust 1.88+).

## What it does

| | |
|---|---|
| **Browse any CKAN portal** *(Built)* | Collections, datasets and files with counts, filters and search, in the portal's own words. Paste any CKAN address and it works. |
| **Get files** *(Built)* | One file, a dataset or a collection, with resume and a prompt before it fetches from a host the portal does not list. |
| **Get a whole series** *(Built, terminal)* | Every result of a search in one step: a dry-run plan, then a queue that resumes if it is stopped. |
| **Search every page you got** *(Planned)* | Downloaded PDFs and scans go into a local full-text library, with on-device OCR for old scans. |
| **Watch and mirror** *(Planned)* | Be told what is new in a collection, and keep a folder in sync with only what changed. |
| **Ask, optionally** *(Planned)* | Connect OpenRouter, an API key or a local model to ask in plain language and get cited answers. Nothing is sent to an AI provider unless you connect one. |
| **Templates, not code** *(Built)* | Each portal's names, filters and quirks live in one small JSON file. A portal with no template still works. |
| **Everywhere** | Windows, macOS, Linux, Android, iOS, and a single-file terminal app that runs over SSH. One core, one cache, the same keys. |

## A real use: a century of mining records

A local researcher is piecing together the production history of old mines in one district. The figures are in two series on a state geological survey's portal: every issue of the government mining journal and every annual report of the old mines department, a couple of hundred scanned documents. Today that means opening each page, saving each file and searching each PDF one at a time, and the oldest scans cannot be searched at all.

With Pelickan they search the portal once, press **Get all**, and leave it. The files land in one tidy folder, the scans are read on their own computer, and a search for a mine's name lists every page that mentions it. The [full story](docs/use-cases.md#compile-a-historic-record-from-a-report-series) says which parts exist today: browsing, search and series gets work in the terminal today; the searchable library and OCR are on the [roadmap](docs/roadmap.md).

## The terminal app, built

<p align="center">
  <img src="docs/images/tui-datasets.png" alt="A page of 1,266 mining journal issues with a file-type filter" width="49%">
  <img src="docs/images/tui-dataset.png" alt="One report with its fields and files" width="49%">
</p>
<p align="center">
  <img src="docs/images/tui-search.png" alt="A search across the whole portal" width="49%">
  <img src="docs/images/tui-downloads.png" alt="The downloads panel, with a file fetched and marked done" width="49%">
</p>

These are captures of the current build against the live portals (GSQ above; data.gov.au for downloads, where two of seven files in that dataset really were refused by the publisher's host). Rounded panels, a selection bar, format badges and progress follow the look of Charm's Bubble Tea, drawn with [Ratatui](https://ratatui.rs).

```sh
pelickan                                     # the TUI
pelickan --site gsq search "mining journal"  # or a command
pelickan --site data.gov.au get <dataset> -y
```

## The apps, designed

Screens for the desktop and phone apps were designed in Google Stitch from the same palette and type as the terminal app: pelican white, yellow and black, with Geist and JetBrains Mono. **They are designs, not screenshots**; none of this is built yet.

<p align="center">
  <img src="docs/design/screens/desktop/03-dataset-list.png" alt="Design: desktop dataset list with filters" width="62%">
  <img src="docs/design/screens/mobile/05-dataset-page.png" alt="Design: phone dataset page" width="17%">
  <img src="docs/design/screens/mobile/06-get-sheet.png" alt="Design: phone get sheet" width="17%">
</p>

More in the [screens gallery](https://drksci.github.io/pelickan/design/screens/), the [design system](docs/design/DESIGN.md) and the [journeys](docs/design/journeys.md).

## Portals

**Works with any CKAN portal, out of the box.** Paste the address of a portal, or of any dataset page on it, and Pelickan finds the API itself (`pelickan --site https://example.org/dataset/anything list`, or `a` in the TUI). A template, one JSON file, adds the portal's own words, filters and file handling on top, and is picked up automatically when there is one. Write one with `pelickan template init`; see [Site templates](docs/templates.md) and [CONTRIBUTING](CONTRIBUTING.md).

Built-in templates, each tried live on 13 December 2026, with a walk-through of a real dataset ([portals in action](https://drksci.github.io/pelickan/portals/)):

| Portal | Try |
|---|---|
| [Geological Survey of Queensland](templates/au.qld.gsq-reports/1.0.0.pelickan.json) | `pelickan --site gsq search "mining journal"` |
| [data.gov.au](templates/au.gov.data/1.0.0.pelickan.json) | `pelickan --site data.gov.au search "water"` |
| [Humanitarian Data Exchange](https://drksci.github.io/pelickan/portals/hdx/) (HDX) | `pelickan --site org.humdata.hdx get cod-ab-pak --formats shp` |
| [openAFRICA](https://drksci.github.io/pelickan/portals/openafrica/) | `pelickan --site africa.open search "health facility"` |
| [Open Data DK](https://drksci.github.io/pelickan/portals/opendata-dk/) | `pelickan --site dk.opendata get trafiktal --formats csv` |
| [Open Government Canada](https://drksci.github.io/pelickan/portals/open-canada/) | `pelickan --site ca.gc.open search "fire cycle"` |

Of the eleven portals on the [CKAN showcase](https://ckan.org/showcase), five have templates and the rest were skipped for stated reasons (no CKAN API any more, refuses the honest user agent, unreachable, or not public). The table is on the [portals page](https://drksci.github.io/pelickan/portals/). The generated index of templates is at [Supported portals](https://drksci.github.io/pelickan/templates/portals/).

Some portals, GSQ among them, put a browser check in front of their files. Pelickan asks a person to clear it once and then reuses the session; it does not try to get around it ([File fetch](docs/architecture.md#file-fetch)).

**Keywords:** CKAN client, CKAN explorer, open data downloader, bulk dataset download, data.gov.au, Humanitarian Data Exchange, open.canada.ca, TUI, CLI, Rust, Tauri.

## Documentation

The website is built from this repository's `docs/` and `templates/` folders by [`site/`](site/). Start with [Getting started](docs/getting-started.md), then the [User guide](docs/user-guide.md), [Use cases](docs/use-cases.md), [Features](docs/features.md) and the [CLI reference](docs/cli.md). The full list is in [docs/README.md](docs/README.md). Picking the project up? Read the [Handover](docs/HANDOVER.md).

To preview the site: `cd site && npm install && npm run dev`. To re-capture the terminal screenshots: `scripts/capture-screens.sh` (needs [vhs](https://github.com/charmbracelet/vhs)).

## Licence

Pelickan's code is released under the [MIT licence](LICENSE). Site templates published to the registry are dedicated to the public domain under CC0. Data reached through Pelickan stays under each portal's own terms. Pelickan is not affiliated with any portal operator, including the Geological Survey of Queensland.
