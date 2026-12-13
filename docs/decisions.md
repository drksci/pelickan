# Decisions

Settled choices, with the reason for each. Open questions live in the [roadmap](roadmap.md#open-questions).

## Licensing and free data

*13 December 2026.* The app is open source under MIT. Templates published to the registry are CC0. Pelickan puts no account, payment or Pelickan-run server between a user and a portal's data: the app talks to each portal directly.

## Name

*13 December 2026.* Pelickan: a pelican, which scoops things up, with CKAN inside the spelling. On the day it was chosen no npm package, App Store app or matching `.com`, `.app` or `.dev` domain used it, and three GitHub repositories did. A trademark search is still to do.

## Honest user agent and the documented API path

*13 December 2026.* Pelickan identifies itself as `Pelickan/<version> (+url)` and calls `/api/3/action/`, the path in GSQ's own API guide and the standard CKAN one. geobambi and gsq-sync called the unversioned `/api/action/` path, which GSQ's load balancer refuses for non-browser clients, and worked around that by sending a Chrome user-agent string. On `/api/3/action/` GSQ answers any client, so no workaround is needed and templates have no option to impersonate a browser.

## Desktop stack: Electrobun

*13 December 2026.* A TypeScript core on Bun, an Electrobun desktop shell, and a CLI on the same core. Electrobun's main process is Bun, so geobambi's sync, cache, archive and preview code runs unchanged. Tauri 2 would mean porting that code to Rust or running Bun as a sidecar beside a Rust shell. Tauri stays the fallback if phones become a v1 requirement. Detail in [Architecture](architecture.md#stack).

## Templates contain no code

*13 December 2026.* Templates are JSON data with a closed set of placeholders and filters. The app can write to disk and reach the network, so a scripting hook would hand both to whoever wrote a template. Every portal difference found so far fits in declarative fields; anything that does not becomes a new field in the app, reviewed once. Detail in [Site templates](templates.md#trust-model).

## geobambi deprecated

*13 December 2026.* geobambi, the TypeScript terminal client for GSQ, gets no further work. Pelickan replaces it and reuses its code, and its features form the [feature baseline](feature-baseline.md).
