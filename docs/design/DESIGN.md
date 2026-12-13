# Design System: Pelickan

**Stitch project:** [Pelickan](https://stitch.withgoogle.com/projects/12652747923012972028) (`12652747923012972028`)
**Design systems in Stitch:** `Pelickan` (desktop and mobile, light) and `Pelickan TUI` (terminal, dark). IDs are in [stitch.json](stitch.json).

This file is the source of truth for how Pelickan looks. It is written so that it can be uploaded back to Stitch (`upload_design_md`) to prompt new screens, and so that the Tauri front end and the Ratatui TUI can take their tokens from one place. Where a generated screen in [Journeys](journeys.md) disagrees with this file, this file wins.

## 1. Visual theme and atmosphere

Calm, precise and scientific. Pelickan is a tool for geologists, analysts, students and journalists, so the interface stays quiet and lets data carry the page: generous whitespace around dense, well-aligned tables, numbers in a monospace face so columns line up, and colour reserved for state (new, watching, got, waiting, failed). Nothing reads as marketing.

The desktop and mobile apps and the terminal app share one identity in the spirit of Charm's Lip Gloss: a soft electric violet accent, a pink highlight used sparingly, and mint for "done". The apps are light by default; the terminal is dark. A dark theme for the apps uses the terminal palette in section 6.

## 2. Colour palette and roles

Brand colours (the same values as `crates/pelickan-cli/src/style.rs`):

| Name | Hex | Role |
|---|---|---|
| Electric violet | `#7D56F4` | Brand accent. Selection bars, focus rings, the "◆ pelickan" pill, progress fills, links in the TUI |
| Deep violet (Stitch `primary`) | `#673DDD` | Primary buttons and active tabs on light backgrounds, where `#7D56F4` is too light for white text at small sizes |
| Highlight pink | `#F25D94` | "New" counts (`+12`), citations in Ask. Never for buttons |
| Mint | `#04B575` | Got / saved / synced / verified, "Private" tag on a local model |
| Amber | `#F5A524` | Needs the person: "confirm you're a person", waiting for a portal, paused |
| Soft red | `#FF5F5F` | Failed gets, errors. On light backgrounds use Stitch `error` `#A8364B` for text |

Neutrals on light (from the generated Stitch theme):

| Name | Hex | Role |
|---|---|---|
| Lavender paper | `#FDF8FF` | App background and surface |
| White | `#FFFFFF` | Cards, tables, sheets (`surface-container-lowest`) |
| Mist | `#F7F1FF` / `#F1EBFF` | Toolbars, footers, selected rows (`surface-container-low` / `surface-container`) |
| Ink violet | `#332C59` | Body text (`on-surface`) |
| Dusk | `#615989` | Secondary text, column headers (`on-surface-variant`) |
| Haze | `#B5ABE1` | Hairline borders and dividers (`outline-variant`) |

Stitch generated a full Material-style tonal set from these seeds; the complete list is in the `tailwind.config` of every file under [html/](html/).

## 3. Typography

- **Geist** for all interface text and headings. Weights: 600 for page titles and dataset names, 500 for row titles and buttons, 400 for body.
- **JetBrains Mono** for anything a person might compare or copy: report IDs (`CR122290`), counts, sizes (`4.2 MiB`), dates in tables, paths (`~/Documents/Pelickan/GSQ`), file-type chips and keyboard hints. Column headers are mono, uppercase, with wide letter-spacing.
- Sizes: page title 24/32, section title 16/24, body 14/20, table and meta 13/18, mono hints 12/16. Phone body text is 16.

## 4. Component styling

- **Buttons.** Primary: deep violet fill, white text, 8 px radius. Secondary: white with a 1 px haze border. The download verb is always "Get" and the primary button says what it will do: "Get all 7", "Get 2 files · 6.2 MiB", "Get 22 GiB".
- **Search field.** Always top centre on desktop and top of every list on a phone. 8 px radius, 1 px border, a `/` key-hint chip on the right on desktop. Placeholder carries the count: "Search 104,806 reports…".
- **Tables.** White card with a 1 px haze border and 8 px radius; 52 px rows on desktop with a hairline between rows; mono numeric columns right-aligned. Relative size is shown with a thin violet bar under the count, not a separate column.
- **Status marks.** `◉` watching (violet), `↓` getting (mint), pink `+12` pill for new, mint "got" / "Saved" pill, amber dot for waiting. In the TUI these are bracketed text: `[new +12]`, `[watching]`, `[got]`.
- **Chips.** File types as small mono outline chips (`PDF`, `LAS`, `XLSX`, `ZIP`), 6 px radius. Active filters as removable chips with `×`.
- **Filters.** Checkboxes with right-aligned mono counts. A left rail on desktop; a bottom sheet on a phone whose confirm button carries the result count ("Show 214 reports").
- **Progress.** 4 px rounded bar, violet fill on a mist track, with percent, bytes and time left in mono. Paused bars go pale violet; failed rows show red text and a Retry button.
- **Banners.** The "confirm you're a person" banner is an amber-tinted card with an amber `Confirm` button, one sentence of why, and the count of waiting files. It is the only amber call to action in the app.
- **Sheets and dialogs.** Dialogs 560 to 640 px wide, centred over a 40 % violet-tinted scrim. Right-side drawers (Downloads, Ask) 520 to 560 px. On a phone both become bottom sheets with a grab handle.
- **Keyboard footer.** Desktop screens end in a slim status bar: state on the left ("Checked 4 min ago · next check in 11 min"), key hints on the right (`↵ open  ␣ watch  g get`).
- **Elevation.** Flat. Hairline borders do the work; shadows only under floating sheets and dialogs, soft and wide.

## 5. Layout principles

- Desktop: one content column up to 1280 px wide with a 24 px gutter, a fixed top bar (site switcher, search, Ask, Downloads, help) and an optional left rail for filters or an outline. Breadcrumbs for the drill-down: `GSQ › Well completion report`.
- Phone: one column, 16 px gutter, every target at least 44 pt, bottom tab bar (Browse, Ask, Downloads, Sites). "Get" is a full-width button fixed to the bottom of the dataset page and the preview.
- Tablet in landscape and any window 900 pt or wider uses the desktop layout with touch-sized targets.
- Words on screen: Collection → Dataset → File by default, renamed by the site's template (GSQ: Report type → Report → File). Never "CKAN", "API", "facet" or "Solr".

## 6. Terminal (Ratatui) theme

The TUI mockups in [Journeys](journeys.md#terminal) use this palette on a 24-bit terminal. It matches `style.rs` already in PR #4.

| Role | Hex |
|---|---|
| Ink (background) | `#1A1724` |
| Surface (selected row, panels) | `#262233` |
| Text | `#E6E1F0` |
| Dim (secondary text, hints) | `#8A849A` |
| Faint (borders, dimmed panes) | `#4A4558` |
| Accent / accent 2 / good / warn / bad | `#7D56F4` / `#F25D94` / `#04B575` / `#F5A524` / `#FF5F5F` |

- Rounded box drawing (`╭ ╮ ╰ ╯`) with the panel title inset in the top border: `╭─ 57 report types ─╮`. Focused panel border in violet, others faint.
- Header: `◆ pelickan` pill (violet background, ink text), then the site name pill (light violet background), then the host in dim.
- Selection: a violet `▌` in the left gutter and the row in bold light violet on surface. No full-row inverse video.
- Bars: block characters (`█▉▊▋▌▍▎▏`) for relative counts; `━━━━───` progress with percent; braille spinners (`⠋⠙⠹⠸`); sparklines (`▁▂▃▅▇`) for throughput.
- Footer: key in violet, word in dim, separated by faint `•`.
- `NO_COLOR` and `--no-color` drop every colour; the layout must still read with box drawing and brackets alone.
