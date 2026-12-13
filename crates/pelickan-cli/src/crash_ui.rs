//! The "Pelickan closed unexpectedly" prompt: shows exactly what a crash report
//! contains and, only if the person says yes, opens it as a prefilled GitHub
//! issue in their browser. Nothing is ever sent without that click.

use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;

use anyhow::Result;
use pelickan_core::crash::{self, Answer, Report};
use pelickan_core::feedback::open_in_browser;

#[derive(Debug, PartialEq, Eq)]
pub enum Choice {
    Send,
    NotNow,
    Never,
}

/// Prints the report and reads the answer. Anything unrecognised is "not now".
pub fn ask(r: &Report, input: &mut impl BufRead, out: &mut impl Write) -> Choice {
    let _ = writeln!(out, "\nPelickan closed unexpectedly. Send an anonymous report?\n");
    let _ = writeln!(out, "{}", r.environment());
    let _ = writeln!(out, "{}", r.issue_body());
    let _ = writeln!(
        out,
        "That is everything. It has no file paths, web addresses, keys or download names.\n\
         Yes opens a prefilled GitHub issue in your browser; you review it and submit it yourself."
    );
    let _ = write!(out, "[y] open the issue   [n] not now   [d] don't ask again: ");
    let _ = out.flush();
    let mut line = String::new();
    let _ = input.read_line(&mut line);
    match line.trim().to_ascii_lowercase().as_str() {
        "y" | "yes" => Choice::Send,
        "d" | "never" => Choice::Never,
        _ => Choice::NotNow,
    }
}

fn act(data: &Path, r: &Report, c: Choice) {
    match c {
        Choice::Send => {
            let url = r.issue_url();
            if open_in_browser(&url).is_err() {
                println!("Open this link to review and submit the report:\n{url}");
            } else {
                println!("Opened a prefilled GitHub issue in your browser. Nothing is sent until you submit it there.");
            }
            crash::resolve(data, Answer::Sent);
        }
        Choice::NotNow => crash::resolve(data, Answer::Dismissed),
        Choice::Never => {
            crash::resolve(data, Answer::Dismissed);
            crash::set_dont_ask(data, true);
            println!(
                "Crash reports are still saved in {}. Run `pelickan crash` to review one.",
                crash::crashes_dir(data).display()
            );
        }
    }
}

/// At launch: offer an unsent report, if a person is there to answer.
pub fn offer(data: &Path, force: bool) {
    let found = if force {
        crash::unsent_any(data)
    } else {
        crash::unsent(data)
    };
    let Some((_, r)) = found else { return };
    if !(std::io::stdin().is_terminal() && std::io::stdout().is_terminal()) {
        return;
    }
    let c = ask(&r, &mut std::io::stdin().lock(), &mut std::io::stdout());
    act(data, &r, c);
}

/// `pelickan crash`.
pub fn command(data: &Path, print: bool) -> Result<u8> {
    let Some((_, r)) = crash::unsent_any(data) else {
        println!("No unsent crash reports.");
        return Ok(0);
    };
    if print || !std::io::stdin().is_terminal() {
        println!("{}\n{}", r.environment(), r.issue_body());
        return Ok(0);
    }
    offer(data, true);
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> Report {
        Report::new(
            "tui",
            "boom",
            Some("crates/x.rs:1:1"),
            "",
            vec!["+1s start tui".into()],
        )
    }

    #[test]
    fn shows_the_report_and_reads_the_answer() {
        for (typed, want) in [
            ("y\n", Choice::Send),
            ("D\n", Choice::Never),
            ("n\n", Choice::NotNow),
            ("\n", Choice::NotNow),
            ("", Choice::NotNow),
        ] {
            let mut out = Vec::new();
            let c = ask(&report(), &mut typed.as_bytes(), &mut out);
            assert_eq!(c, want, "{typed:?}");
            let shown = String::from_utf8(out).unwrap();
            assert!(
                shown.contains("closed unexpectedly")
                    && shown.contains("Panic: boom")
                    && shown.contains("start tui")
            );
        }
    }
}
