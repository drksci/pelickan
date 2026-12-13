# Getting started

Most people should use the desktop app: download the [Mac or Windows installer](desktop-downloads.md), open it, search, and press **Get all**. This page is for the terminal app: one `pelickan` executable with a full-screen TUI and a CLI. Install it, type `pelickan`, and you are browsing a portal in under a minute.

## Install

For the terminal app, the quickest way is one line in a terminal. It downloads the right build for your machine from the [latest release](https://github.com/drksci/pelickan/releases/latest) and puts `pelickan` on your path.

macOS and Linux:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/drksci/pelickan/releases/latest/download/pelickan-installer.sh | sh
```

Windows (PowerShell):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/drksci/pelickan/releases/latest/download/pelickan-installer.ps1 | iex"
```

Or download the archive for your system from the [releases page](https://github.com/drksci/pelickan/releases), unpack it and run the `pelickan` file inside. It is one self-contained file: no Python, no browser engine, no database server.

To build from source instead, use [Rust](https://rustup.rs) 1.88 or newer:

```sh
cargo install --git https://github.com/drksci/pelickan pelickan
pelickan --version
```

Phone and desktop apps are designed ([Screens](design/journeys.md)) and not built yet; their downloads will join the same releases page.

## First run

```sh
pelickan
```

opens the TUI on the site picker. Six portals come built in: the **Geological Survey of Queensland**, **data.gov.au**, the **Humanitarian Data Exchange**, **openAFRICA**, **Open Data DK** and **Open Government Canada**. Pick one with `↵`, or press `a` and paste the address of any other CKAN portal, or a link to any dataset on it. Pelickan finds the API itself and works without a template; if the portal has one built in, it uses that.

From there, `↵` opens, `esc` goes back, `/` searches, `g` gets, `t` shows downloads and `?` lists every key. The [User guide](user-guide.md) walks through a whole session.

## First commands

The same things from the command line, for scripts and quick looks:

```sh
pelickan sites                                  # installed portals
pelickan --site gsq list                        # collections, with counts
pelickan --site gsq search "mining journal"     # search the whole portal
pelickan --site gsq show cr049092               # one dataset and its files
pelickan --site data.gov.au get <dataset> -y    # download every file of a dataset
pelickan --site https://demo.ckan.org search test   # any CKAN address, added on first use
```

Add `--json` to any command for machine-readable output. Exit codes, options and every command are in the [CLI reference](cli.md).

## Where things go

| What | Where |
|---|---|
| Downloads | `~/Documents/Pelickan/<site>/` by default; `--download-dir` or `PELICKAN_DOWNLOAD_DIR` to change it |
| Sites, sessions, cache | The OS app-data folder; `--data-dir` to change it |
| Partial downloads | `.part` files next to the target, resumed on the next get |

## When a portal asks "are you a person?"

Some portals, GSQ among them, put a browser check in front of their files. Browsing and search still work; a get stops with exit code 7 and the TUI marks the file "needs a person". Clear the check once in your own browser, copy the request's `Cookie` header, and hand it to Pelickan:

```sh
pelickan session set gsq      # paste the Cookie header, then Ctrl-D
```

Gets then continue until the portal's session expires. The desktop app will do this in a window of its own ([Architecture](architecture.md#file-fetch)).
