//! Drawing. Every screen is a header, a body in rounded panels, and a
//! footer of key hints, with toasts and overlays on top.

use ratatui::layout::{Alignment, Constraint, Layout, Margin, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Padding, Paragraph, Wrap};
use ratatui::Frame;

use super::{App, DlStatus, Focus, InputKind, Load, Overlay, Screen, ToastKind};
use crate::fmt;
use crate::style::{Theme, SPINNER};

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
        Some(Overlay::Downloads) => draw_downloads(f, app, area),
        Some(Overlay::AllowHost { host, jobs }) => draw_allow_host(f, app, area, &host, jobs.len()),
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
    let mut left = vec![Span::styled(" ◆ pelickan ", t.pill2()), Span::raw(" ")];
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
                t.pill(),
            ));
            left.push(Span::styled(format!(" {short}"), t.faint()));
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

fn draw_footer(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let hints: Vec<(&str, &str)> = match app.screen() {
        Screen::Sites => vec![
            ("↵", "open"),
            ("a", "add portal"),
            ("d", "default"),
            ("t", "downloads"),
            ("?", "help"),
            ("q", "quit"),
        ],
        Screen::Collections => vec![
            ("↵", "open"),
            ("/", "search"),
            ("esc", "sites"),
            ("t", "downloads"),
            ("?", "help"),
            ("q", "quit"),
        ],
        Screen::Datasets => {
            if app.focus == Focus::Filters {
                vec![
                    ("␣", "toggle"),
                    ("c", "clear"),
                    ("tab", "list"),
                    ("n/p", "page"),
                    ("esc", "back"),
                ]
            } else {
                vec![
                    ("↵", "open"),
                    ("g", "get"),
                    ("/", "search"),
                    ("tab", "filters"),
                    ("n/p", "page"),
                    ("esc", "back"),
                    ("?", "help"),
                ]
            }
        }
        Screen::Dataset => vec![
            ("↵/g", "get"),
            ("␣", "tick"),
            ("a", "all"),
            ("G", "get all"),
            ("o", "portal link"),
            ("t", "downloads"),
            ("esc", "back"),
        ],
    };
    f.render_widget(
        Paragraph::new(key_hints(t, &hints)).block(Block::new().padding(Padding::horizontal(2))),
        area,
    );
}

/// First row to show so `sel` stays visible, for items `h` rows tall.
fn window(sel: usize, h: usize, rows: usize, len: usize) -> usize {
    let per = (rows / h.max(1)).max(1);
    if len <= per {
        0
    } else {
        sel.saturating_sub(per / 2).min(len - per)
    }
}

fn marker<'a>(t: &Theme, selected: bool) -> Span<'a> {
    if selected {
        Span::styled("┃ ", t.accent())
    } else {
        Span::raw("  ")
    }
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
        let name_style = if sel {
            Style::default().fg(accent).add_modifier(Modifier::BOLD)
        } else {
            t.title()
        };
        let mut first = vec![
            marker(t, sel),
            Span::styled("● ", Style::default().fg(accent)),
            Span::styled(s.template.name.clone(), name_style),
        ];
        if Some(s.id()) == default.as_deref() {
            first.push(Span::styled("  default", t.faint()));
        }
        lines.push(Line::from(first));
        lines.push(Line::from(vec![
            marker(t, sel),
            Span::raw("  "),
            Span::styled(s.template.summary.clone().unwrap_or_default(), t.dim()),
        ]));
        lines.push(Line::from(vec![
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
        ]));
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
        lines.push(Line::from(vec![
            marker(t, sel),
            Span::styled(
                format!("{:<label_w$}", fmt::truncate(&c.label, label_w.saturating_sub(1))),
                if sel { t.bold_accent() } else { t.text() },
            ),
            Span::styled(
                format!("{:>count_w$}  ", fmt::count(count)),
                if sel { t.text() } else { t.dim() },
            ),
            Span::styled(
                mini_bar(count as f64 / max, bar_w),
                if sel { t.accent() } else { t.faint() },
            ),
        ]));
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
                lines.push(Line::from(Span::styled(
                    site.facet_label(field).to_uppercase(),
                    t.faint().add_modifier(Modifier::BOLD),
                )));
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
            let box_ = if *active { "☑ " } else { "☐ " };
            let cnt = if *count > 0 {
                fmt::count(*count)
            } else {
                String::new()
            };
            let label_w = w.saturating_sub(cnt.len() + 6);
            lines.push(Line::from(vec![
                marker(t, sel),
                Span::styled(box_, if *active { t.accent() } else { t.faint() }),
                Span::styled(
                    format!("{:<label_w$} ", fmt::truncate(&label, label_w)),
                    if *active || sel { t.text() } else { t.dim() },
                ),
                Span::styled(cnt, t.faint()),
            ]));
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
    let start = window(app.ds_sel, 3, inner.height as usize, r.results.len());
    let w = inner.width as usize;
    let mut lines = Vec::new();
    for (i, d) in r.results.iter().enumerate().skip(start) {
        let sel = i == app.ds_sel && app.focus == Focus::List;
        let files = d.resources().len();
        let formats = d.formats();
        let mut meta = vec![
            marker(t, sel),
            Span::styled(
                fmt::truncate(d.name(), 28),
                if sel { t.accent() } else { t.dim() },
            ),
            Span::styled("  ", t.faint()),
        ];
        for fm in formats.iter().take(5) {
            meta.push(Span::styled(
                format!(" {} ", fmt::truncate(fm, 10)),
                badge(t, sel),
            ));
            meta.push(Span::raw(" "));
        }
        meta.push(Span::styled(
            format!(
                " {} file{} · {}",
                files,
                if files == 1 { "" } else { "s" },
                fmt::ago(d.modified())
            ),
            t.faint(),
        ));
        lines.push(Line::from(vec![
            marker(t, sel),
            Span::styled(
                fmt::truncate(d.title(), w.saturating_sub(3)),
                if sel { t.bold_accent() } else { t.title() },
            ),
        ]));
        lines.push(Line::from(meta));
        lines.push(Line::raw(""));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

fn badge(t: &Theme, sel: bool) -> Style {
    if !t.color {
        return Style::default().add_modifier(Modifier::BOLD);
    }
    if sel {
        Style::default().fg(t.ink).bg(t.accent)
    } else {
        Style::default().fg(t.text).bg(t.surface)
    }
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
    let files_h = (res.len() as u16 + 3).clamp(5, area.height / 2);
    let [top, files] = Layout::vertical([Constraint::Min(8), Constraint::Length(files_h)]).areas(area);

    // About: title, meta, fields, description.
    let block = panel(t, "About", false);
    let inner = block.inner(top);
    f.render_widget(block, top);
    let mut lines = vec![
        Line::from(Span::styled(d.title().to_string(), t.bold_accent())),
        Line::from(vec![
            Span::styled(d.name().to_string(), t.text()),
            Span::styled(
                format!(
                    "  ·  updated {}  ·  {}",
                    d.modified()
                        .map(|m| m.chars().take(10).collect::<String>())
                        .unwrap_or_else(|| "—".into()),
                    d.licence().unwrap_or("no licence given")
                ),
                t.dim(),
            ),
        ]),
        Line::from(Span::styled(site.dataset_page(&d), t.faint())),
        Line::raw(""),
    ];
    let fields = site.fields(&d, false);
    let kw = fields
        .iter()
        .map(|(k, _)| k.chars().count())
        .max()
        .unwrap_or(0)
        .min(22);
    for (k, v) in &fields {
        lines.push(Line::from(vec![
            Span::styled(format!("{:<kw$}  ", fmt::truncate(k, kw)), t.dim()),
            Span::styled(
                fmt::truncate(&fmt::one_line(v), inner.width as usize - kw - 2),
                t.text(),
            ),
        ]));
    }
    if let Some(n) = d.notes() {
        lines.push(Line::raw(""));
        lines.push(Line::from(Span::styled(fmt::one_line(n), t.text())));
    }
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);

    // Files.
    let noun = site.template.resource_noun();
    let title = format!(
        "{} {}{}",
        res.len(),
        noun[if res.len() == 1 { 0 } else { 1 }],
        if app.ticked.is_empty() {
            String::new()
        } else {
            format!("  ·  {} ticked", app.ticked.len())
        }
    );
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
        let state = downloaded
            .iter()
            .rev()
            .find(|x| x.job.label == name)
            .map(|x| &x.status);
        let (mark, mark_style) = match state {
            Some(DlStatus::Done { .. }) | Some(DlStatus::Exists) => ("✓ got", Style::default().fg(t.good)),
            Some(DlStatus::Running) => ("↓ …", t.accent()),
            Some(DlStatus::Queued) => ("· queued", t.dim()),
            Some(DlStatus::NeedsPerson) => ("! person", Style::default().fg(t.warn)),
            Some(DlStatus::NewHost(_)) => ("! host", Style::default().fg(t.warn)),
            Some(DlStatus::Failed(_)) => ("✗ failed", Style::default().fg(t.bad)),
            None => ("", t.dim()),
        };
        let fmt_s = r.format().unwrap_or("—").to_ascii_uppercase();
        let size = fmt::size(r.size(site.template.size_field()));
        let name_w = w.saturating_sub(4 + 10 + 11 + 10);
        lines.push(Line::from(vec![
            marker(t, sel),
            Span::styled(
                if ticked { "☑ " } else { "☐ " },
                if ticked { t.accent() } else { t.faint() },
            ),
            Span::styled(
                format!("{:<name_w$}", fmt::truncate(&r.label(), name_w.saturating_sub(1))),
                if sel { t.bold_accent() } else { t.text() },
            ),
            Span::styled(format!("{:<10}", fmt::truncate(&fmt_s, 9)), t.dim()),
            Span::styled(format!("{:>10} ", size), t.dim()),
            Span::styled(format!(" {mark}"), mark_style),
        ]));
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
    let r = centered(area, 76, 22);
    f.render_widget(Clear, r);
    let block = panel(t, "Keys", true)
        .title_bottom(Line::from(Span::styled(" esc close ", t.faint())).right_aligned());
    let inner = block.inner(r);
    f.render_widget(block, r);
    let rows: &[(&str, &str)] = &[
        ("↵  →  l", "open"),
        ("esc  ←  h", "back"),
        ("↑ ↓  j k", "move"),
        ("PgUp PgDn Home End", "jump"),
        ("/", "search (site, or within a list)"),
        ("g", "get the file, the ticked files, or the dataset"),
        ("G", "get every file of the dataset"),
        ("␣", "tick a file, or toggle a filter"),
        ("a", "tick all files · add a portal (sites)"),
        ("tab", "move between list and filters"),
        ("n  p", "next and previous page"),
        ("t", "downloads"),
        ("r", "refresh · retry failed (downloads)"),
        ("o", "show the dataset's page on the portal"),
        ("?", "this help"),
        ("q  ctrl-c", "quit"),
    ];
    let mut lines: Vec<Line> = rows
        .iter()
        .map(|(k, d)| {
            Line::from(vec![
                Span::styled(format!("{k:<20}"), t.accent()),
                Span::styled(*d, t.text()),
            ])
        })
        .collect();
    lines.push(Line::raw(""));
    lines.push(Line::from(Span::styled(
        "Files are saved under your download folder; interrupted gets resume.",
        t.faint(),
    )));
    f.render_widget(Paragraph::new(lines), inner);
}

fn progress_bar<'a>(t: &Theme, frac: Option<f64>, width: usize, tick: u64) -> Vec<Span<'a>> {
    match frac {
        Some(fr) => {
            let filled = ((fr.clamp(0.0, 1.0)) * width as f64).round() as usize;
            vec![
                Span::styled("━".repeat(filled), t.accent()),
                Span::styled("━".repeat(width - filled), t.faint()),
            ]
        }
        None => {
            // Unknown size: a sliding block.
            let pos = (tick as usize) % width.max(1);
            let mut s = Vec::new();
            for i in 0..width {
                let near = (i as isize - pos as isize).unsigned_abs() < 3;
                s.push(Span::styled("━", if near { t.accent() } else { t.faint() }));
            }
            s
        }
    }
}

fn draw_downloads(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let want = (app.downloads.len() as u16).max(1) + 7;
    let r = centered(
        area,
        area.width.saturating_sub(8).min(110),
        want.min(area.height.saturating_sub(4)),
    );
    f.render_widget(Clear, r);
    let (running, queued, done, failed) = app.download_summary();
    let block = panel(t, "Downloads", true).title_bottom(
        Line::from(vec![
            Span::styled(" r ", t.accent()),
            Span::styled("retry failed ", t.dim()),
            Span::styled("• ", t.faint()),
            Span::styled("x ", t.accent()),
            Span::styled("clear finished ", t.dim()),
            Span::styled("• ", t.faint()),
            Span::styled("esc ", t.accent()),
            Span::styled("close ", t.dim()),
        ])
        .right_aligned(),
    );
    let inner = block.inner(r);
    f.render_widget(block, r);
    let mut lines = vec![
        Line::from(vec![
            Span::styled(
                format!("{running} running"),
                if running > 0 { t.bold_accent() } else { t.dim() },
            ),
            Span::styled(" · ", t.faint()),
            Span::styled(format!("{queued} queued"), t.dim()),
            Span::styled(" · ", t.faint()),
            Span::styled(format!("{done} done"), Style::default().fg(t.good)),
            Span::styled(" · ", t.faint()),
            Span::styled(
                format!("{failed} need attention"),
                if failed > 0 {
                    Style::default().fg(t.warn)
                } else {
                    t.dim()
                },
            ),
            Span::styled(format!("      {}/s", fmt::bytes(app.speed() as u64)), t.accent()),
        ]),
        Line::from(Span::styled(app.dirs.downloads.display().to_string(), t.faint())),
        Line::raw(""),
    ];
    if app.downloads.is_empty() {
        lines.push(Line::from(Span::styled(
            "Nothing yet. Press g on a file or a dataset to get it.",
            t.dim(),
        )));
        f.render_widget(Paragraph::new(lines), inner);
        return;
    }
    let w = inner.width as usize;
    let name_w = (w / 3).max(16);
    let bar_w = w.saturating_sub(name_w + 34).clamp(10, 40);
    let rows = (inner.height as usize).saturating_sub(3);
    let start = window(app.dl_sel, 1, rows, app.downloads.len());
    for (i, d) in app.downloads.iter().enumerate().skip(start).take(rows) {
        let sel = i == app.dl_sel;
        let mut spans = vec![
            marker(t, sel),
            Span::styled(
                format!("{:<name_w$} ", fmt::truncate(&d.job.label, name_w)),
                if sel { t.bold_accent() } else { t.text() },
            ),
        ];
        match &d.status {
            DlStatus::Running => {
                let frac = d
                    .total
                    .filter(|t| *t > 0)
                    .map(|tot| d.written as f64 / tot as f64);
                spans.extend(progress_bar(t, frac, bar_w, app.tick));
                spans.push(Span::styled(
                    match (frac, d.total) {
                        (Some(fr), Some(tot)) => format!(
                            " {:>3}%  {} / {}",
                            (fr * 100.0) as u32,
                            fmt::bytes(d.written),
                            fmt::bytes(tot)
                        ),
                        _ => format!("  {}", fmt::bytes(d.written)),
                    },
                    t.dim(),
                ));
            }
            DlStatus::Queued => {
                spans.extend(progress_bar(t, Some(0.0), bar_w, 0));
                spans.push(Span::styled("  queued", t.faint()));
            }
            DlStatus::Done { bytes } => {
                spans.extend(progress_bar(t, Some(1.0), bar_w, 0));
                spans.push(Span::styled(
                    format!("  ✓ {}", fmt::bytes(*bytes)),
                    Style::default().fg(t.good),
                ));
            }
            DlStatus::Exists => spans.push(Span::styled("= already on disk", t.dim())),
            DlStatus::NeedsPerson => spans.push(Span::styled(
                format!("! needs a person · pelickan session set {}", d.site_id),
                Style::default().fg(t.warn),
            )),
            DlStatus::NewHost(h) => spans.push(Span::styled(
                format!("! not allowed: {h}"),
                Style::default().fg(t.warn),
            )),
            DlStatus::Failed(e) => spans.push(Span::styled(format!("✗ {e}"), Style::default().fg(t.bad))),
        }
        lines.push(Line::from(spans));
    }
    f.render_widget(Paragraph::new(lines), inner);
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
