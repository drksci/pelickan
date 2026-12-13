# Crash reports and safe mode

Status: built (TUI/CLI and the Tauri shell). Code: `crates/pelickan-core/src/crash.rs`, `crates/pelickan-cli/src/crash_ui.rs`.

## Goals

- When Pelickan panics, put the terminal back, save a report locally, and say so.
- Next launch, offer to send it. Sending is the person's click on a prefilled GitHub issue. There is no silent upload and no token.
- After two crashes in a row, start in safe mode so a bad stored state cannot trap someone in a crash loop.

## What a report holds

Version, OS, architecture, surface (`tui`, `cli`, `desktop`), the panic message, the panic location, up to 15 backtrace frames and the last 8 events. Nothing else.

Everything is scrubbed when the report is built, not when it is sent:

- file paths become crate-relative (`crates/pelickan-core/src/queue.rs:12:5`), `crate-1.2.3/src/...` for dependencies, or `<path>`;
- web addresses become `<url>` (so no query strings, keys or portal hosts);
- e-mail addresses become `<email>`; double-quoted text in a message becomes `<text>` (file and dataset names); the account name is masked;
- "events" are short fixed phrases such as `queue 12 files`. No names, no addresses.

## Flow

1. **Panic hook** (installed at start). Saves `crashes/crash-<time>-<pid>.json` in the data folder and adds one to that surface's crash streak. On the main thread it also restores the terminal and prints a short notice. A panic in a background task only saves the report, since the app may carry on. At most 10 files are kept.
2. **Next launch of the TUI** (before the screen opens, only when a person is at the terminal): prints "Pelickan closed unexpectedly. Send an anonymous report?", the exact report, and `[y] open the issue  [n] not now  [d] don't ask again`.
   - yes: opens `issues/new?template=crash_report.yml&labels=crash` prefilled in the browser. The person reads it and presses Submit. The link is trimmed (oldest events first) to stay under GitHub's URL limit.
   - not now: the report is kept but not offered again.
   - don't ask again: stored in `crashes/state.json`. Reports are still saved; `pelickan crash` still shows and sends them.
3. **Desktop app**: the same offer as a banner at the top of the window.
4. **Safe mode**: a clean exit clears the crash streak. If the last two starts on a surface both crashed, the next start is safe, and says so (a notice on the terminal, a "safe mode" tag in the header, a toast). `pelickan --safe` forces it. Safe mode opens the site picker instead of the default site, does not resume the stored queue (the queue file is left untouched) and starts nothing automatically (including watches, once those exist). Quitting normally leaves safe mode for the next start.

## Not done

- Aborts and kills (out of memory, `kill -9`) skip the panic hook, so they leave no report and do not count towards safe mode.
- The desktop app has no stored queue to skip yet, so safe mode there only records the streak.
- Crash capture is local only. There is no server, and none is planned: a report reaches us only when someone submits the issue.
