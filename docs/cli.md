# Terminal: TUI and CLI reference

The `pelickan` executable is one file with no dependencies. With no arguments it opens the TUI; with a command it runs that command and exits. This page specifies both; [Product](product.md#keyboard-tui-and-cli) gives the overview.

**Built so far** (`crates/pelickan-cli`, 13 December 2026): the TUI (sites, collections, dataset list with filters, dataset page, downloads, search, help) and the commands `sites`, `list`, `search`, `packages`, `show`, `preview`, `get`, `session`, `status`, `template lint` and `template init`, with the global options and exit codes below. Not built yet: `watch`, `sync`, `ai`, `ask`, `update`, `template install|update|publish-check`, `--offline`, `--limit-rate`, `get --browser`, `text` and `find`. Gets resume from `.part` files, and the TUI and the commands share one stored queue (`queue.db`).

## Global options

| Option | Meaning |
|---|---|
| `--site <id\|url>` | Site to act on: an installed id or name, or any CKAN address (a home page, a dataset page, an API link). An address Pelickan has not seen is probed and added on first use, with the portal's built-in template if there is one. Default: the last site used, or the only one installed |
| `--json` | Machine-readable output on stdout, one JSON document per command (NDJSON for streaming commands such as `get` and `sync`) |
| `--quiet`, `-q` | Errors only |
| `--verbose`, `-v` | Repeat for more detail; `-vvv` logs every HTTP request (never tokens or keys) |
| `--offline` | No network; use the cache and local index only |
| `--data-dir <path>` | Database and cache folder. Default: the OS app-data folder shared with the desktop app |
| `--download-dir <path>` | Download root. Also `PELICKAN_DOWNLOAD_DIR` |
| `--no-color` | Also honoured: `NO_COLOR` |
| `--yes`, `-y` | Accept preflight prompts. Never accepts a new host or a template's sensitive changes |

## Commands

### `pelickan sites`

```
pelickan sites                       list installed sites
pelickan sites add <url|template-id> add a portal by URL (probes it) or a template from the registry
pelickan sites add --file <path>     add from a .pelickan.json file (shows the consent screen in text)
pelickan sites remove <id>           remove the site, its cache and index; downloaded files are kept
pelickan sites use <id>              make it the default site
```

### `pelickan list`

Collections for the site, with counts. `--sort count|name`, `--limit N`.

### `pelickan stats`

What is on this portal: dataset count, top organisations, top formats, and the oldest and newest change. A few tiny read-only requests (no datasets are downloaded), saved for a day in the data folder. `--refresh` asks again; `--json` prints it for scripts. The same lines appear when you first connect with `--site <address>`, and in the desktop app under the portal picker.

### `pelickan log`

Every request Pelickan makes to a portal is written, in plain text, to `requests.log` in the data folder, so you can see exactly what was asked. `pelickan log` shows the newest lines (`-n 100`), `--path` prints the file's location, `--clear` empties it. The level comes from `PELICKAN_REQUEST_LOG`: `minimal` (default: time, portal, API action, result, duration), `full` (adds the address without its query string, so search words and tokens are never written) or `off`. The file is trimmed to its newest half past 1 MB.

### Limits and safety

- A page of results asks for at most 1000 datasets, whatever `--limit` says; use paging for more.
- Text handed to an AI model is cut at a set size and flagged as truncated (`ckan::cap_text`), so a small local model copes.
- A pasted portal address that is on a private or local network (`localhost`, `192.168.x.x`, `10.x.x.x`, `*.local`, or a name that resolves to one) is refused, so a link can't make Pelickan probe your router or a cloud metadata service. Pass `--allow-private-network` if you really run a portal there.

### `pelickan search <query>`

Server search with `package_search`. Filters as `--filter field=value` (repeatable), `--bbox minx,miny,maxx,maxy`, `--since YYYY-MM-DD`, `--sort`, `--limit`, `--page`. `--local` searches the offline index instead and prints how much of the site it covers.

### `pelickan open <link-or-id>`

The smart box on the command line. Takes a portal link, an identifier matching the template's `identifiers` (`CR122290`), or a DOI, and prints the dataset as `show` does. With no single match it lists the best ones. `--get` then runs the preflight for the primary files.

### `pelickan cite <dataset>`

Prints a citation. `--format bibtex|ris|csl-json|text` (default from the template's `citation.formats`). `--copy` puts it on the clipboard.

### `pelickan packages <collection>`

Datasets in a collection: same paging, sort and filter options as `search`.

### `pelickan show <dataset>`

Metadata with template labels, then the files with size, format and host. `--fields all` shows every field.

### `pelickan preview <dataset> [file]`

Text preview: PDF text with page numbers, aligned tables, LAS headers and curves, archive listings, geometry summaries. `--page N`, `--rows A-B`. Fetches at most the preview cap (25 MiB) unless `--full`.

As built (0.3.5): with no file, it lists the dataset's files with their type, size and any host the portal doesn't list. `[file]` is the number `show` gives a file, or part of its name. It reads only what it needs, by range request where the host allows: a ZIP's (or XLSX's, DOCX's) file list from the end of the file, the first 25 rows of a CSV or TSV as an aligned table, the first 60 lines of a text file, an image's type and size, a PDF's version and page count. Nothing is saved. A host that sends only whole files is read only for files up to 8 MiB. `--json` prints the file list, or the file and its preview (`kind` is `archive`, `table`, `text`, `image`, `pdf` or `other`). A file on a host the portal doesn't list exits with code 5 and is not contacted. Given the path of a file on disk instead of a dataset, such as one Pelickan downloaded, it looks inside that file the same way, with no site needed. `--page`, `--rows`, `--full`, PDF text, LAS and geometry are not built yet.

### `pelickan get <target>`

Target is a file (`<dataset>/<file>`), a dataset, a collection (`--collection <slug>`) or a search (`--query <text>`, with optional `--filter field=value` and `--since YYYY-MM-DD`; it can be combined with `--collection`). A collection or search gets every file of every match, paging through the results at the site's page size: `pelickan get --site gsq --query "annual report" --formats pdf --dry-run` prints the plan (datasets, files, size, new hosts), and the same without `--dry-run` queues all of it. `--limit N` stops after N datasets. `--filter` narrows which datasets match; `--formats` narrows which files are taken from them. A dataset target fetches its primary files (`files.primary`); `--all` fetches every file and `--preset "Logs (LAS)"` uses a template preset. Runs the preflight: count, total size where known, free space, any new hosts. `--formats pdf,las` limits by format, `--dry-run` prints the plan, `--parallel N`, `--limit-rate 2M`. Interrupted gets resume on the next run.

**Choosing files and where they go** (built; see [the spec](specs/smart-bulk-and-viewers.md)). `--name GLOB` keeps files whose saved name matches (`*` any run, `?` one character, case-insensitive; repeatable), `--exclude GLOB` drops them, `--ext pdf,csv` keeps those extensions. All combine with `--formats`. `--to PATTERN` replaces the template's layout for this run, using the placeholders `{collection.slug}`, `{dataset.name}`, `{dataset.id}`, `{resource.format}`, `{file.name}`, `{file.stem}`, `{file.ext}`: `--to "{resource.format}/{dataset.name}/"` sorts by type, then dataset. A pattern starting with `/` names a folder outside the download root (its leading text with no `{` is taken literally). A trailing `/`, or a last segment without `{file.name}` or `{file.stem}`, appends `{file.name}`. Two files that land on one path get `-2`, `-3`. `--dry-run` shows every destination.

Every get writes its plan to a stored queue (`queue.db` in the data folder, SQLite) before it starts, and records how each file ends. If a long get is stopped, `pelickan queue run` picks up what is left without planning it again.

#### The `datapackage.json` beside your files

Every folder that receives a file gets a `datapackage.json` (a [Data Package](https://datapackage.org/)). Each file has an entry with its dataset title, portal page, licence, size, `sha256` and the day it was fetched, so the folder explains itself years later. Entries are added as files land, whatever the layout, and the file is plain JSON you own. Links are saved without query strings (no tokens). It is written best effort and never fails a download.

### `pelickan queue [list | run | clear]`

`queue` (or `queue list`) shows counts by state and the files that are not done: `queued`, `failed`, `needs you` (the portal wants a person) and `new host` (a host you have not allowed; run `pelickan get` on it to be asked). `queue run` gets everything still waiting, site by site, with `--parallel N`. `queue clear` forgets finished files, `queue clear --all` everything. `--site` limits any of them to one site.

A file whose portal asks for a person ([File fetch](architecture.md#file-fetch)) uses the desktop app's session for that site, or one set with `pelickan session set`. With neither, the get stops at that file with exit code 7. `--browser` instead opens each such file in the system browser and watches the download folder.

### `pelickan library [list | move | find | stop | forget]`

Libraries are the folders files are downloaded into ([Libraries](architecture.md#libraries)). `library` (or `library list`, `--json`) shows each with files done and total, size, free space on its drive and a status: ok, nearly full, not connected, or move didn't finish. `library move <library> <folder>` moves it into `<folder>` (it keeps its name there) and points the queue at the new place; with no folder it finishes a move that was cut short. `library find <library> <folder>` points a library at a folder you moved yourself, after checking its finished files are there. `library stop <library>` drops its files that are not done from the queue, and `library forget <library>` forgets it; neither deletes files. A library is named by its name, its path or its id.

`get` adds its download folder as a library and warns when the plan will not fit on the drive. When a drive gets nearly full (see [Large downloads](architecture.md#large-downloads)), downloads pause with the rest still queued and the command exits with code 6.

### `pelickan text [path]`

Planned. Extracts text from downloaded files into the library index, running OCR on pages with no text layer. With no path it works through everything not yet indexed. `--redo` re-runs OCR, `--lang <code>` sets the OCR language.

### `pelickan find <words>`

Planned. Searches the text of every downloaded file. Prints file, page and a snippet per hit; `--csv` for a spreadsheet, `--json` for scripts, `--open` to open the first hit at its page.

### `pelickan session`

```
pelickan session status [site]       whether a portal session is held, for which host, and when it was last accepted
pelickan session set <site>          read a Cookie header from stdin, copied from your own browser after clearing the portal's check
pelickan session clear <site>        forget it
```

Pelickan never fetches or solves the check itself. A session is sent only to the portal's API host, never to file hosts.

### `pelickan watch <collection>` / `pelickan unwatch <collection>`

Watch a collection for new or changed datasets. `--mirror` also keeps its files in sync. `pelickan watch --search <query>` (with the same filters as `search`, or `--bbox`) watches a saved search instead.

### `pelickan sync`

Refresh watched collections and fetch what mirroring calls for. Suitable for cron or a scheduled task: exits when done.

### `pelickan status`

Sites, watched collections, queue, cache and index sizes, paths.

### `pelickan template`

```
pelickan template init <url>         write a starting template from a probe
pelickan template lint <file>        validate (see Template schema reference)
pelickan template install <file|url> install, with the consent screen
pelickan template update [id]        check for and apply updates; sensitive changes ask
pelickan template publish-check <f>  run the registry's CI checks locally
```

### `pelickan ai`

```
pelickan ai connect openrouter       prints a sign-in URL, then reads the returned code
pelickan ai connect anthropic|openai|google|compatible
                                     reads a key from stdin (never from an argument, so it stays out of shell history)
pelickan ai connect local [--url]    finds Ollama or uses the given OpenAI-compatible URL
pelickan ai disconnect <provider>
pelickan ai status                   connected providers, models, per-site policy
```

### `pelickan ask <question>`

Runs Ask on the current site and prints the answer with citations and the steps taken. `--model`, `--max-files N`, `--max-tokens N`. It never downloads; `--get` turns the proposed download set into a `get` preflight that still needs confirmation (or `--yes`).

### `pelickan update`

Replaces the executable with the latest release when it was installed from the releases page. Installed by a package manager, it prints that manager's update command instead.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Success |
| 1 | General error |
| 2 | Usage error |
| 3 | Network or portal error (including "this portal is refusing automated clients") |
| 4 | Not found |
| 5 | Preflight declined or a new host not approved |
| 6 | Partial: some files in a get failed, or the drive got nearly full and the rest are still queued; details in the output |
| 7 | The portal wants a person to clear a check; run `pelickan session set` or use the desktop app, then rerun |
| 130 | Interrupted |

## TUI

![Dataset page in the TUI](images/tui-dataset.png)

The TUI has the same screens as the desktop app: site picker, collections, dataset list with a filter pane, dataset page, previews, downloads, Ask, help. Keys match the desktop app ([Product](product.md#keyboard-tui-and-cli)); `↵` is the main action on every screen, and `:` finds everything else (see [TUI keys](#tui-keys)). Mouse works where the terminal reports it. It runs over SSH and in Windows Terminal, and needs a terminal of at least 80×24.

As built: a Bubble Tea style look in Ratatui (rounded panels, a soft palette led by the site's `branding.accent`, a selection bar, format badges, braille spinners, progress bars, toasts). `/` searches the whole site from the home screen or within the current list; `tab` moves to the filter pane, where `␣` toggles a facet value; `g` gets the selected file, the ticked files or the selected dataset, `b` gets everything (every file of the dataset; on a dataset list, every match of the current search or collection across all pages, with the file count and size shown and a `y` to queue); `t` opens downloads; a file on a host the site does not list asks before downloading. Everything the TUI gets is written to the stored queue first, so it survives a restart: on start the TUI picks up files that were queued or interrupted (their `.part` files resume) and lists failed or waiting ones in the downloads panel, where `r` retries them, for any site. A file the portal wants a person to confirm shows "needs a person" with the `pelickan session set` command. `NO_COLOR` is honoured.

### TUI keys

Rules: `↵` does the main thing on every screen; `esc` always goes back; arrows and `hjkl` both move; there are no shifted letters; the footer shows only the four to six keys that matter on this screen; anything else is one step away in the command palette.

| Key | Does |
|---|---|
| `:` or `ctrl-k` | Command palette: every action that applies on this screen, with its key, filtered by fuzzy typing (`dl` finds Downloads). `↵` runs it. |
| `?` | Help: keys everywhere, then keys on this screen |
| `↵` `→` `l` / `esc` `←` `h` | Open or main action / back |
| `↑↓` `jk`, `PgUp` `PgDn` `Home` `End` | Move |
| `/` | Search the site, or within the list |
| `g` | Get the selected file, the ticked files or the selected dataset |
| `b` | Get everything: all files of the dataset, or every match of the search. On a search it opens the plan sheet: `n` names, `e` leave out, `t` types, `d` destination pattern, each with a live count and size; `↵` queues, `esc` cancels |
| `␣` `a` | Tick a file, tick all (dataset page); `␣` toggles a filter |
| `v` | Preview the selected file on a dataset page without getting it: an archive's files, a table's first rows, the start of a text file. `j` `k` scroll, `r` tries again, `esc` closes. In the downloads panel, `v` or `↵` looks inside a finished download the same way |
| `tab` | List and filter pane |
| `]` `[` | Next and previous page (`n` `p` still work) |
| `t` | Activity: running, needs attention, queued, done. `p` pause or carry on, `c` cancel, `r` retry (the selected file, or every one that needs it), `x` clear done. `a` adds a portal and `d` sets the default on the site list |
| `L` | Libraries: each download folder with files done, size and free space (read only; manage them with `pelickan library`) |
| `f` | Send feedback (a prefilled GitHub issue) |
| `q` `ctrl-c` | Quit |

Changed from v0.1.0: `G` is now `b` (also reachable as "Get everything" in the palette); `n`/`p` paging moved to `]`/`[`; the undocumented `s` on collections was dropped. The footer's right side is fixed: a quiet activity line (`⠋ 2 running · 14 queued`, shown only while downloads are active, or orange `needs you · 2 waiting`; `t` opens it) and `? help • : commands`. Actions live in one table (`tui/palette.rs`), so a new action is one entry plus its handler.

## Shared state

The terminal executable and the desktop app on one machine share the database and download folder. Only one process runs the download queue at a time: the other shows its progress and adds to it. Portal sessions are shared the same way, so a check cleared in the app covers the terminal too. Phones have no terminal form.

## crash and --safe

If Pelickan panics it saves an anonymous report in `crashes/` in the data folder. The next time you open the TUI it shows exactly what the report contains and asks whether to open it as a prefilled GitHub issue (nothing is sent until you submit it on GitHub). `pelickan crash` does the same on demand (`--print` just prints it). Details: [crash reports spec](specs/crash-reports.md).

`pelickan --safe` starts the TUI with defaults: the site picker, no stored queue resumed. It happens by itself after two crashes in a row, and says so.

## feedback

`pelickan feedback [bug|idea|portal|feedback]` opens a prefilled GitHub issue form in your browser (`--print` prints the link instead). It includes only the Pelickan version, OS, architecture and the portal id; nothing is sent until you submit the issue on GitHub. In the TUI press `f`; the desktop app and website footer have the same links.
