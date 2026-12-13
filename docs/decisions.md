# Decisions

Settled choices, with the reason for each. Open questions live in the [roadmap](roadmap.md#open-questions).

## Licensing and free data

*13 December 2026.* The app is open source under MIT. Templates published to the registry are CC0. Pelickan puts no account, payment or Pelickan-run server between a user and a portal's data: the app talks to each portal directly.

## Name

*13 December 2026.* Pelickan: a pelican, which scoops things up, with CKAN inside the spelling. On the day it was chosen no npm package, App Store app or matching `.com`, `.app` or `.dev` domain used it, and three GitHub repositories did. A trademark search is still to do.

## Honest user agent and the documented API path

*13 December 2026.* Pelickan identifies itself as `Pelickan/<version> (+url)` and calls `/api/3/action/`, the path in GSQ's own API guide and the standard CKAN one. GSQ's load balancer refuses non-browser clients on the unversioned `/api/action/` path and answers any client on `/api/3/action/`, so no workaround is needed and templates have no option to impersonate a browser. The same rule covers bot challenges: Pelickan does not try to pass one itself ([next decision](#portal-checks-are-cleared-by-a-person)).

## Platforms

*13 December 2026.* Pelickan ships on Android, iOS, Windows, macOS and Linux, and as a terminal executable (TUI and CLI) for Windows, macOS and Linux. Each is one self-contained download with nothing for the user to install first. The phone and tablet experience has its own layouts and its own rules for files, background work and notifications ([Product](product.md#phone-and-tablet)). There is no web version: most portals send no CORS headers, so one would need a hosted proxy, which the licensing decision rules out.

## Stack: Rust core, Tauri 2, Ratatui

*13 December 2026.* One Rust library holds templates, the CKAN client, sync, cache, previews and AI tools. A Tauri 2 app uses it on all five GUI platforms, and a single terminal executable uses it for the TUI (Ratatui) and CLI. Tauri was chosen over Flutter because its application code is Rust, so the GUI and the terminal share the core as a library with no language bridge. The price is a system webview per platform and native plugin code for mobile background transfers. Detail and what has been verified in [Architecture](architecture.md#stack).

## Templates contain no code

*13 December 2026.* Templates are JSON data with a closed set of placeholders and filters. The app can write to disk and reach the network, so a scripting hook would hand both to whoever wrote a template. Every portal difference found so far fits in declarative fields; anything that does not becomes a new field in the app, reviewed once. Detail in [Site templates](templates.md#trust-model).

## Optional AI, connected by the user

*13 December 2026.* AI assistance is optional. Every feature works without it, nothing is sent to an AI provider until the user connects one, and requests go from the device to that provider with no Pelickan account or server between. The user connects by OpenRouter sign-in, an API key, or a local model; the model can search, read and propose, and cannot download or change anything without the user's confirmation. Templates cannot configure AI beyond restricting it. Detail in [Product](product.md#ask-optional-ai-assistance) and [Architecture](architecture.md#ai-assistance).

## Portal checks are cleared by a person

*13 December 2026.* Some portals put file links behind a firewall check for people (GSQ's AWS WAF challenge). Pelickan's gets are started by a person, including AI-proposed sets the person confirms, so the person clears the check: once, in a small visible window, and the app reuses that session for the portal's link hops until the portal asks again. Downloads then continue in the background. Pelickan does not use hidden or headless browsers, fingerprint spoofing, challenge solvers or a browser user agent to get past such checks; those are built to fool the check rather than satisfy it. Which portals need this is declared per site in the template (`files.session`), never coded per portal. Detail in [Architecture](architecture.md#file-fetch).

## Sources directory lives in this repository

*13 December 2026.* The registry of site templates is the `templates/` folder of this repository: one folder per CKAN source, of any organisation, government or open-data portal, holding its template and notes on what was observed there. Publishing a template is a pull request to this repository. This settles where the registry lives; who reviews is still open ([Roadmap](roadmap.md#open-questions)).
