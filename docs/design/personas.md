# Personas and pleasure paths

Who uses open data portals, what each of them is trying to do, and the shortest path Pelickan can give them. This page drives three things: what the app anticipates, what a site template can declare so the app is already good on that portal, and which screens exist. Changes it caused are in [Product](../product.md), [Features](../features.md), [Template schema](../template-schema.md) and the [journey screens](journeys.md).

Personas are working models, not research. Treat them as hypotheses to check with real users of GSQ and data.gov.au.

## Rules for a pleasure path

1. **Start from intent, not structure.** The first thing a person has is a name, an ID, a place, a topic or a link. The search box takes all of them and jumps straight there ([Smart box](#the-smart-box)).
2. **Anticipate, then let the person undo.** Pre-tick the file most people want, remember the folder and the filters, resume the last thing. Never ask a question the app can answer from what it already knows.
3. **Click budget.** Each journey below has a budget counted in deliberate actions (a tap, a click, a key, a typed word). A feature that blows the budget is redesigned, not documented.
4. **One primary action per screen**, always the same verb ("Get"), and the screen says what it will do before it does it.
5. **Show the data, not the plumbing.** First-page thumbnails, a table peek, the footprint on a map; never a bare list of file names.
6. **A template does the portal-specific work once**, so every later user gets the shortcut: which file is "the report", what an ID looks like, which searches are worth starting from.

## Personas

### 1. Librarian or archivist: "complete the series"

Collects, preserves and catalogues. Wants every item in a series (every annual report, every issue of a journal), the metadata with it, a citation they can trust, and a record that nothing was missed.

- **Entry point:** a series name or a collection, rarely one item.
- **Needs:** sort by number or year; "everything in this series" as one action; folder layout by series and year; a manifest of what was fetched with checksums; citations in library formats (RIS, BibTeX); "what is new since I last synced"; the licence on every item.
- **Fears:** silent gaps, renamed files, losing the provenance.
- **Today's friction:** a whole-series get exists for a collection, but a series that is a slice of a collection (the Mining Journal issues) needs a search then a get; no manifest by default; no RIS.

### 2. Researcher or student: "find it, cite it, use it"

Looking for data on a topic, wants to know quickly whether it is usable, then wants it in R, Python, Excel or a reference manager.

- **Entry point:** a topic, a place, sometimes a DOI or a paper's data-availability link.
- **Needs:** licence and date visible in the list; preview as a table with a column summary; the open file in the right tool; "cite this" in the format their manager takes; a link or snippet that reproduces the download; a way to save the search and be told when it grows.
- **Fears:** using data they may not be allowed to cite or reuse; getting the wrong version.
- **Today's friction:** BibTeX only; no snippet; watch applies to collections, not to a search.

### 3. Industry professional (geologist, consultant, engineer): "everything near here"

Works to a lease, permit, well or map sheet. Knows the identifier of what they want and the formats they can use.

- **Entry point:** an ID (`CR122290`, a permit number), a place, or a tenement.
- **Needs:** type the ID and land on it; draw or enter an area and see only what is inside; see only the formats their software opens (LAS, PDF, shapefile); "get all logs in this area" in one step; a folder per well; an alert when something new lands in a saved area.
- **Fears:** missing a late-lodged report; downloading gigabytes of the wrong thing.
- **Today's friction:** area filter exists but cannot be saved or watched; no ID shortcut; the "report" file has to be picked by hand each time.

### 4. Journalist or analyst on a deadline: "what is the answer, and where did it come from"

Wants to look, confirm, quote, and link to the source in minutes.

- **Entry point:** a topic or a fact to check; often arrives with a portal link.
- **Needs:** paste a portal link and land on it; a table peek with sorting and a "copy as CSV"; the source link, licence and update date ready to paste; "what changed this week".
- **Fears:** a stale figure; no clean source line.
- **Today's friction:** no link handling; no one-click source line.

### 5. Curious member of the public: "I just want to see what is there"

Non-technical, possibly on a phone, no vocabulary for the portal.

- **Entry point:** a topic word or just "show me".
- **Needs:** a start that shows something interesting without typing; plain words; no setup; the ability to look without saving.
- **Fears:** being asked for something they do not understand.
- **Today's friction:** the site home is a list of collection names; no starting points.

### 6. Developer or data scientist: "get it into a pipeline"

Scripts it, mirrors it, wants stable output.

- **Entry point:** a collection or a saved search; the CLI.
- **Needs:** the same search as a command; JSON output; a mirror that only fetches changes; DataStore rows as CSV; an exit code that says what happened.
- **Today's friction:** covered by the CLI; missing is "copy this view as a command".

### 7. Portal staff or template author: "make my portal pleasant"

Wants the portal to feel designed for its audience without writing code.

- **Needs:** declare what an ID looks like, which file is the main one, which searches to feature, which formats to hide; see the result live; get a lint report that says what is missing.
- **Today's friction:** the template can describe structure but not intent.

## Journeys and click budgets

Counted from a site already chosen; "first time" includes the one-off folder prompt on desktop and the portal check where the template declares one. A typed word counts as one action.

| Persona and task | Budget | Path |
|---|---|---|
| Professional: get a known report | 3 | Type `CR122290` in the smart box → the dataset opens with the report PDF pre-ticked → **Get** |
| Professional: all logs in an area, kept current | 5 | Open **Where** → draw or paste coordinates → pick the **Logs (LAS)** preset → **Get** → **Watch this search** |
| Librarian: the whole Mining Journal series | 4 | Pick the **Mining Journal** starter → **Get series** → confirm folder and size → **Keep in sync** |
| Researcher: judge, cite, use one dataset | 4 | Search → open → **Preview** shows the table with column summary → **Cite ▾ RIS** (or **Copy as code**) |
| Journalist: confirm a fact from a link | 2 | Paste the portal link → Pelickan opens that dataset in the table peek → **Copy source line** |
| Public: see what is there | 1 | Open the site → a **Start here** strip of featured searches → tap one |
| Anyone, returning | 1 | Open the app → **Continue** shows the last dataset, unfinished gets and new items in watched searches → tap |
| Developer: reproduce a view | 1 | **Copy as command** on any list or search |
| Any first time with a challenged portal | +2 | Banner → **Confirm** (once per session, then background) |

## The smart box

One field, always in the same place, that resolves in this order and shows the interpretation before it acts:

1. **A portal link** (dataset, resource, collection, group, search) of a known site: open that thing in Pelickan. A link for a portal with no template offers to add the site.
2. **An identifier** matching the template's `identifiers` patterns (GSQ: `CR` plus digits; a permit number): open the dataset if one matches, else show the best matches.
3. **A DOI** or a citation-looking string: resolve to the dataset if the portal records it.
4. **A command** (`get`, `watch`, `sites`) from the command palette on desktop.
5. **Words:** search, with type-ahead from the portal's autocomplete and recent searches, and the usual filters offered as suggestions ("PDF only", "this year").

The result of each interpretation is a chip the person can change, so a wrong guess costs one tap, not a restart.

## What the app anticipates

| Anticipation | How | Undo |
|---|---|---|
| The main file of a dataset | Pre-tick the files that match the template's `files.primary` rule, else the largest document | Untick; **Get all** is a separate button |
| Noise files | Collapse files that match `files.hide` (thumbnails, metadata XML, `.prj`) under "Other files" | Expand |
| Folder and filters | Reuse the last folder per site and the last preflight filters per collection | Change in the preflight |
| Formats the person cares about | After the same format is chosen three times, offer it as the default filter for that site | Dismiss once and it stops |
| Where they left off | **Continue** strip on the site home: last dataset, unfinished gets, new items in watched searches | Dismiss an item |
| What is new | New badge counts per watched collection and per watched search | Mark seen |
| Small gets | Under the preflight threshold, **Get** starts immediately and shows a toast with **Undo** and **Open folder** | Undo cancels and removes |
| Sign-in or person checks | If the template declares `files.session`, prompt **before** the first get is queued, not after it stalls | Later |
| Phone limits | **Wi-Fi only** on, mobile gets pre-warned about size | Setting |
| Licence | Shown in the list, filterable, and copied into the source line and citation | None needed |

## Presentation: beautiful, engaging, focused

- **Thumbnails over names.** Rows show the first page of a PDF, a footprint mini-map, or a sparkline of table size, once the preview cache has it. Cached thumbnails are fetched lazily and never block a list.
- **One focus per screen.** The dataset page leads with the title, the source line and one primary button; About, Where and All fields are secondary and collapsed on a phone.
- **Calm density.** Mono numerals in tables, generous row height, hairline rules, colour only for state ([DESIGN.md](DESIGN.md)).
- **Empty and loading states do work.** A new site shows the **Start here** strip and skeleton rows from the cache's first page, never a blank panel. A search with no results suggests the nearest filter to drop.
- **Motion that explains.** A row slides into the download tray on **Get**; a watched item gently lifts when it has news. Nothing loops.
- **Words.** The template's nouns everywhere; "Get", "Watch", "Keep in sync"; no portal jargon.

## Template support

Everything above the pleasure line has to be declarable by a template, so a portal that did the work once benefits every user. The new keys are in [Template schema](../template-schema.md) (marked **new**) and the GSQ example in [Site templates](../templates.md#worked-example-for-gsq):

| Capability | Template key |
|---|---|
| ID shortcut | `identifiers` |
| Which file is the report; which are noise | `files.primary`, `files.hide` |
| Named get bundles ("Report PDFs", "Logs (LAS)") | `files.presets` |
| Featured searches and a series | `starters` (each with a query, filters, sort and optional `series: true`) |
| Type-ahead source | `search.suggest` |
| Search defaults when a query is typed | `search.sortWhenQuery` |
| Group a long list (by year) | `datasets.groupBy` |
| Licence shown in lists | `datasets.columns` accepts `license` |
| Citation formats | `citation.formats` |
| Portal link patterns the app should claim | `links` |

A portal with no template gets sensible probed defaults for each (largest document as primary, licence column when the portal has licences, type-ahead from `package_autocomplete`), so the shortcuts degrade rather than vanish.

## Screens added

Generated in Stitch from the pelican design system; see [journeys](journeys.md#shortcuts-and-pleasure-paths): site home with **Start here** and **Continue**, the smart box with its interpretation chip, the dataset page with the primary file pre-ticked and **Cite** and **Copy as code**, a saved-search watch, and a basket for ticking across datasets.

## Open questions

- Are the click budgets right for each persona, and which ones would real GSQ users contest?
- Should the app ask "what brings you here?" once, or infer from use? This page assumes infer, with **Start here** as the explicit route.
- Basket across sites: only within one site for now.
- Thumbnails: generating them costs a range fetch per file; should they be off on metered connections? Assumed yes.
