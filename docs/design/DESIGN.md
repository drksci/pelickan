# Design System: Pelickan

**Stitch project:** [Pelickan](https://stitch.withgoogle.com/projects/12652747923012972028) (`12652747923012972028`)
**Design systems in Stitch:** `Pelickan Pelican` (desktop and mobile, light) and `Pelickan TUI Pelican` (terminal, dark). The earlier violet systems are still in the project but no longer used. IDs are in [stitch.json](stitch.json).

This file is the source of truth for how Pelickan looks. It is written so that it can be uploaded back to Stitch (`upload_design_md`) to prompt new screens, and so that the Tauri front end and the Ratatui TUI can take their tokens from one place. Where a generated screen in [Journeys](journeys.md) disagrees with this file, this file wins.

## 1. Visual theme and atmosphere

Crisp, high-contrast and scientific, in the colours of a pelican: white plumage, a yellow bill and pouch, black wing tips. Pelickan is a tool for geologists, analysts, students and journalists, so the interface stays quiet and lets data carry the page: lots of white, dense well-aligned tables, numbers in a monospace face so columns line up, and colour reserved for the brand mark, selection and state.

Yellow is the signature. It marks what is selected, focused, new or moving (progress), and it always carries black text. It is never used as text on white, where it can't be read. Black does the heavy lifting for text and primary buttons. The apps are light (white); the terminal is the same palette inverted (black), in the spirit of Charm's Lip Gloss.

## 2. Colour palette and roles

| Name | Hex | Role |
|---|---|---|
| Pelican yellow | `#FFC72C` | Brand accent. The logo mark, selection fill (with black text), "new" badges, focus rings, progress fill, the active-tab underline on dark |
| Ink black | `#111111` | Body text, headings, primary buttons (white text), the active-tab underline on light |
| Paper white | `#FFFFFF` | App background, cards, tables, sheets |
| Warm off-white | `#F7F6F2` | Top and footer bars, hovered and selected rows, filter rail |
| Stone | `#6B6862` | Secondary text, column headers, meta lines |
| Hairline | `#E6E3DC` | Borders and dividers |
| Green | `#1E9E5A` | Got / saved / synced / verified, "Private" tag on a local model |
| Attention orange | `#E8590C` | Needs the person: "confirm you're a person", waiting for a portal, paused |
| Red | `#D64545` | Failed gets, errors |

Yellow on white fails contrast for text, so a yellow element always has black text on it or sits next to black. Orange is kept for "needs you" because yellow already means "selected".

## 3. Typography

- **Geist** for all interface text and headings. Weights: 600 for page titles and dataset names, 500 for row titles and buttons, 400 for body.
- **JetBrains Mono** for anything a person might compare or copy: report IDs (`CR122290`), counts, sizes (`4.2 MiB`), dates in tables, paths (`~/Documents/Pelickan/GSQ`), file-type chips and keyboard hints. Column headers are mono, uppercase, with wide letter-spacing.
- Sizes: page title 24/32, section title 16/24, body 14/20, table and meta 13/18, mono hints 12/16. Phone body text is 16.

## 4. Component styling

- **Buttons.** Primary: black fill, white text, 8 px radius. Accent (one per screen at most, for example "Tick these 3 files"): yellow fill, black text. Secondary: white with a 1 px hairline border. The download verb is always "Get" and the primary button says what it will do: "Get all 7", "Get 2 files · 6.2 MiB", "Get 22 GiB".
- **Search field.** Always top centre on desktop and top of every list on a phone. 8 px radius, 1 px border, a `/` key-hint chip on the right on desktop. Placeholder carries the count: "Search 104,806 reports…".
- **Tables.** White card with a 1 px hairline border and 8 px radius; 52 px rows on desktop with a hairline between rows; mono numeric columns right-aligned. Relative size is shown with a thin yellow bar under the count, not a separate column.
- **Status marks.** `◉` watching (black), `↓` getting (green), yellow `+12` pill with black text for new, green "got" / "Saved" pill, orange dot for waiting. In the TUI these are bracketed text: `[new +12]`, `[watching]`, `[got]`.
- **Chips.** File types as small mono outline chips (`PDF`, `LAS`, `XLSX`, `ZIP`), 6 px radius. Active filters as removable chips with `×`.
- **Filters.** Checkboxes with right-aligned mono counts. A left rail on desktop; a bottom sheet on a phone whose confirm button carries the result count ("Show 214 reports").
- **Progress.** 4 px rounded bar, yellow fill on a hairline-grey track, with percent, bytes and time left in mono. Paused bars go grey; failed rows show red text and a Retry button.
- **Banners.** The "confirm you're a person" banner is an orange-tinted card with an orange `Confirm` button, one sentence of why, and the count of waiting files. It is the only orange call to action in the app.
- **Sheets and dialogs.** Dialogs 560 to 640 px wide, centred over a 40 % black scrim. Right-side drawers (Downloads, Ask) 520 to 560 px. On a phone both become bottom sheets with a grab handle.
- **Keyboard footer.** Desktop screens end in a slim status bar: state on the left ("Checked 4 min ago · next check in 11 min"), key hints on the right (`↵ open  ␣ watch  g get`).
- **Elevation.** Flat. Hairline borders do the work; shadows only under floating sheets and dialogs, soft and wide.

## 5. Layout principles

- Desktop: one content column up to 1280 px wide with a 24 px gutter, a fixed top bar (site switcher, search, Ask, Downloads, help) and an optional left rail for filters or an outline. Breadcrumbs for the drill-down: `GSQ › Well completion report`.
- Phone: one column, 16 px gutter, every target at least 44 pt, bottom tab bar (Browse, Ask, Downloads, Sites). "Get" is a full-width button fixed to the bottom of the dataset page and the preview.
- Tablet in landscape and any window 900 pt or wider uses the desktop layout with touch-sized targets.
- Words on screen: Collection → Dataset → File by default, renamed by the site's template (GSQ: Report type → Report → File). Never "CKAN", "API", "facet" or "Solr".

## 6. Terminal (Ratatui) theme

The TUI mockups in [Journeys](journeys.md#terminal) use the pelican palette inverted, on a 24-bit terminal. This replaces the violet palette in `style.rs` in PR #4.

One value for each role of the `Theme` struct in `style.rs`:

| `Theme` role | Hex | Used for |
|---|---|---|
| `ink` | `#0E0E0E` | Background; text on yellow and white pills |
| `surface` | `#1C1B19` | Selected row, panel fill |
| `text` | `#F5F5F0` | Body text |
| `dim` | `#8C8A84` | Secondary text, hint words, host name |
| `faint` | `#3A3936` | Unfocused borders, dimmed panes, hint separators |
| `accent` | `#FFC72C` | Pelican yellow: `◆ pelickan` pill, selection bar, focused border, keys in hints, bars, progress fill, `[new]` |
| `accent2` | `#FFE08A` | Pale yellow highlight: search input text, citations, sparkline peaks |
| `soft` | `#F5F5F0` | Selected row text (bold), site-name pill background, `[watching]` |
| `good` | `#3DD68C` | `[got]`, done, private |
| `warn` | `#FF8A3D` | Orange, not amber, so it can't be mistaken for the yellow accent: portal check, paused |
| `bad` | `#FF5F5F` | Failed |

- Rounded box drawing (`╭ ╮ ╰ ╯`) with the panel title inset in the top border: `╭─ 57 report types ─╮`. Focused panel border in yellow, others faint.
- Header: `◆ pelickan` pill (yellow background, black text), then the site name pill (white background, black text), then the host in dim.
- Selection: a yellow `▌` in the left gutter and the row in bold white on surface. No full-row inverse video.
- Bars: yellow block characters (`█▉▊▋▌▍▎▏`) for relative counts; `━━━━───` progress with a yellow fill and percent; braille spinners (`⠋⠙⠹⠸`); sparklines (`▁▂▃▅▇`).
- Status as bracketed text: `[new +12]` yellow, `[got]` green, `[watching]` white.
- Footer: key in yellow, word in dim, separated by faint `•`.
- `NO_COLOR` and `--no-color` drop every colour; the layout must still read with box drawing and brackets alone.
