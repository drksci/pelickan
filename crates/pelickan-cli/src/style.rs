//! Colours and text styles, after DESIGN.md §6: pelican colours (yellow,
//! white and black) in the spirit of Charm's Lip Gloss. Yellow is the accent,
//! pale yellow is kept for highlights such as "new" counts, muted greys carry secondary text, and there is one
//! colour each for good, warning and bad. `NO_COLOR` and `--no-color` turn
//! colour off everywhere; every state is also told by a mark or a word.

use std::io::IsTerminal;
use std::sync::atomic::{AtomicBool, Ordering};

use ratatui::style::{Color, Modifier, Style};

static COLOR: AtomicBool = AtomicBool::new(true);

/// Decide once at start-up whether to use colour on stdout.
pub fn init_color(no_color_flag: bool) {
    let on = !no_color_flag && std::env::var_os("NO_COLOR").is_none() && std::io::stdout().is_terminal();
    COLOR.store(on, Ordering::Relaxed);
}

pub fn color_on() -> bool {
    COLOR.load(Ordering::Relaxed)
}

/// The palette, as RGB.
pub mod rgb {
    /// Pelican yellow: the accent.
    pub const YELLOW: (u8, u8, u8) = (0xFF, 0xC7, 0x2C);
    /// Pale yellow: highlights such as "new" counts.
    pub const PALE: (u8, u8, u8) = (0xFF, 0xE0, 0x8A);
    /// Off-white: selected text, and the site pill's background.
    pub const WHITE: (u8, u8, u8) = (0xF5, 0xF5, 0xF0);
    pub const MINT: (u8, u8, u8) = (0x3D, 0xD6, 0x8C);
    pub const ORANGE: (u8, u8, u8) = (0xFF, 0x8A, 0x3D);
    pub const RED: (u8, u8, u8) = (0xFF, 0x5F, 0x5F);
    pub const TEXT: (u8, u8, u8) = (0xF5, 0xF5, 0xF0);
    pub const DIM: (u8, u8, u8) = (0x8C, 0x8A, 0x84);
    pub const FAINT: (u8, u8, u8) = (0x3A, 0x39, 0x36);
    pub const SURFACE: (u8, u8, u8) = (0x1C, 0x1B, 0x19);
    pub const INK: (u8, u8, u8) = (0x0E, 0x0E, 0x0E);
}

/// Colours for the TUI. A site's own `branding.accent` only colours its
/// dot on the sites screen, so every portal looks like Pelickan.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub accent: Color,
    pub accent2: Color,
    pub soft: Color,
    pub good: Color,
    pub warn: Color,
    pub bad: Color,
    pub text: Color,
    pub dim: Color,
    pub faint: Color,
    pub surface: Color,
    pub ink: Color,
    pub color: bool,
}

fn c((r, g, b): (u8, u8, u8)) -> Color {
    Color::Rgb(r, g, b)
}

impl Theme {
    pub fn new() -> Theme {
        let color = std::env::var_os("NO_COLOR").is_none() && COLOR.load(Ordering::Relaxed);
        if !color {
            return Theme {
                accent: Color::Reset,
                accent2: Color::Reset,
                soft: Color::Reset,
                good: Color::Reset,
                warn: Color::Reset,
                bad: Color::Reset,
                text: Color::Reset,
                dim: Color::Reset,
                faint: Color::Reset,
                surface: Color::Reset,
                ink: Color::Reset,
                color,
            };
        }
        Theme {
            accent: c(rgb::YELLOW),
            accent2: c(rgb::PALE),
            soft: c(rgb::WHITE),
            good: c(rgb::MINT),
            warn: c(rgb::ORANGE),
            bad: c(rgb::RED),
            text: c(rgb::TEXT),
            dim: c(rgb::DIM),
            faint: c(rgb::FAINT),
            surface: c(rgb::SURFACE),
            ink: c(rgb::INK),
            color,
        }
    }

    pub fn text(&self) -> Style {
        Style::default().fg(self.text)
    }
    pub fn dim(&self) -> Style {
        Style::default().fg(self.dim)
    }
    pub fn faint(&self) -> Style {
        Style::default().fg(self.faint)
    }
    pub fn accent(&self) -> Style {
        Style::default().fg(self.accent)
    }
    pub fn bold_accent(&self) -> Style {
        self.accent().add_modifier(Modifier::BOLD)
    }
    pub fn title(&self) -> Style {
        Style::default().fg(self.text).add_modifier(Modifier::BOLD)
    }
    /// A filled label: dark text on the accent, like a Lip Gloss badge.
    pub fn pill(&self) -> Style {
        if self.color {
            Style::default()
                .fg(self.ink)
                .bg(self.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        }
    }
    /// The site's pill: black text on off-white.
    pub fn pill2(&self) -> Style {
        if self.color {
            Style::default()
                .fg(self.ink)
                .bg(self.soft)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().add_modifier(Modifier::BOLD)
        }
    }
    /// The selected row: bold off-white on the surface colour.
    pub fn selected(&self) -> Style {
        if self.color {
            Style::default()
                .fg(self.soft)
                .bg(self.surface)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().add_modifier(Modifier::BOLD)
        }
    }
    /// Background of the selected row, for the cells around its text.
    pub fn row(&self, selected: bool) -> Style {
        if selected && self.color {
            Style::default().bg(self.surface)
        } else {
            Style::default()
        }
    }
    pub fn good(&self) -> Style {
        Style::default().fg(self.good)
    }
    pub fn warn(&self) -> Style {
        Style::default().fg(self.warn)
    }
    pub fn bad(&self) -> Style {
        Style::default().fg(self.bad)
    }
    pub fn soft_text(&self) -> Style {
        Style::default().fg(self.soft)
    }
    pub fn border(&self, focused: bool) -> Style {
        if focused {
            Style::default().fg(self.accent)
        } else {
            Style::default().fg(self.faint)
        }
    }
}

/// ANSI colouring for CLI output.
pub fn paint(s: &str, (r, g, b): (u8, u8, u8)) -> String {
    if color_on() {
        format!("\x1b[38;2;{r};{g};{b}m{s}\x1b[0m")
    } else {
        s.to_string()
    }
}

pub fn bold(s: &str) -> String {
    if color_on() {
        format!("\x1b[1m{s}\x1b[0m")
    } else {
        s.to_string()
    }
}

pub fn dim(s: &str) -> String {
    paint(s, rgb::DIM)
}

pub fn accent(s: &str) -> String {
    paint(s, rgb::YELLOW)
}

pub fn good(s: &str) -> String {
    paint(s, rgb::MINT)
}

pub fn warn(s: &str) -> String {
    paint(s, rgb::ORANGE)
}

pub fn bad(s: &str) -> String {
    paint(s, rgb::RED)
}

/// Sparkline levels, low to high.
pub const SPARK: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];

/// Spinner frames (braille dots, as in Bubble Tea's default spinner).
pub const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// Width in terminal cells, ignoring ANSI escapes.
pub fn visible_width(s: &str) -> usize {
    let mut w = 0;
    let mut in_esc = false;
    for ch in s.chars() {
        if in_esc {
            if ch == 'm' {
                in_esc = false;
            }
        } else if ch == '\x1b' {
            in_esc = true;
        } else {
            w += 1;
        }
    }
    w
}

/// Pad a possibly coloured string to `width` cells.
pub fn pad(s: &str, width: usize) -> String {
    let w = visible_width(s);
    if w >= width {
        s.to_string()
    } else {
        format!("{s}{}", " ".repeat(width - w))
    }
}
