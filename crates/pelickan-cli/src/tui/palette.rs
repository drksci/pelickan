//! The command palette: every action in one searchable list.
//!
//! `:` or Ctrl-K opens it. It lists what applies on the current screen,
//! shows each action's key, and filters as you type (fuzzy: the letters
//! only have to appear in order). New actions are one line in `ACTIONS`.

use super::Screen;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Open,
    Get,
    GetAll,
    Search,
    Filters,
    NextPage,
    PrevPage,
    Refresh,
    Tick,
    TickAll,
    PortalPage,
    AddPortal,
    SetDefault,
    Downloads,
    Libraries,
    RetryFailed,
    ClearFinished,
    Back,
    Feedback,
    Help,
    Quit,
}

/// Where an action makes sense.
#[derive(Clone, Copy)]
pub enum Where {
    Always,
    On(&'static [Screen]),
}

pub struct Entry {
    pub action: Action,
    pub label: &'static str,
    /// The key that does the same thing, shown beside the label.
    pub key: &'static str,
    pub when: Where,
}

use Screen::{Collections, Dataset, Datasets, Sites};

pub const ACTIONS: &[Entry] = &[
    Entry {
        action: Action::Open,
        label: "Open",
        key: "↵",
        when: Where::On(&[Sites, Collections, Datasets]),
    },
    Entry {
        action: Action::Get,
        label: "Get this (selected file, ticked files or dataset)",
        key: "g",
        when: Where::On(&[Datasets, Dataset]),
    },
    Entry {
        action: Action::GetAll,
        label: "Get everything here (all files, or every match of the search)",
        key: "b",
        when: Where::On(&[Datasets, Dataset]),
    },
    Entry {
        action: Action::Search,
        label: "Search",
        key: "/",
        when: Where::On(&[Collections, Datasets, Dataset]),
    },
    Entry {
        action: Action::Filters,
        label: "Filter the list",
        key: "tab",
        when: Where::On(&[Datasets]),
    },
    Entry {
        action: Action::NextPage,
        label: "Next page",
        key: "]",
        when: Where::On(&[Datasets]),
    },
    Entry {
        action: Action::PrevPage,
        label: "Previous page",
        key: "[",
        when: Where::On(&[Datasets]),
    },
    Entry {
        action: Action::Refresh,
        label: "Refresh",
        key: "r",
        when: Where::On(&[Collections, Datasets]),
    },
    Entry {
        action: Action::Tick,
        label: "Tick or untick the file",
        key: "␣",
        when: Where::On(&[Dataset]),
    },
    Entry {
        action: Action::TickAll,
        label: "Tick or untick all files",
        key: "a",
        when: Where::On(&[Dataset]),
    },
    Entry {
        action: Action::PortalPage,
        label: "Show this dataset's page on the portal",
        key: "o",
        when: Where::On(&[Dataset]),
    },
    Entry {
        action: Action::AddPortal,
        label: "Add a portal",
        key: "a",
        when: Where::On(&[Sites]),
    },
    Entry {
        action: Action::SetDefault,
        label: "Make this portal the default",
        key: "d",
        when: Where::On(&[Sites]),
    },
    Entry {
        action: Action::Downloads,
        label: "Activity (downloads)",
        key: "t",
        when: Where::Always,
    },
    Entry {
        action: Action::Libraries,
        label: "Libraries (download folders, free space)",
        key: "L",
        when: Where::Always,
    },
    Entry {
        action: Action::RetryFailed,
        label: "Retry failed downloads",
        key: "r in downloads",
        when: Where::Always,
    },
    Entry {
        action: Action::ClearFinished,
        label: "Clear finished downloads",
        key: "x in downloads",
        when: Where::Always,
    },
    Entry {
        action: Action::Back,
        label: "Go back",
        key: "esc",
        when: Where::Always,
    },
    Entry {
        action: Action::Feedback,
        label: "Send feedback (opens a GitHub issue)",
        key: "f",
        when: Where::Always,
    },
    Entry {
        action: Action::Help,
        label: "Keys and help",
        key: "?",
        when: Where::Always,
    },
    Entry {
        action: Action::Quit,
        label: "Quit",
        key: "q",
        when: Where::Always,
    },
];

/// Fuzzy score: `None` if `query`'s letters don't appear in order in
/// `text`; otherwise higher is better (earlier and tighter matches win).
pub fn score(query: &str, text: &str) -> Option<i32> {
    let mut s = 0;
    let mut last: Option<usize> = None;
    let hay: Vec<char> = text.to_lowercase().chars().collect();
    let mut from = 0;
    for qc in query.to_lowercase().chars().filter(|c| !c.is_whitespace()) {
        let i = (from..hay.len()).find(|&i| hay[i] == qc)?;
        s += 10;
        if last.is_some_and(|l| i == l + 1) {
            s += 8; // consecutive
        }
        if i == 0 || hay[i - 1] == ' ' {
            s += 6; // start of a word
        }
        s -= (i - from) as i32 / 4;
        last = Some(i);
        from = i + 1;
    }
    Some(s)
}

/// The entries to show for `query` on `screen`, best first.
pub fn matches(screen: Screen, query: &str) -> Vec<&'static Entry> {
    let mut v: Vec<(i32, usize, &Entry)> = ACTIONS
        .iter()
        .enumerate()
        .filter(|(_, e)| match e.when {
            Where::Always => true,
            Where::On(s) => s.contains(&screen),
        })
        .filter_map(|(i, e)| score(query, e.label).map(|s| (s, i, e)))
        .collect();
    // Empty query keeps the table order; otherwise best score, then order.
    v.sort_by_key(|(s, i, _)| (-s, *i));
    v.into_iter().map(|(_, _, e)| e).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_needs_letters_in_order() {
        assert!(score("dl", "Downloads").is_some());
        assert!(score("sd", "Downloads").is_none());
        assert!(score("", "anything").is_some());
    }

    #[test]
    fn tighter_matches_rank_first() {
        let m = matches(Screen::Datasets, "retry");
        assert_eq!(m.first().map(|e| e.action), Some(Action::RetryFailed));
        let m = matches(Screen::Dataset, "tick");
        assert!(m.iter().any(|e| e.action == Action::TickAll));
    }

    #[test]
    fn screen_context_filters() {
        assert!(!matches(Screen::Sites, "").iter().any(|e| e.action == Action::Get));
        assert!(matches(Screen::Sites, "")
            .iter()
            .any(|e| e.action == Action::AddPortal));
        assert!(matches(Screen::Dataset, "")
            .iter()
            .any(|e| e.action == Action::Get));
    }
}
