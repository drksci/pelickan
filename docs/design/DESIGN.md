# Design System: Pelickan

**Stitch project:** [Pelickan](https://stitch.withgoogle.com/projects/12652747923012972028) (`12652747923012972028`)
**Design systems in Stitch:** `Pelickan Minimal` (desktop and mobile, light) and `Pelickan TUI Pelican` (terminal, dark). Earlier systems are still in the project but no longer used. IDs are in [stitch.json](stitch.json).

This file is the source of truth for how Pelickan looks. It is written so that it can be uploaded back to Stitch (`upload_design_md`) to prompt new screens, and so that the Tauri front end and the Ratatui TUI can take their tokens from one place. Where a generated screen in [Journeys](journeys.md) disagrees with this file, this file wins.

## 1. Visual theme and atmosphere

Sleek, modern and quiet, in the manner of [shadcn/ui](https://ui.shadcn.com): neutral surfaces, thin borders, small type, generous whitespace and almost nothing decorative. Less is more. Pelickan is a tool for geologists, analysts, librarians, students and journalists, so the interface gets out of the way and lets the data carry the page.

The pelican is in the details, not the surfaces: **pelican yellow is the single accent**, used sparingly for the logo mark, the focus ring, progress and the selected item. Everything else is black, white and grey. The terminal app is the same system inverted.

Rules that keep it sleek:

- No tinted or coloured backgrounds. A coloured fill is a bug.
- No cards inside cards. Group with whitespace and hairline dividers before reaching for a box.
- Status is a 6 px dot plus plain text, not a coloured pill.
- One primary action per screen, always black.
- Nothing is decorative. If removing it loses no information, remove it.

## 2. Colour palette and roles

Neutrals (zinc, as in shadcn/ui) do almost all the work:

| Token | Hex | Role |
|---|---|---|
| `background` | `#FFFFFF` | Page, cards, tables, sheets |
| `foreground` | `#09090B` | Text and headings |
| `muted` | `#F4F4F5` | Hover, selected row, subtle panels, kbd chips |
| `muted-foreground` | `#71717A` | Secondary text, column headers, meta lines, icons |
| `border` | `#E4E4E7` | Every border and divider, 1 px |
| `primary` | `#18181B` | Primary button (white text), active tab underline |
| `accent` | `#FFC72C` | Pelican yellow, the only accent (see below) |
| `ring` | `#FFC72C` | Focus ring, 2 px with 2 px offset |

Pelican yellow appears in exactly these places: the logo mark; the focus ring; progress bars; the small "new" dot beside a count; the selected-item indicator (a 2 px left bar, not a fill). It is never a large fill and never text on white.

Status colours appear only as a 6 px dot beside text:

| Status | Dot | Used for |
|---|---|---|
| Got, saved, synced, verified, private | `#16A34A` | Done |
| Needs you | `#EA580C` | Confirm you're a person, waiting for a portal, paused |
| Failed | `#DC2626` | Failed gets, errors |

Dark theme: `background #09090B`, `foreground #FAFAFA`, `muted #27272A`, `muted-foreground #A1A1AA`, `border #27272A`, `primary #FAFAFA` with `#18181B` text, accent unchanged. The terminal uses the palette in section 6.

## 3. Typography

- **Geist** for interface text and headings. 14 px body, 13 px in tables, 24 px page titles. Weights 400 and 500; 600 for page titles only. Tight tracking on titles (`-0.02em`).
- **JetBrains Mono** only where alignment or copying matters: report IDs, sizes, counts in tables, paths, key hints. 12 px, `muted-foreground`.
- Column headers are 12 px, `muted-foreground`, sentence case, no uppercase and no letter-spacing.
- Phone body text is 16 px.

## 4. Component styling

- **Radius.** 6 px on buttons, inputs, cards, chips and popovers; full round only for dots.
- **Buttons.** Primary: `primary` fill, white text, 36 px high. Secondary: white, 1 px border. Ghost: text only, `muted` on hover. The verb is always "Get" and says what it will do: "Get report PDF · 4.2 MiB". At most one primary per screen.
- **Search field.** Top centre on desktop, top of every list on a phone. 36 px, 1 px border, a `/` kbd chip on the right. Placeholder carries the count.
- **Tables.** No outer card on a page that is only a table. 48 px rows, a hairline between rows, no zebra, `muted` on hover and for the selected row with a 2 px yellow bar on its left edge. Numbers right-aligned in mono.
- **Badges and chips.** Outlined, 1 px border, 12 px text, no fill. File types (`PDF`, `LAS`) are mono outline chips. Active filters are removable chips with `×`.
- **Status.** Dot plus text: `● Got`, `● Waiting for GSQ`, `● Failed`. "New" is `muted-foreground` text with a yellow dot.
- **Filters.** Checkboxes with right-aligned mono counts. A left rail on desktop; a bottom sheet on a phone whose confirm button carries the result count.
- **Progress.** 2 px bar, yellow on a `muted` track, with percent and time left in mono beside it.
- **Banners.** The "confirm you're a person" notice is a bordered row with an orange dot, one sentence and a secondary **Confirm** button. No tinted fill.
- **Dialogs, drawers, popovers.** White, 1 px border, one soft shadow. Dialogs 480 to 560 px wide over a 50 % black scrim; drawers 480 px; on a phone, bottom sheets with a grab handle.
- **Icons.** Thin line icons (lucide style), 16 px, `muted-foreground`.
- **Keyboard footer.** A slim bar: state on the left, key hints on the right as `kbd` chips.
- **Elevation.** None, except popovers and dialogs.

## 5. Layout principles

- Desktop: one content column up to 1120 px with 32 px gutters, a single 56 px top bar (site switcher, search, Ask, Downloads, help) with a hairline below it, and an optional left rail for filters or an outline. Breadcrumbs for the drill-down: `GSQ / Well completion report`.
- Whitespace is the structure: 24 to 32 px between sections, 8 px grid.
- Phone: one column, 16 px gutter, every target at least 44 pt, bottom tab bar (Browse, Ask, Downloads, Sites). "Get" is a full-width black button fixed to the bottom of the dataset page and the preview.
- Tablet in landscape and any window 900 pt or wider uses the desktop layout with touch-sized targets.
- Words on screen: Collection, Dataset, File by default, renamed by the site's template (GSQ: Report type, Report, File). Never "CKAN", "API", "facet" or "Solr".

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
