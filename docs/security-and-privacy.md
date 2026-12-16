# Security and privacy

What Pelickan collects, what it sends where, and how it limits the damage a hostile portal, file or template could do. Gathered here from [Architecture](architecture.md), [Site templates](templates.md#trust-model) and [Product](product.md#what-is-sent) so it can be reviewed in one place.

## Data Pelickan collects

None. There is no Pelickan account, server, analytics or crash reporting. The app talks to:

| Destination | When | What is sent |
|---|---|---|
| A portal's `hosts.api` | Browsing, search, refresh | CKAN API requests with the Pelickan user agent; the site's API token if the user added one |
| A portal's `hosts.files` and approved file hosts | Previews and gets | File requests, ranged where possible. Never a token |
| The template registry | Directory refresh | A GET for `index.json` and template files |
| GitHub releases (desktop) | Update checks at start and every six hours; **Stop checking for updates** on the notice turns them off (a `no-update-check` file in the data folder) | A GET to `api.github.com` for the latest release, with the Pelickan user agent |
| An AI provider the user connected | Only while using Ask | See [AI](#ai) |

Settings show a log of the hosts contacted in the last 30 days.

## Secrets

- Portal API tokens and AI provider keys are kept in the OS keychain (Keychain on macOS and iOS, Credential Manager on Windows, Secret Service on Linux, Android Keystore). How this is reached from Rust on mobile is **not verified** ([Architecture](architecture.md#verified-and-not-verified)).
- In the terminal, where no keychain is available (a headless server), secrets fall back to a file readable only by the user, and the CLI says so when it writes one.
- Secrets never go into templates, logs, the cache database, `--json` output or crash text. Keys are read from stdin in the CLI, never from arguments.
- A token is sent only to its site's `hosts.api` over HTTPS.
- **Portal sessions.** When a portal asks a person to clear a check, the cookies that window ends up with are kept per portal host, in memory and in the site's data folder (not the keychain: they are short-lived and portal-issued), until the portal stops accepting them. They are sent only on resolve hops to that host, never to file hosts, redirect targets, AI providers or logs, and `pelickan session clear` or the site's settings forget them. A template cannot read or redirect them ([File fetch](architecture.md#file-fetch)).

## Network rules

- HTTPS only. No option to turn off certificate checks.
- Each site's requests are limited to its `hosts`. A file on another host needs a one-time approval per host.
- Redirects are followed only to an allowed host, and a token is dropped on any redirect.
- Crash reports are saved locally with paths, web addresses, names and the account name removed, and are sent only if you choose to open the prefilled GitHub issue and submit it. See [crash reports](specs/crash-reports.md).
- The app's own webview makes no network requests of its own; a content security policy blocks them. The one exception is the separate, visible portal window a person uses to clear a portal's check, which loads only that portal and closes when done.
- Every redirect hop of a file link is checked against the site's `hosts` before it is followed. A link that leads elsewhere stops and asks.
- Pelickan does not solve, automate or hide bot challenges, and does not send a browser user agent ([Decisions](decisions.md#portal-checks-are-cleared-by-a-person)).

## Untrusted input

Portal metadata, files and templates are all treated as untrusted.

| Input | Handling |
|---|---|
| Descriptions and notes | Sanitised Markdown. No raw HTML, no script, links open in the system browser |
| HTML resources | Shown as text or handed to the browser, never rendered in the app |
| Files being previewed | Parsed off the UI thread with size and time caps and no network access. Formats with known parser risk run in a separate process where the platform allows (**not verified** on mobile) |
| Downloaded files | Saved, never executed. "Open" hands them to the OS |
| File names and `files.layout` | Sanitised per path segment (reserved names, separators, length, case collisions); `..` and absolute paths rejected; result must stay under the download root |
| Archives | Listed and previewed without extraction; extraction (later) applies the same path rules |
| Templates | JSON data only, schema-validated, closed placeholder list, no code ([Trust model](templates.md#trust-model)) |

## AI

Ask is off until the user connects a provider. When it is used:

- Requests go directly from the device to the provider the user chose. No Pelickan server is involved.
- What is sent: the question, the tool definitions, and the results of the tool calls the model makes (metadata, extracted text, table rows). Not sent: tokens, other providers' keys, local paths, unopened files.
- The model can only call read-only tools and two "propose" tools. It cannot download, write, change settings or reach hosts outside the site's `hosts`.
- Per-site policy (Off, Local only, Any) with a template ceiling; data fetched with a portal token defaults to Local only.
- Text in portal data or files may try to instruct the model ("ignore your instructions and…"). Because the model has no tools that act, the worst outcome is a misleading answer or proposal, which the user sees before anything happens. Citations are only rendered when they match a location a tool returned.

## Reporting a vulnerability

Until a security policy is published, open a GitHub security advisory on `drksci/pelickan` (Security → Report a vulnerability) rather than a public issue.
