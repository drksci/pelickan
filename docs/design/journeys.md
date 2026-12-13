# User journeys: screen designs

Screen designs for Pelickan's main journeys on desktop, phone and terminal, generated with [Google Stitch](https://stitch.withgoogle.com) from the wireframes in [Product](../product.md) and the design system in [DESIGN.md](DESIGN.md). They are a visual reference for the Tauri apps and the Ratatui TUI; the behaviour is still specified by [Product](../product.md) and [Features](../features.md).

Each screen has a PNG in [screens/](screens/) and Stitch's HTML export (Tailwind, loads fonts and Tailwind from CDNs) in [html/](html/), which can seed the Tauri webview front end. The Stitch project, screen IDs and design-system IDs are in [stitch.json](stitch.json).

Example data throughout is the Geological Survey of Queensland (GSQ). Counts and names are illustrative.

## 1. First launch: pick a site and a folder

The only setup. A search box, featured templates with a verified or community badge, and "paste any portal address". On desktop, choosing a site opens the folder step inline; on a phone there is no folder to pick.

| Desktop | Phone |
|---|---|
| ![Site picker, desktop](screens/desktop/01-site-picker.png) | ![Site picker, phone](screens/mobile/01-site-picker.png) |

## 2. Browse a site

Collections with counts, what is new, what is watched or being fetched, and how big each is online and on disk. The search box is always in the same place. On a phone, swipe a row to watch it.

| Desktop | Phone |
|---|---|
| ![Site home, desktop](screens/desktop/02-site-home.png) | ![Site home, phone](screens/mobile/02-site-home.png) |

## 3. Search and filter

Searching inside a collection, with checkbox filters and counts: a left rail on desktop, a bottom sheet on a phone whose button shows the result count before it closes. Active filters show as removable chips. Ticking rows raises a "Get 2 reports" bar.

| Desktop | Phone: results | Phone: filter sheet |
|---|---|---|
| ![Dataset list, desktop](screens/desktop/03-dataset-list.png) | ![Dataset list, phone](screens/mobile/03-dataset-list.png) | ![Filter sheet, phone](screens/mobile/04-filter-sheet.png) |

## 4. Look at a dataset and preview a file

The dataset page puts About, the map footprint and the file list together; on a phone they are tabs so the files are one tap away. Preview shows the file without saving anything to the person's folder.

| Desktop: dataset | Desktop: preview | Phone: dataset |
|---|---|---|
| ![Dataset page, desktop](screens/desktop/04-dataset-page.png) | ![Preview, desktop](screens/desktop/05-preview.png) | ![Dataset page, phone](screens/mobile/05-dataset-page.png) |

## 5. Get files, and the download queue

Anything large asks first, with size, free space and where it goes. The queue opens over any screen (`t` on desktop, a tab on a phone).

When a portal wants a person to confirm before it hands out files (GSQ does), that site's files pause and an orange banner says so with the number of files waiting. **Confirm** opens a small window showing the portal's own check, with Pelickan's note that it never sees what is typed there. Once it passes, the window closes and every queued file carries on in the background, including files that Ask proposed. This is the session-reuse design from [Architecture](../architecture.md#file-fetch).

| Desktop: before a large get | Phone: before a large get |
|---|---|
| ![Preflight, desktop](screens/desktop/08-preflight.png) | ![Get sheet, phone](screens/mobile/06-get-sheet.png) |

| Desktop: downloads with the banner | Desktop: the confirm window | Phone: downloads |
|---|---|---|
| ![Downloads, desktop](screens/desktop/06-downloads.png) | ![Confirm you're a person, desktop](screens/desktop/07-confirm-person.png) | ![Downloads, phone](screens/mobile/07-downloads.png) |

The check inside the confirm window is a placeholder; the real window shows whatever the portal serves.

### 5b. Choose what to take, watch it, see it happen (planned)

For a series or a big search, the get opens a plan sheet instead of a bare confirm: **Which files** (type chips, a name pattern with "matches 61 of 212"), **Where** (folder and a destination pattern with a preview of the first three paths), **What format** (keep, or convert) and a summary. **Watch this** on the same sheet saves the choice as a watch with three toggles, Notify, Get new files and Mirror. **Activity** (the Downloads item becomes Activity, with Now, Queue, Watches and History; `a` in the terminal) shows running and queued downloads, scans and scheduled runs, with pause, retry and cancel. Details: [spec](../specs/smart-bulk-and-viewers.md). Mockups for these screens are not made yet.

## 6. Ask (optional AI)

Connecting is optional and shown only when the person opens Ask: OpenRouter sign-in, a local model (marked Private), or an API key, plus the per-site setting. An answer lists the steps the model took, cites files by row or page, and ends with a proposal the person can tick. Ask cannot start a get.

| Desktop: connect | Desktop: answer | Phone: answer |
|---|---|---|
| ![Ask connect, desktop](screens/desktop/09-ask-connect.png) | ![Ask answer, desktop](screens/desktop/10-ask-answer.png) | ![Ask, phone](screens/mobile/08-ask.png) |

## Shortcuts and pleasure paths

The screens above show the long way round. These show the short ones for people who already know something: an ID, a link, a place, a series. The reasoning, personas and click budgets are in [Personas and pleasure paths](personas.md).

**Returning or first-time user: Continue and Start here.** Last dataset, unfinished gets and news in watched searches, then featured searches the template chose.

| Desktop | Phone |
|---|---|
| ![Site home with Continue and Start here](screens/desktop/11-site-home-start.png) | ![Phone home](screens/mobile/09-home-start.png) |

**Smart box.** An identifier, link or DOI resolves to the dataset, with the interpretation shown as a chip the person can change.

| Desktop | Phone |
|---|---|
| ![Smart box, desktop](screens/desktop/12-smart-box.png) | ![Smart box, phone](screens/mobile/10-smart-box.png) |

**Dataset page, shortcut version.** The main file is pre-ticked and labelled, noise files are collapsed, and **Cite**, **Copy source line** and **Copy as code** are one click.

![Dataset page with primary file](screens/desktop/13-dataset-primary.png)

**Watch a search, and the basket.** A search with an area and a format becomes a watch; ticks across datasets collect in one basket with a preset and one **Get**.

![Saved search and basket](screens/desktop/14-saved-search-basket.png)

Generated examples invent some data (counts, thumbnails, the "LAS near Roma" area). The mockups also add a "Files / About" tab pair to the top bar of the last screen; follow DESIGN.md's top bar.

## Terminal

Mockups of the Ratatui TUI in the Bubble Tea / Lip Gloss style from [DESIGN.md](DESIGN.md#6-terminal-ratatui-theme), at 120 × 36. They are a visual target for the TUI in PR #4, not a pixel spec.

| Sites | Site home |
|---|---|
| ![TUI sites](screens/tui/01-sites.png) | ![TUI collections](screens/tui/02-collections.png) |

| Search with filters | Dataset |
|---|---|
| ![TUI datasets](screens/tui/03-datasets.png) | ![TUI dataset](screens/tui/04-dataset.png) |

| Downloads with the confirm banner | Ask pane |
|---|---|
| ![TUI downloads](screens/tui/05-downloads.png) | ![TUI ask](screens/tui/06-ask.png) |

### Notes for the TUI build

What to take from the mockups:

- The two-pane search screen: a `Filters` panel on the left with `[x]` checkboxes and counts, results on the right, and a `2 ticked · 14.8 MiB` status line.
- The dataset screen: `About` and `Where` side by side (the braille map of Queensland with a yellow dot), then `Files` with `✓` ticks, the zip's contents indented in dim, and `[got]` in green.
- The downloads overlay: a bordered warning box for the portal check with `c confirm in browser`, progress lines with braille spinner, bar, percent, bytes and time, and a session summary line.
- The Ask pane as the right third, with the list dimmed on the left, citations in yellow brackets, and `T tick these 3 files`.

Where the mockups stray from DESIGN.md or a real terminal, follow DESIGN.md:

- The portal-check box is drawn in yellow; it should be orange (`warn`), so it can't be mistaken for the accent.
- The downloads screen shows a mouse-style menu (`Sites Downloads Help`) in the header; keep the header to the pills.
- The window chrome (traffic lights, title bar) is the terminal's, not Pelickan's.

## Notes for the app build

- The app screens use the minimal, shadcn/ui-style system in [DESIGN.md](DESIGN.md). A few generated details still break its rules and should be built to the rules, not the picture: the tinted "+12" new pills (new is a yellow dot beside muted text), the tinted portal-check banner and the yellow swipe action on the phone home (a bordered row with an orange dot; a black or ghost action).
- "New" badges come out pink-red in some screens and the portal-check banner comes out yellow. Per DESIGN.md, new is a yellow pill with black text and the portal check is orange.
- The top bar differs between screens because each was generated on its own. Use the one in DESIGN.md: site switcher, search, Ask, Downloads with a count, help.
- Stitch invented some example data (basins, operators, other report types). Use the template's labels and real portal data.
- Fonts and Tailwind load from CDNs in the HTML exports. The app must bundle its fonts and CSS, because Pelickan makes no network requests except to portals and AI providers the person chose.

## Regenerating or extending

The designs were made with [stitch-skills](https://github.com/google-labs-code/stitch-skills) and the Stitch MCP server. To add a screen, open the Stitch project, pick the `Pelickan` (or `Pelickan TUI`) design system, and describe the screen's structure and content without colours or fonts; the design system supplies those. A Stitch API key belongs in the environment, never in this repository.
