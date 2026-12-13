# Pelickan

Pelickan is an app for finding, previewing and downloading open data from CKAN portals, made for people who have never heard the word "CKAN". It is planned for Android, iOS, Windows, macOS and Linux, with a terminal version (TUI and CLI) that shares the same core. Each portal can have a site template, a small JSON file that gives its collections, filters and fields friendly names, so supporting another portal takes a config file and no new code.

The Rust core and the terminal executable are built (Phase 0, in progress). The Tauri app for phones and desktops is still a design; the documents below describe the whole plan.

![The Pelickan terminal app listing a GSQ report type](docs/images/tui-datasets.png)

## What it will do

- Browse a portal's collections, search across all of it, narrow results with filters, and drill down from collection to dataset to file.
- Preview PDFs, tables, images, well logs, shapefiles and GeoTIFFs (on a map where they have a location) before downloading anything.
- Get a single file, a dataset or a whole collection, with resumable downloads and a free-space check before large ones.
- Watch a collection for new data, or keep it mirrored to a local folder.
- Do all of it by touch on a phone, by mouse, from the keyboard, in a terminal UI, or from a command line.
- Optionally connect an AI model (OpenRouter sign-in, an API key, or a local model) to ask questions in plain language and get cited shortlists. Nothing is sent to an AI provider unless one is connected.
- Work with any CKAN portal from its bare URL. Templates add polish, not access.

## Try the terminal app

With a Rust toolchain (1.88 or later):

```
cargo run --release -p pelickan             # the TUI
cargo run --release -p pelickan -- --help   # the CLI
```

```
pelickan sites                     # GSQ and data.gov.au are built in
pelickan list --site gsq           # report types with counts
pelickan search --site data native title
pelickan show cr169600             # fields and files
pelickan get cr169600/1            # download a file (resumes if interrupted)
pelickan get --site gsq --query "annual report" --formats pdf --dry-run   # plan a whole series
pelickan queue run                 # pick up a stopped bulk get
pelickan sites add demo.ckan.org   # any CKAN portal by its address
```

## Install

The terminal app, once a release is tagged (none yet):

```
# macOS and Linux
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/drksci/pelickan/releases/latest/download/pelickan-installer.sh | sh

# Windows (PowerShell)
powershell -ExecutionPolicy Bypass -c "irm https://github.com/drksci/pelickan/releases/latest/download/pelickan-installer.ps1 | iex"
```

Or download the archive for your system from the [releases page](https://github.com/drksci/pelickan/releases), or build it yourself (above). The installers put `pelickan` in `~/.cargo/bin`.

The desktop and mobile apps are not built yet. The plan is one self-contained download per platform: the App Store on iOS, Google Play or an APK on Android, a DMG on macOS, one installer on Windows, an AppImage on Linux. Detail in [Architecture](docs/architecture.md#install-and-distribution).

## Documentation

| Document | Covers |
|---|---|
| [Product](docs/product.md) | Who it is for, the path from first launch to downloaded files, desktop and phone wireframes, optional AI assistance, keys, TUI and CLI |
| [Site templates](docs/templates.md) | Template format, worked examples, authoring, the public registry and its trust model |
| [Architecture](docs/architecture.md) | Stack, install and distribution, offline cache and index, large downloads, previews, map, AI, what has been verified |
| [CKAN compatibility](docs/ckan-compatibility.md) | How CKAN portals differ and how Pelickan copes |
| [Features](docs/features.md) | Every specified feature and where it lives |
| [Roadmap](docs/roadmap.md) | Build phases and open questions |
| [Decisions](docs/decisions.md) | Settled choices and the reasons for them |
| [Template schema reference](docs/template-schema.md) | Every template key, type, default and limit |
| [Terminal: TUI and CLI](docs/cli.md) | Commands, options, exit codes |
| [Security and privacy](docs/security-and-privacy.md) | What is sent where, secrets, threat model |
| [GSQ portal reference](docs/gsq.md) | The first portal, as observed live |
| [Development](docs/development.md) | Repository layout, testing, releases, conventions |
| [History](docs/history.md) and [Glossary](docs/glossary.md) | Where it came from; terms |
| [Handover](docs/HANDOVER.md) | Current state and next steps; start here if you are picking the project up |

## Licence

Pelickan's code is released under the [MIT licence](LICENSE). Site templates published to the registry are dedicated to the public domain under CC0. Data reached through Pelickan stays under each portal's own terms. Pelickan is not affiliated with any portal operator, including the Geological Survey of Queensland.
