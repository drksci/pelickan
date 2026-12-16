//! Drawing. Every screen is a header, a body in rounded panels, and a
//! footer of key hints, with toasts and overlays on top.

use ratatui::layout::{Alignment, Constraint, Layout, Margin, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Padding, Paragraph, Wrap};
use ratatui::Frame;

use super::{App, DlStatus, Focus, InputKind, Load, Overlay, Screen, ToastKind};
use crate::fmt;
use crate::style::{Theme, SPARK, SPINNER};

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    if area.width < 60 || area.height < 16 {
        let p = Paragraph::new("Pelickan needs a terminal of at least 80×24.")
            .alignment(Alignment::Center)
            .style(app.theme.dim());
        f.render_widget(p, area);
        return;
    }
    let [header, sub, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(1),
    ])
    .areas(area);
    draw_header(f, app, header);
    draw_subheader(f, app, sub);
    let body = body.inner(Margin {
        horizontal: 1,
        vertical: 0,
    });
    match app.screen() {
        Screen::Sites => draw_sites(f, app, body),
        Screen::Collections => draw_collections(f, app, body),
        Screen::Datasets => draw_datasets(f, app, body),
        Screen::Dataset => draw_dataset(f, app, body),
    }
    draw_footer(f, app, footer);
    if let Some((kind, buf)) = app.input.clone() {
        draw_input(f, app, area, kind, &buf);
    }
    match app.overlay.clone() {
        Some(Overlay::Help) => draw_help(f, app, area),
        Some(Overlay::Palette { query, sel }) => draw_palette(f, app, area, &query, sel),
        Some(Overlay::Downloads) => draw_downloads(f, app, area),
        Some(Overlay::AllowHost { host, jobs }) => draw_allow_host(f, app, area, &host, jobs.len()),
        Some(Overlay::Planning { page, pages }) => draw_planning(f, app, area, page, pages),
        Some(Overlay::ConfirmBulk(plan)) => draw_confirm_bulk(f, app, area, &plan),
        Some(Overlay::Libraries(rows)) => draw_libraries(f, app, area, &rows),
        Some(Overlay::Preview {
            name, peek, scroll, ..
        }) => draw_preview(f, app, area, &name, &peek, scroll),
        None => {}
    }
    draw_toast(f, app, area);
}

fn spinner(app: &App) -> &'static str {
    SPINNER[(app.tick as usize) % SPINNER.len()]
}

fn panel<'a>(t: &Theme, title: &'a str, focused: bool) -> Block<'a> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(t.border(focused))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(title, if focused { t.bold_accent() } else { t.title() }),
            Span::raw(" "),
        ]))
        .padding(Padding::horizontal(1))
}

fn key_hints<'a>(t: &Theme, hints: &[(&'a str, &'a str)]) -> Line<'a> {
    let mut spans = Vec::new();
    for (i, (k, d)) in hints.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" • ", t.faint()));
        }
        spans.push(Span::styled(*k, t.accent()));
        spans.push(Span::styled(format!(" {d}"), t.dim()));
    }
    Line::from(spans)
}

fn draw_header(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let mut left = vec![Span::styled(" ◆ pelickan ", t.pill()), Span::raw(" ")];
    if app.safe {
        left.push(Span::styled(" safe mode ", t.pill2()));
        left.push(Span::raw(" "));
    }
    if let Some(site) = &app.site {
        if app.screen() != Screen::Sites {
            let short = site
                .template
                .branding
                .as_ref()
                .and_then(|b| b.host.clone())
                .unwrap_or_else(|| {
                    site.template
                        .site_url()
                        .trim_start_matches("https://")
                        .to_string()
                });
            left.push(Span::styled(
                format!(" {} ", fmt::truncate(&site.template.name, 34)),
                t.pill2(),
            ));
            left.push(Span::styled(format!(" {short}"), t.dim()));
            let mut crumbs: Vec<String> = Vec::new();
            if matches!(app.screen(), Screen::Datasets | Screen::Dataset) {
                crumbs.push(match &app.collection {
                    Some(c) => fmt::truncate(&c.label, 30),
                    None => format!("All {}", site.template.dataset_noun()[1]),
                });
                if !app.query.is_empty() {
                    crumbs.push(format!("“{}”", fmt::truncate(&app.query, 20)));
                }
            }
            if app.screen() == Screen::Dataset {
                if let Load::Ready(d) = &app.dataset {
                    crumbs.push(fmt::truncate(d.name(), 24));
                }
            }
            for c in crumbs {
                left.push(Span::styled(" › ", t.faint()));
                left.push(Span::styled(c, t.text()));
            }
        }
    }
    let left = Line::from(left);

    // Right side: activity.
    let (running, queued, done, failed) = app.download_summary();
    let mut right = vec![Span::raw("  ")];
    let busy =
        app.collections.is_loading() || app.datasets.is_loading() || app.dataset.is_loading() || app.probing;
    if busy {
        right.push(Span::styled(format!("{} ", spinner(app)), t.accent()));
    }
    if running + queued > 0 {
        right.push(Span::styled(
            format!("↓ {} · {}/s ", running + queued, fmt::bytes(app.speed() as u64)),
            t.accent(),
        ));
    } else if done + failed > 0 {
        right.push(Span::styled(format!("↓ {done}"), t.dim()));
        if failed > 0 {
            right.push(Span::styled(
                format!(" · {failed} need attention"),
                Style::default().fg(t.warn),
            ));
        }
        right.push(Span::raw(" "));
    }
    let right = Line::from(right);
    let rw = (right.width() as u16).min(area.width / 2);
    let [l, r] = Layout::horizontal([Constraint::Min(10), Constraint::Length(rw)]).areas(area);
    f.render_widget(Paragraph::new(left), l);
    f.render_widget(Paragraph::new(right).alignment(Alignment::Right), r);
}

fn draw_subheader(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let text = match (&app.site, app.screen()) {
        (Some(site), s) if s != Screen::Sites => {
            let b = site.template.branding.as_ref();
            b.and_then(|b| b.motd.get(app.motd).cloned())
                .or_else(|| b.and_then(|b| b.tagline.clone()))
                .or_else(|| site.template.summary.clone())
                .unwrap_or_default()
        }
        _ => "Browse, search and download from open-data portals.".into(),
    };
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("  {text}"),
            t.dim().add_modifier(Modifier::ITALIC),
        ))),
        area,
    );
}

/// The footer shows the four to six keys that matter on this screen, then
/// the two that find everything else: `?` for help, `:` for commands.
fn draw_footer(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let hints: Vec<(&str, &str)> = match app.screen() {
        Screen::Sites => vec![
            ("↵", "open"),
            ("a", "add portal"),
            ("d", "default"),
            ("t", "activity"),
        ],
        Screen::Collections => vec![("↵", "open"), ("/", "search"), ("esc", "back"), ("t", "activity")],
        Screen::Datasets => {
            if app.focus == Focus::Filters {
                vec![("␣", "toggle"), ("c", "clear"), ("tab", "list"), ("esc", "back")]
            } else {
                vec![
                    ("↵", "open"),
                    ("g", "get"),
                    ("b", "get all matches"),
                    ("/", "search"),
                    ("tab", "filters"),
                ]
            }
        }
        Screen::Dataset => vec![
            ("↵", "get"),
            ("v", "preview"),
            ("␣", "tick"),
            ("b", "get all files"),
            ("esc", "back"),
        ],
    };
    let activity = activity_text(app);
    let aw = activity
        .as_ref()
        .map(|a| a.0.chars().count() as u16 + 3)
        .unwrap_or(0);
    let [left, right] = Layout::horizontal([Constraint::Min(10), Constraint::Length(26 + aw)]).areas(area);
    f.render_widget(
        Paragraph::new(key_hints(t, &hints)).block(Block::new().padding(Padding::horizontal(2))),
        left,
    );
    // Right side: quiet activity (press t to open it), then the two finder keys.
    let mut spans = Vec::new();
    if let Some((a, warn)) = activity {
        spans.push(Span::styled(a, if warn { t.warn() } else { t.faint() }));
        spans.push(Span::styled(" • ", t.faint()));
    }
    spans.extend(key_hints(t, &[("?", "help"), (":", "commands")]).spans);
    f.render_widget(
        Paragraph::new(Line::from(spans).right_aligned()).block(Block::new().padding(Padding::horizontal(2))),
        right,
    );
}

/// "⠋ 2 running · 14 queued", "needs you · 4 waiting" (orange), or nothing
/// when the app is idle. Fed from the downloads list, which mirrors the
/// stored queue. The bool is true when a person is needed.
fn activity_text(app: &App) -> Option<(String, bool)> {
    let count = |p: fn(&DlStatus) -> bool| app.downloads.iter().filter(|d| p(&d.status)).count();
    let running = count(|s| matches!(s, DlStatus::Running));
    let queued = count(|s| matches!(s, DlStatus::Queued));
    let waiting = count(|s| matches!(s, DlStatus::NeedsPerson | DlStatus::NewHost(_)));
    let full = count(|s| matches!(s, DlStatus::NoSpace));
    if app.space.is_some() && full > 0 {
        let mut text = format!("drive nearly full · {full} waiting");
        if running > 0 {
            text = format!("{} {running} running · {text}", spinner(app));
        }
        return Some((text, true));
    }
    if running + queued > 0 {
        let mut text = format!("{} {running} running · {queued} queued", spinner(app));
        if waiting > 0 {
            text.push_str(&format!(" · {waiting} need you"));
        }
        return Some((text, false));
    }
    (waiting > 0).then(|| (format!("needs you · {waiting} waiting"), true))
}

fn window(sel: usize, h: usize, rows: usize, len: usize) -> usize {
    let per = (rows / h.max(1)).max(1);
    if len <= per {
        0
    } else {
        sel.saturating_sub(per / 2).min(len - per)
    }
}

/// The selection gutter: a yellow `▌` on the selected row.
fn marker<'a>(t: &Theme, selected: bool) -> Span<'a> {
    if selected {
        Span::styled("▌ ", t.accent().patch(t.row(true)))
    } else {
        Span::raw("  ")
    }
}

/// A list row. The selected one sits on the surface colour across the
/// whole `width`, with no inverse video, so it reads the same in any theme.
fn row<'a>(t: &Theme, mut spans: Vec<Span<'a>>, selected: bool, width: usize) -> Line<'a> {
    if selected && t.color {
        for s in &mut spans {
            if s.style.bg.is_none() {
                s.style = s.style.patch(t.row(true));
            }
        }
        let used: usize = spans.iter().map(|s| s.width()).sum();
        if used < width {
            spans.push(Span::styled(" ".repeat(width - used), t.row(true)));
        }
    }
    Line::from(spans)
}

/// A bracketed status mark, e.g. `[got]`.
fn mark<'a>(text: &str, style: Style) -> Span<'a> {
    Span::styled(format!("[{text}]"), style)
}

fn loading_or_error<T>(f: &mut Frame, app: &App, area: Rect, what: &str, l: &Load<T>) -> bool {
    let t = &app.theme;
    let msg = match l {
        Load::Loading | Load::Idle => Line::from(vec![
            Span::styled(format!("{} ", spinner(app)), t.accent()),
            Span::styled(format!("Loading {what}…"), t.dim()),
        ]),
        Load::Failed(e) => Line::from(vec![
            Span::styled("✗ ", Style::default().fg(t.bad)),
            Span::styled(e.clone(), Style::default().fg(t.bad)),
            Span::styled("  r to retry", t.faint()),
        ]),
        Load::Ready(_) => return false,
    };
    let inner = area.inner(Margin {
        horizontal: 2,
        vertical: 1,
    });
    f.render_widget(Paragraph::new(msg).wrap(Wrap { trim: true }), inner);
    true
}

// ── sites ────────────────────────────────────────────────────────────────

fn draw_sites(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let block = panel(t, "Where do you want to look?", true);
    let inner = block.inner(area);
    f.render_widget(block, area);
    let [list, foot] = Layout::vertical([Constraint::Min(3), Constraint::Length(3)]).areas(inner);
    let default = app.store.file.default.clone();
    let sites = app.store.sites();
    let start = window(app.sites_sel, 3, list.height as usize, sites.len());
    let mut lines = vec![];
    for (i, s) in sites.iter().enumerate().skip(start) {
        let sel = i == app.sites_sel;
        let accent = s
            .template
            .accent()
            .map(|(r, g, b)| ratatui::style::Color::Rgb(r, g, b))
            .unwrap_or(t.accent);
        let name_style = if sel { t.selected() } else { t.title() };
        let w = list.width as usize;
        let mut first = vec![
            marker(t, sel),
            Span::styled("● ", Style::default().fg(accent)),
            Span::styled(s.template.name.clone(), name_style),
        ];
        if Some(s.id()) == default.as_deref() {
            first.push(Span::styled("  default", t.faint()));
        }
        lines.push(row(t, first, sel, w));
        lines.push(row(
            t,
            vec![
                marker(t, sel),
                Span::raw("  "),
                Span::styled(s.template.summary.clone().unwrap_or_default(), t.dim()),
            ],
            sel,
            w,
        ));
        lines.push(row(
            t,
            vec![
                marker(t, sel),
                Span::raw("  "),
                Span::styled(
                    s.template.site_url().trim_start_matches("https://").to_string(),
                    t.faint(),
                ),
                Span::styled(
                    format!("  ·  v{}  ·  {}", s.template.version, s.origin),
                    t.faint(),
                ),
            ],
            sel,
            w,
        ));
        lines.push(Line::raw(""));
    }
    f.render_widget(Paragraph::new(lines), list);
    let tip = vec![
        Line::from(Span::styled(
            "Your portal isn't listed? Press a and paste its address.",
            t.dim(),
        )),
        Line::from(Span::styled(
            "Pelickan works with any CKAN site, template or not.",
            t.faint(),
        )),
    ];
    f.render_widget(Paragraph::new(tip), foot);
}

// ── collections ──────────────────────────────────────────────────────────

fn mini_bar(frac: f64, width: usize) -> String {
    const PARTS: [&str; 8] = ["▏", "▎", "▍", "▌", "▋", "▊", "▉", "█"];
    let cells = frac.clamp(0.0, 1.0) * width as f64;
    let full = cells.floor() as usize;
    let mut s = "█".repeat(full);
    let rem = cells - full as f64;
    if full < width && rem > 0.06 {
        s.push_str(PARTS[((rem * 8.0) as usize).min(7)]);
    }
    s
}

fn draw_collections(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let Some(site) = app.site.clone() else { return };
    let noun = site.template.collection_noun();
    let title = match app.collections.ready() {
        Some(c) => format!(
            "{} {}",
            fmt::count(c.len() as u64),
            noun[if c.len() == 1 { 0 } else { 1 }]
        ),
        None => noun[1].clone(),
    };
    let block = panel(t, &title, true);
    let inner = block.inner(area);
    f.render_widget(block, area);
    if loading_or_error(f, app, area, &noun[1], &app.collections) {
        return;
    }
    let cols = app.collections.ready().expect("ready");
    if cols.is_empty() {
        f.render_widget(Paragraph::new(Span::styled("Nothing here yet.", t.dim())), inner);
        return;
    }
    let max = cols.iter().filter_map(|c| c.count).max().unwrap_or(1).max(1) as f64;
    let width = inner.width as usize;
    let bar_w = 16.min(width / 6);
    let count_w = 10;
    let label_w = width.saturating_sub(bar_w + count_w + 6);
    let rows = inner.height as usize - 1;
    let start = window(app.col_sel, 1, rows, cols.len());
    let dnoun = &site.template.dataset_noun()[1];
    let mut lines = vec![Line::from(vec![
        Span::raw("  "),
        Span::styled(format!("{:<label_w$}", "Name"), t.faint()),
        Span::styled(format!("{:>count_w$}  ", dnoun), t.faint()),
    ])];
    for (i, c) in cols.iter().enumerate().skip(start).take(rows) {
        let sel = i == app.col_sel;
        let count = c.count.unwrap_or(0);
        lines.push(row(
            t,
            vec![
                marker(t, sel),
                Span::styled(
                    format!("{:<label_w$}", fmt::truncate(&c.label, label_w.saturating_sub(1))),
                    if sel { t.selected() } else { t.text() },
                ),
                Span::styled(
                    format!("{:>count_w$}  ", fmt::count(count)),
                    if sel { t.text() } else { t.dim() },
                ),
                Span::styled(
                    mini_bar(count as f64 / max, bar_w),
                    if sel { t.accent() } else { t.faint() },
                ),
            ],
            sel,
            width,
        ));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

// ── datasets ─────────────────────────────────────────────────────────────

fn draw_datasets(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let Some(site) = app.site.clone() else { return };
    let show_filters = app
        .datasets
        .ready()
        .is_some_and(|r| r.facets.iter().any(|(_, i)| !i.is_empty()))
        || !app.filters.is_empty();
    let (filters_area, list_area) = if show_filters && area.width > 90 {
        let [a, b] = Layout::horizontal([Constraint::Length(30), Constraint::Min(40)]).areas(area);
        (Some(a), b)
    } else {
        (None, area)
    };

    if let Some(fa) = filters_area {
        let block = panel(t, "Filters", app.focus == Focus::Filters);
        let inner = block.inner(fa);
        f.render_widget(block, fa);
        let rows = app.facet_rows();
        let mut lines = Vec::new();
        let mut last_field = String::new();
        let mut sel_line = 0;
        for (i, (field, value, count, active)) in rows.iter().enumerate() {
            if *field != last_field {
                if !last_field.is_empty() {
                    lines.push(Line::raw(""));
                }
                lines.push(Line::from(Span::styled(site.facet_label(field), t.title())));
                last_field = field.clone();
            }
            let sel = app.focus == Focus::Filters && i == app.filter_sel;
            if sel {
                sel_line = lines.len();
            }
            let label = if field.contains("type") || value.starts_with("http") {
                pelickan_core::pattern::uri_tail(value)
            } else {
                value.clone()
            };
            let w = inner.width as usize;
            let box_ = if *active { "[x] " } else { "[ ] " };
            let cnt = if *count > 0 {
                fmt::count(*count)
            } else {
                String::new()
            };
            let label_w = w.saturating_sub(cnt.len() + 8);
            lines.push(row(
                t,
                vec![
                    marker(t, sel),
                    Span::styled(box_, if *active { t.bold_accent() } else { t.faint() }),
                    Span::styled(
                        format!("{:<label_w$} ", fmt::truncate(&label, label_w)),
                        if sel {
                            t.selected()
                        } else if *active {
                            t.text()
                        } else {
                            t.dim()
                        },
                    ),
                    Span::styled(cnt, if *active { t.text() } else { t.faint() }),
                ],
                sel,
                w,
            ));
        }
        let scroll = sel_line.saturating_sub(inner.height as usize / 2) as u16;
        f.render_widget(Paragraph::new(lines).scroll((scroll, 0)), inner);
    }

    let noun = site.template.dataset_noun();
    let rows_per_page = site.template.page_size() as u64;
    let title = match app.datasets.ready() {
        Some(r) => {
            let pages = r.count.div_ceil(rows_per_page).max(1);
            format!(
                "{} {}  ·  page {} of {}",
                fmt::count(r.count),
                noun[if r.count == 1 { 0 } else { 1 }],
                app.page + 1,
                fmt::count(pages)
            )
        }
        None => noun[1].clone(),
    };
    let block = panel(t, &title, app.focus == Focus::List);
    let inner = block.inner(list_area);
    f.render_widget(block, list_area);
    if loading_or_error(f, app, list_area, &noun[1], &app.datasets) {
        return;
    }
    let r = app.datasets.ready().expect("ready");
    if r.results.is_empty() {
        f.render_widget(
            Paragraph::new(Span::styled(format!("No {} match.", noun[1]), t.dim())),
            inner,
        );
        return;
    }
    let w = inner.width as usize;
    let rows = inner.height as usize;
    let start = window(app.ds_sel, 1, rows, r.results.len());
    // Short ids (GSQ's CR numbers) get a column; long slugs would only crowd the title.
    let id_w = r
        .results
        .iter()
        .map(|d| d.name().chars().count())
        .max()
        .unwrap_or(0);
    let id_w = if id_w <= 16 { id_w + 2 } else { 0 };
    let fmt_w = if w >= 100 { 16 } else { 10 };
    let meta_w = 9 + 9 + 7; // "12 files", "2021-01", "[got]"
    let title_w = w.saturating_sub(2 + 2 + id_w + fmt_w + meta_w + 2);
    let mut lines = Vec::new();
    for (i, d) in r.results.iter().enumerate().skip(start).take(rows) {
        let sel = i == app.ds_sel && app.focus == Focus::List;
        let files = d.resources().len();
        let formats = d
            .formats()
            .iter()
            .map(|f| f.to_ascii_uppercase())
            .collect::<Vec<_>>()
            .join(" ");
        let got = app.downloads.iter().any(|x| {
            x.job.dataset_name == d.name() && matches!(x.status, DlStatus::Done { .. } | DlStatus::Exists)
        });
        let month = d
            .modified()
            .map(|m| m.chars().take(7).collect::<String>())
            .unwrap_or_default();
        let mut spans = vec![
            marker(t, sel),
            Span::styled(if got { "✓ " } else { "  " }, t.good()),
        ];
        if id_w > 0 {
            spans.push(Span::styled(
                format!("{:<id_w$}", d.name()),
                if sel { t.selected() } else { t.dim() },
            ));
        }
        spans.extend([
            Span::styled(
                format!("{:<title_w$}  ", fmt::truncate(d.title(), title_w)),
                if sel { t.selected() } else { t.text() },
            ),
            Span::styled(format!("{:<fmt_w$}", fmt::truncate(&formats, fmt_w - 1)), t.dim()),
            Span::styled(
                format!("{:>2} file{} ", files, if files == 1 { " " } else { "s" }),
                t.dim(),
            ),
            Span::styled(format!("{month:<8}"), t.dim()),
            if got { mark("got", t.good()) } else { Span::raw("") },
        ]);
        lines.push(row(t, spans, sel, w));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

// ── dataset page ─────────────────────────────────────────────────────────

fn draw_dataset(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let Some(site) = app.site.clone() else { return };
    let noun = site.template.dataset_noun()[0].clone();
    if app.dataset.ready().is_none() {
        f.render_widget(panel(t, &noun, true), area);
        loading_or_error(f, app, area, &noun, &app.dataset);
        return;
    }
    let d = app.dataset.ready().expect("ready").clone();
    let res = d.resources();
    let files_h = (res.len() as u16 + 2).clamp(5, area.height / 2);
    let [_, head, top, files] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(3),
        Constraint::Min(6),
        Constraint::Length(files_h),
    ])
    .areas(area);

    // Title and one line of facts, above the panels.
    let head = head.inner(Margin {
        horizontal: 1,
        vertical: 0,
    });
    let facts = Line::from(vec![
        Span::styled(d.name().to_string(), t.dim()),
        Span::styled(
            format!(
                " · updated {} · {}",
                d.modified()
                    .map(|m| m.chars().take(10).collect::<String>())
                    .unwrap_or_else(|| "—".into()),
                d.licence().unwrap_or("no licence given")
            ),
            t.dim(),
        ),
    ]);
    f.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                fmt::truncate(d.title(), head.width as usize),
                t.title(),
            )),
            facts,
        ]),
        head,
    );

    // About: description, then the template's fields.
    let block = panel(t, "About", false);
    let inner = block.inner(top);
    f.render_widget(block, top);
    let mut lines = Vec::new();
    if let Some(n) = d.notes() {
        lines.push(Line::from(Span::styled(fmt::one_line(n), t.text())));
        lines.push(Line::raw(""));
    }
    let fields = site.fields(&d, false);
    let kw = fields
        .iter()
        .map(|(k, _)| k.chars().count() + 1)
        .max()
        .unwrap_or(0)
        .min(22);
    for (k, v) in &fields {
        lines.push(Line::from(vec![
            Span::styled(format!("{:<kw$}  ", fmt::truncate(&format!("{k}:"), kw)), t.dim()),
            Span::styled(
                fmt::truncate(&fmt::one_line(v), (inner.width as usize).saturating_sub(kw + 2)),
                t.text(),
            ),
        ]));
    }
    lines.push(Line::from(Span::styled(site.dataset_page(&d), t.faint())));
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);

    // Files.
    let noun = site.template.resource_noun();
    let size_field = site.template.size_field();
    let mut title = format!("{} {}", res.len(), noun[if res.len() == 1 { 0 } else { 1 }]);
    if !app.ticked.is_empty() {
        let bytes: u64 = app
            .ticked
            .iter()
            .filter_map(|i| res.get(*i).and_then(|r| r.size(size_field)).map(|s| s.bytes()))
            .sum();
        title.push_str(&format!(" · {} ticked", app.ticked.len()));
        if bytes > 0 {
            title.push_str(&format!(" · {}", fmt::bytes(bytes)));
        }
    }
    let block = panel(t, &title, true);
    let inner = block.inner(files);
    f.render_widget(block, files);
    let w = inner.width as usize;
    let start = window(app.file_sel, 1, inner.height as usize, res.len());
    let downloaded: Vec<&super::Download> = app
        .downloads
        .iter()
        .filter(|x| x.job.dataset_name == d.name())
        .collect();
    let mut lines = Vec::new();
    for (i, r) in res.iter().enumerate().skip(start) {
        let sel = i == app.file_sel;
        let ticked = app.ticked.contains(&i);
        let name = pelickan_core::paths::file_name(r);
        let dl = downloaded.iter().rev().find(|x| x.job.label == name);
        let status = match dl.map(|x| &x.status) {
            Some(DlStatus::Done { .. }) | Some(DlStatus::Exists) => mark("got", t.good()),
            Some(DlStatus::Running) => {
                let pct = dl
                    .and_then(|x| x.total.filter(|n| *n > 0).map(|n| x.written * 100 / n))
                    .map(|p| format!("getting {p}%"))
                    .unwrap_or_else(|| "getting".into());
                mark(&pct, t.accent())
            }
            Some(DlStatus::Queued) => mark("queued", t.dim()),
            Some(DlStatus::NeedsPerson) => mark("needs you", t.warn()),
            Some(DlStatus::NewHost(_)) => mark("new host", t.warn()),
            Some(DlStatus::Failed(_)) => mark("failed", t.bad()),
            Some(DlStatus::Paused) => mark("paused", t.dim()),
            Some(DlStatus::NoSpace) => mark("drive full", t.warn()),
            Some(DlStatus::Held(_)) => mark("held", t.warn()),
            Some(DlStatus::Cancelled) | None => Span::raw(""),
        };
        let fmt_s = r.format().unwrap_or("—").to_ascii_uppercase();
        let size = fmt::size(r.size(size_field));
        let name_w = w.saturating_sub(4 + 8 + 11 + 16);
        lines.push(row(
            t,
            vec![
                marker(t, sel),
                Span::styled(if ticked { "✓ " } else { "  " }, t.good()),
                Span::styled(
                    format!("{:<name_w$}", fmt::truncate(&r.label(), name_w.saturating_sub(1))),
                    if sel { t.selected() } else { t.text() },
                ),
                Span::styled(format!("{:<8}", fmt::truncate(&fmt_s, 7)), t.dim()),
                Span::styled(format!("{:>10}  ", size), t.text()),
                status,
            ],
            sel,
            w,
        ));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

// ── overlays ─────────────────────────────────────────────────────────────

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width.saturating_sub(4));
    let h = h.min(area.height.saturating_sub(2));
    Rect {
        x: area.x + (area.width - w) / 2,
        y: area.y + (area.height - h) / 2,
        width: w,
        height: h,
    }
}

fn draw_input(f: &mut Frame, app: &App, area: Rect, kind: InputKind, buf: &str) {
    let t = &app.theme;
    let (title, hint) = match kind {
        InputKind::Search => {
            let scope = match (&app.collection, app.screen()) {
                (Some(c), Screen::Datasets | Screen::Dataset) => {
                    format!("in {}", fmt::truncate(&c.label, 30))
                }
                _ => app
                    .site
                    .as_ref()
                    .map(|s| format!("all of {}", s.template.name))
                    .unwrap_or_default(),
            };
            (format!("Search {scope}"), "↵ search • esc cancel")
        }
        InputKind::AddSite => (
            "Add a portal".to_string(),
            "Paste a CKAN portal address, e.g. demo.ckan.org • ↵ add • esc cancel",
        ),
        InputKind::PlanNames => (
            "Keep files named".to_string(),
            "Globs, e.g. *annual* *journal* • empty keeps all • ↵ set",
        ),
        InputKind::PlanExclude => (
            "Leave out files named".to_string(),
            "Globs, e.g. *draft* • wins over the names above • ↵ set",
        ),
        InputKind::PlanExts => (
            "Keep these types".to_string(),
            "Extensions, e.g. pdf csv • empty keeps all • ↵ set",
        ),
        InputKind::PlanDest => (
            "Save into".to_string(),
            "e.g. {dataset.name}/ or /data/mines/ • empty = usual • ↵ set",
        ),
    };
    let r = centered(area, 72, 5);
    f.render_widget(Clear, r);
    let block = panel(t, &title, true);
    let inner = block.inner(r);
    f.render_widget(block, r);
    let cursor = if app.tick % 10 < 6 { "▏" } else { " " };
    let lines = vec![
        Line::from(vec![
            Span::styled("❯ ", t.accent()),
            Span::styled(buf.to_string(), t.text()),
            Span::styled(cursor, t.accent()),
        ]),
        Line::from(Span::styled(hint, t.faint())),
    ];
    f.render_widget(Paragraph::new(lines), inner);
}

fn draw_help(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let r = centered(area, 76, 24);
    f.render_widget(Clear, r);
    let block = panel(t, "Keys", true)
        .title_bottom(Line::from(Span::styled(" esc close ", t.faint())).right_aligned());
    let inner = block.inner(r);
    f.render_widget(block, r);
    let everywhere: &[(&str, &str)] = &[
        (":  ctrl-k", "command palette: find any action by typing"),
        ("↵  →  l", "open, or the main action"),
        ("esc  ←  h", "back"),
        ("↑ ↓  j k", "move (PgUp PgDn Home End jump)"),
        ("/", "search the site, or within a list"),
        ("t", "activity"),
        ("L", "libraries: download folders and their free space"),
        ("f", "send feedback (opens a prefilled GitHub issue)"),
        ("?", "this help"),
        ("q  ctrl-c", "quit"),
    ];
    let here: &[(&str, &str)] = match app.screen() {
        Screen::Sites => &[("a", "add a portal"), ("d", "make the portal the default")],
        Screen::Collections => &[("r", "refresh")],
        Screen::Datasets => &[
            ("g", "get every file of the selected dataset"),
            ("b", "get every match (all pages), after a confirm"),
            ("tab", "move between list and filters; ␣ toggles a filter"),
            ("]  [", "next and previous page"),
            ("r", "refresh"),
        ],
        Screen::Dataset => &[
            ("↵  g", "get the selected file, or the ticked files"),
            ("␣", "tick or untick a file"),
            ("a", "tick or untick all"),
            ("b", "get every file"),
            ("v", "look inside the selected file without getting it"),
            ("o", "show the dataset's page on the portal"),
        ],
    };
    let mut lines: Vec<Line> = vec![Line::from(Span::styled("Everywhere", t.title()))];
    let row = |(k, d): &(&str, &str)| {
        Line::from(vec![
            Span::styled(format!("{k:<14}"), t.accent()),
            Span::styled(d.to_string(), t.text()),
        ])
    };
    lines.extend(everywhere.iter().map(row));
    lines.push(Line::raw(""));
    lines.push(Line::from(Span::styled("On this screen", t.title())));
    lines.extend(here.iter().map(row));
    lines.push(Line::raw(""));
    lines.push(Line::from(Span::styled(
        "In activity (t): p pause · c cancel · r retry · x clear done. Interrupted gets resume.",
        t.faint(),
    )));
    f.render_widget(Paragraph::new(lines), inner);
}

fn draw_palette(f: &mut Frame, app: &App, area: Rect, query: &str, sel: usize) {
    let t = &app.theme;
    let matches = crate::tui::palette::matches(app.screen(), query);
    let h = (matches.len().min(10) as u16 + 4).max(6);
    let r = centered(area, 72, h);
    f.render_widget(Clear, r);
    let block = panel(t, "Commands", true)
        .title_bottom(Line::from(Span::styled(" ↑↓ choose · ↵ run · esc close ", t.faint())).right_aligned());
    let inner = block.inner(r);
    f.render_widget(block, r);
    let cursor = if app.tick % 10 < 6 { "▏" } else { " " };
    let mut lines = vec![
        Line::from(vec![
            Span::styled(": ", t.accent()),
            Span::styled(query.to_string(), t.text()),
            Span::styled(cursor, t.accent()),
        ]),
        Line::raw(""),
    ];
    let rows = inner.height.saturating_sub(2) as usize;
    let start = window(sel, 1, rows, matches.len());
    let width = inner.width as usize;
    if matches.is_empty() {
        lines.push(Line::from(Span::styled("Nothing matches", t.faint())));
    }
    for (i, e) in matches.iter().enumerate().skip(start).take(rows) {
        let selected = i == sel;
        let label = fmt::truncate(e.label, width.saturating_sub(e.key.chars().count() + 6));
        let pad = width.saturating_sub(label.chars().count() + e.key.chars().count() + 4);
        lines.push(row(
            t,
            vec![
                marker(t, selected),
                Span::styled(label, t.text()),
                Span::raw(" ".repeat(pad)),
                Span::styled(e.key, t.accent()),
            ],
            selected,
            width,
        ));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

fn progress_bar<'a>(t: &Theme, frac: Option<f64>, width: usize, tick: u64) -> Vec<Span<'a>> {
    match frac {
        Some(fr) => {
            let filled = ((fr.clamp(0.0, 1.0)) * width as f64).round() as usize;
            vec![
                Span::styled("━".repeat(filled), t.accent()),
                Span::styled("─".repeat(width - filled), t.faint()),
            ]
        }
        None => {
            // Unknown size: a sliding block.
            let pos = (tick as usize) % width.max(1);
            let mut s = Vec::new();
            for i in 0..width {
                let near = (i as isize - pos as isize).unsigned_abs() < 3;
                s.push(if near {
                    Span::styled("━", t.accent())
                } else {
                    Span::styled("─", t.faint())
                });
            }
            s
        }
    }
}

fn sparkline(hist: &std::collections::VecDeque<f64>, width: usize) -> String {
    let max = hist.iter().cloned().fold(0.0, f64::max);
    let skip = hist.len().saturating_sub(width);
    hist.iter()
        .skip(skip)
        .map(|v| {
            if max <= 0.0 {
                SPARK[0]
            } else {
                SPARK[((v / max) * 7.0).round() as usize]
            }
        })
        .collect()
}

fn draw_downloads(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let waiting: Vec<&super::Download> = app
        .downloads
        .iter()
        .filter(|d| d.status == DlStatus::NeedsPerson)
        .collect();
    let banner = app.space.as_ref().map(super::space_text);
    let banner_h: u16 = if banner.is_some() { 2 } else { 0 };
    let want = (app.downloads.len() as u16).max(1) + 13 + banner_h + if waiting.is_empty() { 0 } else { 4 };
    let r = centered(
        area,
        area.width.saturating_sub(8).min(110),
        want.min(area.height.saturating_sub(4)),
    );
    f.render_widget(Clear, r);
    let (running, queued, done, failed) = app.download_summary();
    let block = panel(t, "Activity", true);
    let inner = block.inner(r);
    f.render_widget(block, r);
    let w = inner.width as usize;

    // Summary on the left, throughput and its sparkline on the right.
    let mut summary = vec![
        Span::styled(
            format!("{running} running"),
            if running > 0 {
                t.good().add_modifier(Modifier::BOLD)
            } else {
                t.dim()
            },
        ),
        Span::styled(" · ", t.faint()),
        Span::styled(format!("{queued} queued"), t.dim()),
        Span::styled(" · ", t.faint()),
        Span::styled(format!("{done} done"), t.dim()),
    ];
    if failed > 0 {
        summary.push(Span::styled(" · ", t.faint()));
        summary.push(Span::styled(
            format!("{failed} need attention"),
            t.bad().add_modifier(Modifier::BOLD),
        ));
    }
    let spark = sparkline(&app.speed_hist, 12);
    let speed = format!("{}/s ", fmt::bytes(app.speed() as u64));
    let used: usize = summary.iter().map(|s| s.width()).sum();
    let right_w = speed.chars().count() + spark.chars().count();
    if used + right_w < w {
        summary.push(Span::raw(" ".repeat(w - used - right_w)));
        summary.push(Span::styled(speed, t.text()));
        summary.push(Span::styled(spark, Style::default().fg(t.soft)));
    }
    let [top, banner_area, warn_area, list, foot] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(banner_h),
        Constraint::Length(if waiting.is_empty() { 0 } else { 4 }),
        Constraint::Min(1),
        Constraint::Length(4),
    ])
    .areas(inner);
    f.render_widget(
        Paragraph::new(vec![
            Line::from(summary),
            Line::from(Span::styled(app.dirs.downloads.display().to_string(), t.faint())),
        ]),
        top,
    );

    // Paused for space: one line, with the numbers and what to do.
    if let Some(text) = banner {
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("⚠ ", t.warn()),
                Span::styled(fmt::truncate(&text, w.saturating_sub(2)), t.warn()),
            ])),
            Rect {
                height: 1,
                ..banner_area
            },
        );
    }

    // The portal wants a person: say so in an amber box, with what to do.
    if let Some(first) = waiting.first() {
        let name = app
            .site
            .as_ref()
            .filter(|s| s.template.id == first.site_id)
            .map(|s| s.template.name.clone())
            .unwrap_or_else(|| first.site_id.clone());
        let n = waiting.len();
        let box_ = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(t.warn())
            .padding(Padding::horizontal(1));
        let r = Rect {
            height: 3,
            ..warn_area
        };
        let bi = box_.inner(r);
        f.render_widget(box_, r);
        let left = format!(
            "⚠ {name} wants to confirm you're a person. {n} file{} waiting.",
            if n == 1 { "" } else { "s" }
        );
        let cmd = format!("pelickan session set {}", first.site_id);
        let gap = (bi.width as usize).saturating_sub(left.chars().count() + cmd.chars().count());
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(left, t.text()),
                Span::raw(" ".repeat(gap.max(1))),
                Span::styled(cmd, t.warn().add_modifier(Modifier::BOLD)),
            ])),
            Rect { height: 1, ..bi },
        );
    }

    let mut lines = Vec::new();
    if app.downloads.is_empty() {
        lines.push(Line::from(Span::styled(
            "Nothing yet. Press g on a file or a dataset to get it.",
            t.dim(),
        )));
    }
    let name_w = (w / 3).max(16);
    let bar_w = w.saturating_sub(name_w + 36).clamp(10, 30);
    // Sections, each under a small heading; the cursor walks the whole list.
    let order = app.activity_order();
    let mut entries: Vec<(Option<usize>, Line)> = Vec::new();
    let mut last_group = u8::MAX;
    for (pos, &i) in order.iter().enumerate() {
        let d = &app.downloads[i];
        let sel = pos == app.dl_sel;
        let g = super::activity_group(&d.status);
        if g != last_group {
            last_group = g;
            let name = ["RUNNING", "NEEDS ATTENTION", "QUEUED", "DONE"][g as usize];
            let style = if g == 1 { t.warn() } else { t.dim() };
            entries.push((None, Line::from(Span::styled(name, style))));
        }
        let (lead, lead_style) = match &d.status {
            DlStatus::Running => (spinner(app), t.accent()),
            DlStatus::Done { .. } | DlStatus::Exists => ("✓", t.good()),
            DlStatus::Failed(_) => ("✗", t.bad()),
            DlStatus::NeedsPerson | DlStatus::NewHost(_) => ("!", t.warn()),
            DlStatus::Queued => ("·", t.faint()),
            DlStatus::Paused => ("‖", t.dim()),
            DlStatus::NoSpace | DlStatus::Held(_) => ("‖", t.warn()),
            DlStatus::Cancelled => ("–", t.faint()),
        };
        let name_style = match (&d.status, sel) {
            (_, true) => t.selected(),
            (DlStatus::Failed(_), _) => t.bad(),
            (DlStatus::Running, _) => t.title(),
            (
                DlStatus::Queued
                | DlStatus::Paused
                | DlStatus::Cancelled
                | DlStatus::NoSpace
                | DlStatus::Held(_),
                _,
            ) => t.dim(),
            _ => t.text(),
        };
        let mut spans = vec![
            marker(t, sel),
            Span::styled(format!("{lead} "), lead_style),
            Span::styled(
                format!("{:<name_w$} ", fmt::truncate(&d.job.label, name_w)),
                name_style,
            ),
        ];
        match &d.status {
            DlStatus::Running => {
                let frac = d
                    .total
                    .filter(|t| *t > 0)
                    .map(|tot| d.written as f64 / tot as f64);
                spans.extend(progress_bar(t, frac, bar_w, app.tick));
                let rate = d
                    .started
                    .map(|s| s.elapsed().as_secs_f64())
                    .filter(|s| *s > 0.2)
                    .map(|s| d.written as f64 / s)
                    .unwrap_or(0.0);
                let eta = match (d.total, rate > 0.0) {
                    (Some(tot), true) => {
                        let secs = (tot.saturating_sub(d.written) as f64 / rate).round() as u64;
                        if secs >= 60 {
                            format!("{}m", secs / 60)
                        } else {
                            format!("{secs}s")
                        }
                    }
                    _ => String::new(),
                };
                match (frac, d.total) {
                    (Some(fr), Some(tot)) => {
                        spans.push(Span::styled(
                            format!(" {:>3}% ", (fr * 100.0) as u32),
                            t.soft_text(),
                        ));
                        spans.push(Span::styled(
                            format!("{}/{}  {eta}", fmt::bytes(d.written), fmt::bytes(tot)),
                            t.text(),
                        ));
                    }
                    _ => spans.push(Span::styled(format!("  {}", fmt::bytes(d.written)), t.text())),
                }
            }
            DlStatus::Queued => {
                spans.extend(progress_bar(t, Some(0.0), bar_w, 0));
                spans.push(Span::styled(
                    if d.resumed {
                        "  queued · resumed"
                    } else {
                        "  queued"
                    },
                    t.faint(),
                ));
            }
            DlStatus::Done { bytes } => spans.push(Span::styled(fmt::bytes(*bytes), t.dim())),
            DlStatus::Exists => spans.push(Span::styled("already on disk", t.dim())),
            DlStatus::NeedsPerson => spans.push(Span::styled("waiting for you", t.warn())),
            DlStatus::NewHost(h) => spans.push(Span::styled(format!("not allowed: {h}"), t.warn())),
            DlStatus::Failed(e) => spans.push(Span::styled(format!("failed: {e}"), t.bad())),
            DlStatus::Paused => spans.push(Span::styled("paused · p to carry on", t.dim())),
            DlStatus::NoSpace => spans.push(Span::styled("paused · drive nearly full", t.warn())),
            DlStatus::Held(why) => spans.push(Span::styled(format!("held: {why}"), t.warn())),
            DlStatus::Cancelled => spans.push(Span::styled("cancelled", t.faint())),
        }
        entries.push((Some(pos), row(t, spans, sel, w)));
    }
    // Scroll so the cursor's line stays in view.
    let rows = list.height as usize;
    let cur = entries.iter().position(|e| e.0 == Some(app.dl_sel)).unwrap_or(0);
    let start = window(cur, 1, rows, entries.len());
    lines.extend(entries.into_iter().skip(start).take(rows).map(|e| e.1));
    f.render_widget(Paragraph::new(lines), list);

    let (n, bytes) = app.session_totals();
    let mut session = vec![Span::styled(
        format!(
            "This session: {n} file{} · {}",
            if n == 1 { "" } else { "s" },
            fmt::bytes(bytes)
        ),
        t.text(),
    )];
    if app.peak_speed > 0.0 {
        session.push(Span::styled(
            format!(" · peak {}/s", fmt::bytes(app.peak_speed as u64)),
            t.text(),
        ));
    }
    f.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled("─".repeat(w), t.faint())),
            Line::from(session),
            Line::raw(""),
            key_hints(
                t,
                &[
                    ("v", "look inside"),
                    ("p", "pause"),
                    ("c", "cancel"),
                    ("r", "retry"),
                    ("x", "clear done"),
                    ("esc", "close"),
                ],
            ),
        ]),
        foot,
    );
}

/// The folders Pelickan downloads into, read-only: how far along each is
/// and how its drive is doing. Moving one is `pelickan library move`.
fn draw_libraries(
    f: &mut Frame,
    app: &App,
    area: Rect,
    rows: &[(pelickan_core::library::Library, pelickan_core::library::Stats)],
) {
    use crate::cli::LibStatus;
    let t = &app.theme;
    let want = (rows.len() as u16).max(1) * 2 + 7;
    let r = centered(
        area,
        area.width.saturating_sub(8).min(110),
        want.min(area.height.saturating_sub(4)),
    );
    f.render_widget(Clear, r);
    let block = panel(t, "Libraries", true);
    let inner = block.inner(r);
    f.render_widget(block, r);
    let w = inner.width as usize;
    let [list, foot] = Layout::vertical([Constraint::Min(1), Constraint::Length(3)]).areas(inner);
    let mut lines = Vec::new();
    if rows.is_empty() {
        lines.push(Line::from(Span::styled(
            "No libraries yet. A download makes one in the download folder.",
            t.dim(),
        )));
    }
    let name_w = (w / 4).max(12);
    for (l, s) in rows {
        let status = LibStatus::of(l, s);
        let status_style = match status {
            LibStatus::Ok => t.good(),
            LibStatus::NearlyFull | LibStatus::MoveUnfinished => t.warn(),
            LibStatus::NotConnected => t.bad(),
        };
        lines.push(Line::from(vec![
            Span::styled(format!("{:<name_w$} ", fmt::truncate(&l.name, name_w)), t.title()),
            Span::styled(
                format!(
                    "{:>13} files  ",
                    format!("{}/{}", fmt::count(s.done), fmt::count(s.files))
                ),
                t.text(),
            ),
            Span::styled(format!("{:>10}  ", fmt::bytes(s.bytes_done)), t.text()),
            Span::styled(
                format!(
                    "{:>10} free  ",
                    s.free.map(fmt::bytes).unwrap_or_else(|| "—".into())
                ),
                t.dim(),
            ),
            Span::styled(status.text(), status_style),
        ]));
        lines.push(Line::from(Span::styled(
            format!(
                "  {}",
                fmt::truncate(&l.path.display().to_string(), w.saturating_sub(2))
            ),
            t.faint(),
        )));
    }
    f.render_widget(Paragraph::new(lines), list);
    f.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled("─".repeat(w), t.faint())),
            Line::from(Span::styled(
                "Move, find, stop or forget one with `pelickan library` in a terminal.",
                t.dim(),
            )),
            key_hints(t, &[("esc", "close")]),
        ]),
        foot,
    );
}

fn draw_preview(
    f: &mut Frame,
    app: &App,
    area: Rect,
    name: &str,
    peek: &Load<pelickan_core::preview::Peek>,
    scroll: u16,
) {
    let t = &app.theme;
    let r = centered(
        area,
        area.width.saturating_sub(8).min(120),
        area.height.saturating_sub(4),
    );
    f.render_widget(Clear, r);
    let title = fmt::truncate_middle(name, r.width.saturating_sub(6) as usize);
    let block = panel(t, &title, true);
    let inner = block.inner(r);
    f.render_widget(block, r);
    let [body, foot] = Layout::vertical([Constraint::Min(1), Constraint::Length(2)]).areas(inner);
    let w = body.width as usize;
    let lines: Vec<Line> = match peek {
        Load::Idle | Load::Loading => vec![Line::from(Span::styled(
            format!("{} Looking inside… nothing is saved.", spinner(app)),
            t.dim(),
        ))],
        Load::Failed(e) => vec![Line::from(Span::styled(
            format!("Couldn't look inside: {e}."),
            t.warn(),
        ))],
        Load::Ready(p) => crate::peek::lines(p, w)
            .into_iter()
            .map(|l| Line::from(Span::styled(l.text, if l.note { t.dim() } else { t.text() })))
            .collect(),
    };
    let max = (lines.len() as u16).saturating_sub(body.height);
    f.render_widget(Paragraph::new(lines).scroll((scroll.min(max), 0)), body);
    f.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled("─".repeat(w), t.faint())),
            key_hints(t, &[("j k", "scroll"), ("r", "again"), ("esc", "close")]),
        ]),
        foot,
    );
}

fn draw_allow_host(f: &mut Frame, app: &App, area: Rect, host: &str, n: usize) {
    let t = &app.theme;
    let r = centered(area, 70, 9);
    f.render_widget(Clear, r);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.warn))
        .title(Line::from(Span::styled(
            " A new host ",
            Style::default().fg(t.warn).add_modifier(Modifier::BOLD),
        )))
        .padding(Padding::new(2, 2, 1, 0));
    let inner = block.inner(r);
    f.render_widget(block, r);
    let site = app
        .site
        .as_ref()
        .map(|s| s.template.name.clone())
        .unwrap_or_default();
    let lines = vec![
        Line::from(vec![
            Span::styled(format!("{n} file{} ", if n == 1 { "" } else { "s" }), t.text()),
            Span::styled("are on ", t.text()),
            Span::styled(host.to_string(), t.bold_accent()),
        ]),
        Line::from(Span::styled(format!("which {site} does not list."), t.text())),
        Line::raw(""),
        Line::from(vec![
            Span::styled("y ", t.accent()),
            Span::styled("allow for this site", t.dim()),
            Span::styled("  •  ", t.faint()),
            Span::styled("n ", t.accent()),
            Span::styled("skip", t.dim()),
        ]),
    ];
    f.render_widget(Paragraph::new(lines), inner);
}

fn draw_planning(f: &mut Frame, app: &App, area: Rect, page: u64, pages: u64) {
    let t = &app.theme;
    let r = centered(area, 60, 7);
    f.render_widget(Clear, r);
    let block = panel(t, "Planning", true).padding(Padding::new(2, 2, 1, 0));
    let inner = block.inner(r);
    f.render_widget(block, r);
    let at = if pages == 0 {
        "asking the portal".to_string()
    } else {
        format!("page {page} of {pages}")
    };
    f.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                Span::styled(format!("{} ", spinner(app)), t.accent()),
                Span::styled(format!("Finding every file · {at}"), t.text()),
            ]),
            Line::raw(""),
            key_hints(t, &[("esc", "cancel")]),
        ]),
        inner,
    );
}

fn draw_confirm_bulk(f: &mut Frame, app: &App, area: Rect, p: &super::BulkPlan) {
    let t = &app.theme;
    let r = centered(area, 78, 15 + p.new_hosts.len().min(2) as u16);
    f.render_widget(Clear, r);
    let block = panel(t, "Plan: get every match", true).padding(Padding::new(2, 2, 1, 0));
    let inner = block.inner(r);
    f.render_widget(block, r);
    let w = inner.width as usize;
    let n = p.jobs.len() as u64;
    let total = p.all.len() as u64;
    let size = if p.unknown > 0 {
        format!("{} + {} of unknown size", fmt::bytes(p.bytes), p.unknown)
    } else {
        fmt::bytes(p.bytes)
    };
    // One editable line: key, label, value (or its default in faint).
    let field = |key: &'static str, label: &'static str, val: &str, empty: &'static str| {
        let (text, style) = if val.trim().is_empty() {
            (empty.to_string(), t.faint())
        } else {
            (val.trim().to_string(), t.text())
        };
        Line::from(vec![
            Span::styled(key, t.accent()),
            Span::styled(format!("  {label:<14}"), t.dim()),
            Span::styled(fmt::truncate(&text, w.saturating_sub(20)), style),
        ])
    };
    let mut lines = vec![
        Line::from(Span::styled(fmt::truncate(&p.what, w), t.bold_accent())),
        Line::raw(""),
        field("n", "Names", &p.opts.names, "all files"),
        field("e", "Leave out", &p.opts.exclude, "nothing"),
        field("t", "Types", &p.opts.exts, "all types"),
        field("d", "Save into", &p.opts.to, "the portal's usual folders"),
        Line::from(Span::styled("─".repeat(w), t.faint())),
    ];
    let count_style = if n == 0 { t.warn() } else { t.title() };
    let mut count = vec![Span::styled(
        format!("{} file{}", fmt::count(n), if n == 1 { "" } else { "s" }),
        count_style,
    )];
    if n != total {
        count.push(Span::styled(format!(" of {}", fmt::count(total)), t.dim()));
    }
    count.push(Span::styled(
        format!(
            " from {} dataset{} · {size}",
            fmt::count(p.datasets),
            if p.datasets == 1 { "" } else { "s" }
        ),
        t.text(),
    ));
    lines.push(Line::from(count));
    // Where the first file goes, so a pattern can be checked by eye.
    match p.jobs.first() {
        Some(j) => lines.push(Line::from(Span::styled(
            format!("e.g. {}", j.dest.display()),
            t.faint(),
        ))),
        None => lines.push(Line::from(Span::styled(
            "These filters leave no files. Change them, or esc.",
            t.warn(),
        ))),
    }
    lines.push(Line::from(Span::styled(
        "Queued first, so a restart carries on where it stopped.",
        t.dim(),
    )));
    for h in p.new_hosts.iter().take(2) {
        lines.push(Line::from(Span::styled(
            format!("! files on {h}: you will be asked about it next"),
            t.warn(),
        )));
    }
    lines.push(Line::raw(""));
    lines.push(key_hints(
        t,
        &[("↵", "queue them"), ("n e t d", "edit"), ("esc", "cancel")],
    ));
    f.render_widget(Paragraph::new(lines), inner);
}

fn draw_toast(f: &mut Frame, app: &App, area: Rect) {
    let Some((text, kind, _)) = &app.toast else { return };
    let t = &app.theme;
    let color = match kind {
        ToastKind::Info => t.accent2,
        ToastKind::Good => t.good,
        ToastKind::Warn => t.warn,
        ToastKind::Bad => t.bad,
    };
    let w = (text.chars().count() as u16 + 6)
        .min(area.width.saturating_sub(4))
        .max(20);
    let lines_needed = (text.chars().count() as u16 / w.saturating_sub(4).max(1)) + 1;
    let h = lines_needed + 2;
    let r = Rect {
        x: area.x + area.width - w - 2,
        y: area.y + area.height - h - 2,
        width: w,
        height: h,
    };
    f.render_widget(Clear, r);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(color))
        .padding(Padding::horizontal(1));
    f.render_widget(
        Paragraph::new(text.as_str())
            .style(t.text())
            .wrap(Wrap { trim: true })
            .block(block),
        r,
    );
}
