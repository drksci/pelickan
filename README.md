<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
    <img src="docs/images/logo-light.svg" alt="Pelickan" width="96">
  </picture>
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
  <a href="https://drksci.github.io/pelickan/use/">Use cases</a> ·
  <a href="https://drksci.github.io/pelickan/portals/">Portals</a> ·
  <a href="docs/README.md">Docs</a>
</p>

<p align="center">
  <a href="https://github.com/drksci/pelickan/releases/latest"><img src="https://img.shields.io/github/v/release/drksci/pelickan?include_prereleases&label=download&color=FFC72C&labelColor=18181B&style=flat-square" alt="Download the latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-FFC72C?labelColor=18181B&style=flat-square" alt="MIT licence"></a>
  <a href="https://ko-fi.com/Z6F22BJVPR"><img src="https://img.shields.io/badge/support-Ko--fi-FFC72C?labelColor=18181B&style=flat-square" alt="Support Pelickan on Ko-fi"></a>
</p>

<p align="center">
  <a href="https://drksci.com"><picture><source media="(prefers-color-scheme: dark)" srcset="https://drksci.com/badge/by-drksci-dark.svg"><img src="https://drksci.com/badge/by-drksci.svg" alt="by drksci" height="20"></picture></a>
  &nbsp;<a href="https://drksci.com/pelickan"><b>Read the write-up on drksci.com</b></a>
</p>

<p align="center">
  <img src="docs/images/pelickan-tour.gif" alt="The Pelickan terminal app browsing the Geological Survey of Queensland portal: report types, the Queensland Government Mining Journal series, a dataset and a site-wide search" width="900">
</p>

> **Status.** The Rust core, the terminal app and the desktop app (Mac and Windows, in test) work against live portals. Android is a test build by invitation. Each feature below is marked **Built** or **Planned**.

## Download

<p>
  <a href="https://github.com/drksci/pelickan/releases/latest/download/Pelickan-mac.dmg"><strong>Download for Mac</strong></a> (.dmg, Apple silicon and Intel) ·
  <a href="https://github.com/drksci/pelickan/releases/latest/download/Pelickan-windows-setup.exe"><strong>Download for Windows</strong></a> (installer, 64-bit)
</p>

Open the file and follow the prompts. The app is not code-signed yet, so your computer asks you to confirm once ([what to expect](docs/desktop-downloads.md)).

**Terminal app** (a single file, also runs over SSH). macOS and Linux:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/drksci/pelickan/releases/latest/download/pelickan-installer.sh | sh
```

Windows (PowerShell):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/drksci/pelickan/releases/latest/download/pelickan-installer.ps1 | iex"
```

Then run `pelickan`. <details><summary>Other downloads, checksums and building from source</summary>

| System | Archive |
|---|---|
| macOS, Apple Silicon | [pelickan-aarch64-apple-darwin.tar.xz](https://github.com/drksci/pelickan/releases/latest/download/pelickan-aarch64-apple-darwin.tar.xz) |
| macOS, Intel | [pelickan-x86_64-apple-darwin.tar.xz](https://github.com/drksci/pelickan/releases/latest/download/pelickan-x86_64-apple-darwin.tar.xz) |
| Windows, 64-bit | [pelickan-x86_64-pc-windows-msvc.zip](https://github.com/drksci/pelickan/releases/latest/download/pelickan-x86_64-pc-windows-msvc.zip) |
| Linux, x86-64 | [pelickan-x86_64-unknown-linux-gnu.tar.xz](https://github.com/drksci/pelickan/releases/latest/download/pelickan-x86_64-unknown-linux-gnu.tar.xz) |
| Linux, ARM64 | [pelickan-aarch64-unknown-linux-gnu.tar.xz](https://github.com/drksci/pelickan/releases/latest/download/pelickan-aarch64-unknown-linux-gnu.tar.xz) |

The installer script checks its download against a checksum, but only with `sha256sum`, which macOS does not have, so on a Mac it says "skipping sha256 checksum verification". To check by hand, download the archive and its `.sha256` file from the [releases page](https://github.com/drksci/pelickan/releases/latest) and run `shasum -a 256 -c <archive>.sha256`.

From source (Rust 1.88+): `cargo install --git https://github.com/drksci/pelickan pelickan`

</details>

## Help put it in the stores

Pelickan is free and open source. Your support pays for the store listings and signing that get it onto more devices:

| Goal | Cost | Unlocks |
|---|---|---|
| Google Play listing | US$25, one time ([source](https://support.google.com/googleplay/android-developer/answer/6112435)) | Install from the Play Store, with updates |
| Apple App Store listing | US$99 a year ([source](https://developer.apple.com/programs/enroll/)) | iPhone and iPad listing, and Mac signing with no first-open warning |
| Windows code signing | Varies by provider, not yet priced | No SmartScreen warning on the installer |

<p><a href="https://ko-fi.com/Z6F22BJVPR"><strong>Support on Ko-fi</strong></a> · <a href="https://drksci.github.io/pelickan/support/">Details</a></p>

## What it does

| | |
|---|---|
| **Browse any CKAN portal** *(Built)* | Collections, datasets and files with counts, filters and search, in the portal's own words. Paste any CKAN address and it works. |
| **Get files** *(Built)* | One file, a dataset or a collection, with resume and a prompt before it fetches from a host the portal does not list. |
| **Get a whole series** *(Built)* | Every result of a search in one step: a plan with size and free space first, then a queue that resumes if it is stopped. |
| **Follow a search** *(Built, desktop)* | Be told what is new and download only that. |
| **Search every page you got** *(Planned)* | Downloaded PDFs and scans go into a local full-text library, with on-device OCR for old scans. |
| **Ask, optionally** *(Planned)* | Connect OpenRouter, an API key or a local model for plain-language questions with cited answers. Nothing is sent to an AI provider unless you connect one. |
| **Templates, not code** *(Built)* | Each portal's names, filters and quirks live in one small JSON file. A portal with no template still works. |
| **Everywhere** | Mac, Windows, Linux, Android (test) and a single-file terminal app. One core, the same keys. iOS is planned. |

## See it

**Desktop app**, getting a whole series from the Geological Survey of Queensland:

<p align="center">
  <img src="site/public/shots/desktop-find.webp" alt="The desktop app's Find screen with a portal chosen and a search box" width="49%">
  <img src="site/public/shots/desktop-get-all.webp" alt="Search results showing 4,038 files in 1,266 datasets, with file types, a folder and a Get all button" width="49%">
</p>

**Terminal app**, against the same live portal:

<p align="center">
  <img src="docs/images/tui-datasets.png" alt="A page of 1,266 mining journal issues with a file-type filter" width="49%">
  <img src="docs/images/tui-dataset.png" alt="One report with its fields and files" width="49%">
</p>

```sh
pelickan                                     # the TUI
pelickan --site gsq search "mining journal"  # or a command
pelickan --site data.gov.au get <dataset> -y
```

More pictures: the [tour](https://drksci.github.io/pelickan/tour/) and the [design gallery](https://drksci.github.io/pelickan/design/screens/) (phone screens there are designs, not screenshots).

## Portals

**Any CKAN portal works from its address.** Paste the address of a portal, or of any dataset page on it, and Pelickan finds the API itself. A template adds the portal's own words, filters and file handling, and is picked up automatically.

| Portal | Try |
|---|---|
| [Geological Survey of Queensland](https://drksci.github.io/pelickan/portals/gsq/) | `pelickan --site gsq search "mining journal"` |
| [data.gov.au](templates/au.gov.data/1.0.0.pelickan.json) | `pelickan --site data.gov.au search "water"` |
| [Humanitarian Data Exchange](https://drksci.github.io/pelickan/portals/hdx/) | `pelickan --site org.humdata.hdx get cod-ab-pak --formats shp` |
| [openAFRICA](https://drksci.github.io/pelickan/portals/openafrica/) | `pelickan --site africa.open search "health facility"` |
| [Open Data DK](https://drksci.github.io/pelickan/portals/opendata-dk/) | `pelickan --site dk.opendata get trafiktal --formats csv` |
| [Open Government Canada](https://drksci.github.io/pelickan/portals/open-canada/) | `pelickan --site ca.gc.open search "fire cycle"` |

Each was tried live on 13 December 2026. See [portals in action](https://drksci.github.io/pelickan/portals/) for walk-throughs and the portals that were skipped, and [add your own](CONTRIBUTING.md#adding-a-portal-template). Some portals, GSQ among them, put a browser check in front of their files. Pelickan asks a person to clear it once and reuses the session; it does not try to get around it ([File fetch](docs/architecture.md#file-fetch)).

## A real use: a century of mining records

A researcher is piecing together the production history of old mines in one district. The figures are in two series on a state geological survey's portal: every issue of the government mining journal and every annual report of the old mines department, a couple of hundred scanned documents. With Pelickan they search once, press **Get all**, and leave it; the files land in one tidy folder. Searching the text of every page is [planned](docs/roadmap.md). The [full story](docs/use-cases.md#compile-a-historic-record-from-a-report-series) says which parts exist today.

## Documentation

| Read | For |
|---|---|
| [Getting started](docs/getting-started.md), [User guide](docs/user-guide.md) | Install, first run, everyday use |
| [Use cases](https://drksci.github.io/pelickan/use/) | Short picture guides for common jobs |
| [CLI and TUI](docs/cli.md) | Commands, options, keys |
| [Site templates](docs/templates.md), [schema](docs/template-schema.md) | Writing a template for a portal |
| [Architecture](docs/architecture.md), [Roadmap](docs/roadmap.md), [Handover](docs/HANDOVER.md) | How it works and what is next |

The website at [drksci.github.io/pelickan](https://drksci.github.io/pelickan/) is built from `docs/` and `templates/` by [`site/`](site/README.md). The full list is in [docs/README.md](docs/README.md).

## Contributing

Portals, templates and bug reports are the most useful things. See [CONTRIBUTING](CONTRIBUTING.md).

## Licence

Pelickan's code is released under the [MIT licence](LICENSE). Site templates published to the registry are dedicated to the public domain under CC0. Data reached through Pelickan stays under each portal's own terms. Pelickan is not affiliated with any portal operator, including the Geological Survey of Queensland.
