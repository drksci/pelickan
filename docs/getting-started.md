# Getting started

Pelickan today is the terminal app: one `pelickan` executable with a full-screen TUI and a CLI. The desktop and phone apps are designed ([Screens](design/journeys.md)) and not built yet.

## Install

There are no release downloads yet; they will come from cargo-dist as one self-contained file per platform ([Development](development.md)). Until then, build from source with Rust 1.88 or newer:

```sh
git clone https://github.com/drksci/pelickan
cd pelickan
cargo install --path crates/pelickan-cli
pelickan --version
```

That puts `pelickan` in `~/.cargo/bin`. Nothing else is needed at run time: no Python, no browser engine, no database server.

## First run

```sh
pelickan
```

opens the TUI on the site picker. Two portals come built in, the **Geological Survey of Queensland** and **data.gov.au**. Pick one with `↵`, or press `a` and paste the address of any other CKAN portal; Pelickan probes it and works without a template.

From there, `↵` opens, `esc` goes back, `/` searches, `g` gets, `t` shows downloads and `?` lists every key. The [User guide](user-guide.md) walks through a whole session.

## First commands

The same things from the command line, for scripts and quick looks:

```sh
pelickan sites                                  # installed portals
pelickan --site gsq list                        # collections, with counts
pelickan --site gsq search "mining journal"     # search the whole portal
pelickan --site gsq show cr049092               # one dataset and its files
pelickan --site data.gov.au get <dataset> -y    # download every file of a dataset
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
