//! Colours and text styles. A soft palette in the spirit of Charm's Lip
//! Gloss: a bright accent (the site's `branding.accent` when it has one),
//! muted greys for secondary text, and one colour each for good, warning
//! and bad. `NO_COLOR` and `--no-color` turn colour off everywhere.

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
    pub const PINK: (u8, u8, u8) = (0xF2, 0x5D, 0x94);
    pub const PURPLE: (u8, u8, u8) = (0x7D, 0x56, 0xF4);
    pub const MINT: (u8, u8, u8) = (0x04, 0xB5, 0x75);
    pub const AMBER: (u8, u8, u8) = (0xF5, 0xA5, 0x24);
    pub const RED: (u8, u8, u8) = (0xFF, 0x5F, 0x5F);
    pub const TEXT: (u8, u8, u8) = (0xE6, 0xE1, 0xF0);
    pub const DIM: (u8, u8, u8) = (0x8A, 0x84, 0x9A);
    pub const FAINT: (u8, u8, u8) = (0x4A, 0x45, 0x58);
    pub const SURFACE: (u8, u8, u8) = (0x26, 0x22, 0x33);
    pub const INK: (u8, u8, u8) = (0x1A, 0x17, 0x24);
}

/// Colours for the TUI. `accent` follows the site's branding.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub accent: Color,
    pub accent2: Color,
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
    pub fn new(accent: Option<(u8, u8, u8)>) -> Theme {
        let color = std::env::var_os("NO_COLOR").is_none() && COLOR.load(Ordering::Relaxed);
        if !color {
            return Theme {
                accent: Color::Reset,
                accent2: Color::Reset,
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
            accent: c(accent.unwrap_or(rgb::PINK)),
            accent2: c(rgb::PURPLE),
            good: c(rgb::MINT),
            warn: c(rgb::AMBER),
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
    pub fn pill2(&self) -> Style {
        if self.color {
            Style::default()
                .fg(self.text)
                .bg(self.accent2)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().add_modifier(Modifier::BOLD)
        }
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
    paint(s, rgb::PINK)
}

pub fn good(s: &str) -> String {
    paint(s, rgb::MINT)
}

pub fn warn(s: &str) -> String {
    paint(s, rgb::AMBER)
}

pub fn bad(s: &str) -> String {
    paint(s, rgb::RED)
}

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
