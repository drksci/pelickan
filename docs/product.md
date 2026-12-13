# Product

## Idea

geobambi is a good browser for one CKAN portal, usable by people who live in a terminal. Pelickan keeps everything geobambi does and changes two things:

1. It is a desktop app with a normal window, mouse and file dialogs, for people who have never opened a terminal. The keyboard paths and the CLI stay, so nobody who uses geobambi today gets slower.
2. Everything geobambi hardcodes about the Geological Survey of Queensland (GSQ) moves into a **site template**: a small declarative file that says how one CKAN portal is organised and how to present it. Templates can be published, so the next portal needs a config file and no new code. A portal with no template still works from its bare URL.

A template is a lens on a site, with no state of its own. Watches, downloads and tokens belong to the user and the site URL, so swapping or updating a template loses nothing.

## Who it is for

| Person | What they want | What they must never need |
|---|---|---|
| Geologist, analyst, student, journalist (non-technical) | Find the reports or tables for a place or topic, look before downloading, end up with files in a folder | The words "CKAN", "API", "facet", "Solr" |
| Regular user of one portal | Be told when something new lands in the collections they follow; keep a local mirror current | Re-running searches by hand |
| Power user (today's geobambi user) | Keyboard for everything, scripting from a CLI, same data and cache as the GUI | The mouse |
| Template author (portal staff, or one keen user) | Make their portal pleasant for everyone else in an afternoon | Writing code |

## Words on screen

CKAN's nouns are *organization/group*, *package* and *resource*. geobambi says *collection*, *package* and *file*. Pelickan's defaults are **Collection → Dataset → File**, and a template may rename them (GSQ: report type → report → file). "Get" stays as the verb for download, because geobambi users know it and it is short.

## Path from first launch to having the data

1. **Pick a site.** First launch shows a search box and a few featured templates. The user picks "Geological Survey of Queensland", or pastes any portal address.
2. **Pick a folder.** One prompt, with a sensible default (`Documents/Pelickan/<site>`), as in gsq-sync's setup screen. This is the only setup.
3. **Browse.** The site home lists collections with counts, what is new, and how big each is. No waiting: cached data shows first, then refreshes in place.
4. **Search and filter.** One search box at the top, always. On the home screen it searches the whole site; inside a collection it searches that collection, with a one-click "search everywhere instead". Filters sit in a left rail as checkboxes with counts.
5. **Drill down.** Collection → dataset list → dataset page → file. Each level is a breadcrumb; Back always works.
6. **Preview.** Click a file to see it: PDF pages, a table, an image, a map, a well log. Nothing is saved to the user's folder by previewing.
7. **Get.** "Get" on a file, a ticked set of files, a whole dataset, or a whole collection. Anything large asks first and shows size, free disk space and where it will go.
8. **Keep current.** "Watch" a collection to be told about new and changed datasets. "Keep in sync" turns a watched collection into a mirror that only fetches what changed.

## Screens

Numbers in the wireframes are illustrative.

**Site picker (first launch, and `Cmd/Ctrl+O` later)**

```
┌ Pelickan ─────────────────────────────────────────────────────────────┐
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
│  Your portal isn't listed? Paste its address. Pelickan works with     │
│  any CKAN site, template or not.                                     │
└──────────────────────────────────────────────────────────────────────┘
```

**Site home (geobambi's catalogue)**

```
┌ GSQ ▾ │ [ /  Search 104,806 reports…                ] │ Downloads 2 │ ? ┐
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

**Dataset list with filters (geobambi's packages view, plus server search and facets)**

```
┌ GSQ › Well completion report │ [ /  cameron                    × ] │ … ┐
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

**Dataset page (geobambi's detail rail, promoted to a page)**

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

**Downloads (geobambi's tasks modal; opens over any screen with `t`)**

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

**Before a large get (gsq-sync's preflight)**

```
┌ Get "Mining journal"? ───────────────────────────────────────────────┐
│ 1,930 reports · 5,412 files · 22 GiB                                 │
│ Save to   ~/Documents/Pelickan/GSQ/mining-journal         [ Change ]  │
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
│ This template lets Pelickan contact:                                  │
│   data.example.org           (catalogue)                             │
│   files.example-cdn.net      (file downloads)                        │
│ It cannot run code, read your files, or see tokens for other sites.  │
│                                        [ Cancel ]  [ Add template ]  │
└──────────────────────────────────────────────────────────────────────┘
```

## Keyboard and CLI

Every action has a visible button and a key. geobambi's keys carry over as defaults: `/` search, arrows, `→`/`↵` open, `←`/`Esc` back, `Space` watch (or tick, on files), `g` get, `t` tasks, `?` help, `r` refresh all, `R` refresh this collection, `1/2/3` sort, `Tab` cycle filter tabs, `[` `]` zoom, `n`/`p` page, `x` cancel, `Home`/`End`. `Cmd/Ctrl+K` adds a command palette that lists every action with its key.

One deliberate change: in geobambi `↵` on the catalogue means "get collection" and on packages means "preview". In Pelickan `↵` always opens and `g` always gets.

The CLI is the same binary's core without a window. geobambi's commands keep their names and gain `--site` and `--json`:

```
pelickan sites            list | add <url|template-id> | remove
pelickan list             collections for a site          (geobambi: list)
pelickan search <q>       server search, --local for the offline index
pelickan packages <coll>  datasets in a collection        (geobambi: packages)
pelickan show <dataset>   metadata and files
pelickan preview <file>   text preview in the terminal    (geobambi: preview)
pelickan get <target>     file, dataset or collection     (geobambi: get/download)
pelickan watch <coll>     / unwatch                       (geobambi: watch)
pelickan sync             refresh and fetch for watched   (geobambi: sync/refresh)
pelickan status           counts, sizes, paths            (geobambi: status)
pelickan template         init <url> | lint | install | update | publish-check
```
