# User guide

A tour of the terminal app, using the Geological Survey of Queensland portal. Everything here works the same on any portal; only the names change, because each portal's template renames collections and datasets in its own words (on GSQ: report types and reports).

## 1. Pick a portal

![Site picker](images/tui-sites.png)

`pelickan` opens on the site picker. `↵` opens a portal, `d` makes it the default for next time, `a` adds another by address. Pelickan remembers the last portal you used and opens straight into it next time; `esc` from the home screen brings you back here.

## 2. Browse collections

![Report types on GSQ](images/tui-collections.png)

The home screen lists the portal's collections with how many datasets each holds, biggest first, with a bar to compare them at a glance. Move with `↑ ↓` (or `j k`, `PgUp PgDn`, `Home End`) and open one with `↵`.

## 3. Find what you want

![Search results with filters](images/tui-search.png)

`/` searches. On the home screen it searches the whole portal; inside a list it searches that list. The filter pane on the left shows counts for each file type (and any other filter the template defines): `tab` moves into it, `␣` toggles a value, `c` clears. `n` and `p` page through long lists.

## 4. Open a dataset

![A dataset and its files](images/tui-dataset.png)

`↵` on a dataset shows its details, as the template labels them, and its files with sizes. `␣` ticks a file, `a` ticks them all, and `o` shows the dataset's page on the portal.

## 5. Get files

`g` gets: the selected file, the ticked files, or (from a list) the whole dataset. `b` gets every file of the dataset (from a list, every match). `:` opens a command palette with every action. Files land in your download folder in a tidy layout, such as `gsq/<report type>/<report id>/<file>`, and interrupted downloads resume.

![Downloads](images/tui-downloads.png)

`t` opens downloads at any time: progress, rate, time left and session totals. `r` retries a failed file and `x` cancels. If a file is on a host the portal's template does not list, Pelickan asks before fetching it. If the portal wants a person to confirm first, the file waits with "needs a person"; see [Getting started](getting-started.md#when-a-portal-asks-are-you-a-person).

## 6. Keys

| Key | Does |
|---|---|
| `↵` `→` `l` | Open |
| `esc` `←` `h` | Back |
| `↑` `↓` `j` `k` | Move |
| `/` | Search the portal, or within a list |
| `tab` | Move between the list and the filters |
| `␣` | Tick a file, or toggle a filter |
| `a` | Tick all files; on the site picker, add a portal |
| `g` / `b` | Get the selection / everything (every file, or every match) |
| `n` `p` | Next and previous page |
| `t` | Downloads |
| `r` | Refresh; in downloads, retry |
| `o` | Open the dataset's page on the portal |
| `?` | Help |
| `q` `ctrl-c` | Quit |

The desktop and phone apps will use the same keys where there is a keyboard ([Product](product.md#keyboard-tui-and-cli)).

## Coming next

Getting a whole series in one step, searching the text of every page you have downloaded (with OCR for old scans), watching collections and asking questions in plain language are designed and on the [roadmap](roadmap.md). The [Use cases](use-cases.md) page shows how they fit together.
