//! A preview as plain lines, for the CLI (`pelickan preview`) and the TUI's
//! preview panel. The desktop and Android app draws the same `Peek` in HTML.

use pelickan_core::preview::Peek;

use crate::fmt;

/// One line of a preview, and whether it is a note about the preview rather
/// than the file's own content (the TUI dims notes).
pub struct PeekLine {
    pub text: String,
    pub note: bool,
}

fn note(text: impl Into<String>) -> PeekLine {
    PeekLine {
        text: text.into(),
        note: true,
    }
}

fn body(text: impl Into<String>) -> PeekLine {
    PeekLine {
        text: text.into(),
        note: false,
    }
}

fn plural(n: usize, one: &str) -> String {
    format!("{} {one}{}", fmt::count(n as u64), if n == 1 { "" } else { "s" })
}

/// The preview laid out in `width` columns.
pub fn lines(p: &Peek, width: usize) -> Vec<PeekLine> {
    let width = width.max(20);
    let mut out = Vec::new();
    match p {
        Peek::Archive {
            entries,
            total,
            bytes,
        } => {
            let dirs = entries.iter().filter(|e| e.dir).count();
            let files = total.saturating_sub(dirs);
            out.push(note(if *bytes > 0 {
                format!(
                    "{} inside, {} unpacked",
                    plural(files, "file"),
                    fmt::bytes(*bytes)
                )
            } else {
                format!("{} inside", plural(files, "file"))
            }));
            let size_w = 10;
            let name_w = width.saturating_sub(size_w + 2);
            for e in entries.iter().filter(|e| !e.dir) {
                out.push(body(format!(
                    "{:<name_w$}  {:>size_w$}",
                    fmt::truncate_middle(&e.name, name_w),
                    fmt::bytes(e.size)
                )));
            }
            if *total > entries.len() {
                out.push(note(format!(
                    "And {} more.",
                    fmt::count((total - entries.len()) as u64)
                )));
            }
        }
        Peek::Table { header, rows, more } => {
            let cols = rows.iter().map(Vec::len).chain([header.len()]).max().unwrap_or(0);
            let cell = |r: &[String], i: usize| r.get(i).map(|c| fmt::one_line(c)).unwrap_or_default();
            // Each column as wide as its widest cell, up to 24, in the order given.
            let mut ws: Vec<usize> = (0..cols)
                .map(|i| {
                    std::iter::once(header.as_slice())
                        .chain(rows.iter().map(Vec::as_slice))
                        .map(|r| cell(r, i).chars().count())
                        .max()
                        .unwrap_or(0)
                        .clamp(1, 24)
                })
                .collect();
            // Columns that don't fit are left out; the note says how many.
            let mut used = 0;
            let mut shown = 0;
            for w in &ws {
                if used + w + 2 > width && shown > 0 {
                    break;
                }
                used += w + 2;
                shown += 1;
            }
            ws.truncate(shown);
            let row = |r: &[String]| {
                ws.iter()
                    .enumerate()
                    .map(|(i, w)| format!("{:<w$}", fmt::truncate(&cell(r, i), *w)))
                    .collect::<Vec<_>>()
                    .join("  ")
                    .trim_end()
                    .to_string()
            };
            out.push(body(row(header)));
            out.push(body("─".repeat(used.saturating_sub(2).min(width))));
            for r in rows {
                out.push(body(row(r)));
            }
            let mut n = if *more {
                format!(
                    "The first {}. Get the file for the rest.",
                    plural(rows.len(), "row")
                )
            } else {
                format!("All {}.", plural(rows.len(), "row"))
            };
            if shown < cols {
                n.push_str(&format!(" {} of {} columns fit here.", shown, cols));
            }
            out.push(note(n));
        }
        Peek::Text { text, more } => {
            for l in text.lines() {
                let l = l.replace('\t', "    ");
                out.push(body(fmt::truncate(&l, width)));
            }
            if *more {
                out.push(note("The start of the file. Get it for the rest."));
            }
        }
        Peek::Image {
            mime,
            width: w,
            height: h,
            ..
        } => {
            let kind = mime.strip_prefix("image/").unwrap_or(mime).to_uppercase();
            out.push(note(match (w, h) {
                (Some(w), Some(h)) => format!(
                    "A {kind} image, {} × {} pixels. The terminal can't show it: get the file, or open it in the Pelickan app.",
                    fmt::count(*w as u64),
                    fmt::count(*h as u64)
                ),
                _ => format!("A {kind} image. The terminal can't show it: get the file, or open it in the Pelickan app."),
            }));
        }
        Peek::Pdf { version, pages } => {
            let mut s = String::from("A PDF");
            if let Some(n) = pages {
                s.push_str(&format!(" of {}", plural(*n as usize, "page")));
            }
            if let Some(v) = version {
                s.push_str(&format!(" (version {v})"));
            }
            s.push_str(". Pages aren't shown yet: get the file to read it.");
            out.push(note(s));
        }
        Peek::Other { what } => {
            let mut c = what.chars();
            let what: String = c
                .next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default();
            out.push(note(format!("{what}.")));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use pelickan_core::preview::Entry;

    fn text(p: &Peek, w: usize) -> Vec<String> {
        lines(p, w).into_iter().map(|l| l.text).collect()
    }

    #[test]
    fn archives_list_files_and_count_the_rest() {
        let p = Peek::Archive {
            entries: vec![
                Entry {
                    name: "data/".into(),
                    size: 0,
                    dir: true,
                },
                Entry {
                    name: "data/a.shp".into(),
                    size: 2048,
                    dir: false,
                },
            ],
            total: 5,
            bytes: 0,
        };
        let t = text(&p, 40);
        assert_eq!(t[0], "4 files inside");
        assert!(
            t[1].starts_with("data/a.shp") && t[1].ends_with("2.0 KiB"),
            "{t:?}"
        );
        assert_eq!(t[2], "And 3 more.");
    }

    #[test]
    fn tables_line_up_and_say_what_is_left_out() {
        let p = Peek::Table {
            header: vec!["site".into(), "value".into(), "notes".into()],
            rows: vec![vec![
                "A1".into(),
                "12.5".into(),
                "a long note that goes on".into(),
            ]],
            more: true,
        };
        let t = text(&p, 80);
        assert_eq!(t[0], "site  value  notes");
        assert_eq!(t[2], "A1    12.5   a long note that goes on");
        assert_eq!(t[3], "The first 1 row. Get the file for the rest.");
        let narrow = text(&p, 20);
        assert!(narrow[3].ends_with("2 of 3 columns fit here."), "{narrow:?}");
    }
}
