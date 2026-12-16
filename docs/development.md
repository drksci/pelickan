# Development

How the code is laid out, built, tested and released. The workspace and `crates/pelickan-core` exist (13 December 2026); the rest is the plan. Change it in the same pull request as any code that departs from it.

## Repository layout

```
pelickan/
├── Cargo.toml                 workspace
├── crates/
│   ├── pelickan-core/         library: templates, CKAN client, fetch, queue, watch; no UI, no Tauri
│   └── pelickan-cli/          the `pelickan` executable: clap CLI + Ratatui TUI
├── apps/desktop/              Tauri 2 shell (src-tauri/) and its web UI (ui/); builds Mac, Windows and Android
├── schema/template.v1.json    JSON Schema for site templates
├── templates/                 the registry: <id>/<version>.pelickan.json, <id>/README.md, index.json
├── prototypes/fetch/          throwaway prototype of the generic file fetch (see its README)
├── fixtures/                  recorded CKAN responses per portal, for contract tests
├── docs/                      the documentation; also the source of the website
├── site/                      the website (Astro Starlight), built from docs/ and templates/
├── scripts/                   screenshot capture, link check, repository metadata
└── .github/workflows/         CI, releases, Android test builds, Pages
```

`pelickan-core` must build without Tauri, a webview or any UI crate. Platform services (keychain, notifications, background transfer, file locations, updater) are traits in the core, implemented in `apps/desktop/src-tauri` and `pelickan-cli`.

## Toolchain

| Tool | Use |
|---|---|
| Rust stable, edition 2021 or later | Core and CLI |
| Node LTS and a package manager (pnpm proposed) | UI |
| Tauri 2 CLI | App builds for desktop and mobile |
| Xcode (on macOS) | iOS builds |
| Android SDK and NDK | Android builds |
| cargo-dist | Terminal executable releases and installers |

In use in the core: `reqwest` 0.12 with `rustls` (no OpenSSL; gzip for API calls, never for file downloads, so Range and length checks see the real bytes), `tokio`, `serde`/`serde_json`, `jsonschema` 0.66 without default features (no network or file `$ref` resolution), `url`, `percent-encoding`, `thiserror`, `directories`; `wiremock` and `tempfile` for tests. Originally proposed: `reqwest` with `rustls` (HTTP, no OpenSSL), `rusqlite` with `bundled` (SQLite with FTS5), `serde`/`serde_json`, `jsonschema` (template validation), `tokio`, `clap`, `ratatui` with `crossterm`, `keyring`. Preview parsers are open ([Architecture](architecture.md#previews)).

## Building

```
cargo test --workspace               # unit and contract tests (no network)
cargo test -p pelickan-core --test live -- --ignored   # gentle live checks: data.gov.au, GSQ
cargo build -p pelickan          # terminal executable
cargo tauri dev                      # desktop app, from apps/desktop/
cargo tauri android dev              # Android emulator or device
cargo tauri ios dev                  # iOS simulator (macOS only)
```

## Testing

| Layer | How |
|---|---|
| Template engine | Unit tests for every placeholder and filter; schema accept and reject cases; the worked examples in [Site templates](templates.md) as fixtures |
| CKAN client | Contract tests against recorded responses in `fixtures/` from GSQ, demo.ckan.org and at least one portal using organisations. No live network in CI by default |
| Live smoke | A scheduled CI job runs `pelickan list`, `search` and a small `get` against GSQ and demo.ckan.org, gently, and opens an issue on failure. Respects the portals: a handful of requests a day |
| Download worker | Local HTTP server that serves ranges, drops connections, lies about sizes and changes ETags |
| Previewers | Corpus of small sample files per format, plus malformed files; time and memory caps asserted |
| Path safety | Property tests for `files.layout` sanitising on Windows, macOS and Linux rules |
| AI | Provider adapters against recorded streams; a test that no AI host is contacted when no provider is connected |
| UI | Playwright against the desktop webview build for the main path; manual passes on real phones each release |

Recording fixtures: a script fetches a fixed list of requests with the Pelickan user agent and stores responses with the date. Re-record when a portal changes; the diff shows what moved.

## Continuous integration

On each pull request: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, UI lint and type check, template lint of `templates/`, and a desktop build on Linux. Release builds for all targets run on tags, which are made automatically when a merge to `main` bumps the version ([Releases](#releases)).

## Releases

- Versioning: semver for the app and the terminal executable together.
- Releasing is a version bump. Set the same version in `Cargo.toml` (`[workspace.package]`), `apps/desktop/src-tauri/Cargo.toml`, `apps/desktop/src-tauri/tauri.conf.json` and `apps/desktop/package.json`, and merge to `main`. When CI passes on that commit, `.github/workflows/auto-release.yml` sees that `v<version>` has no tag yet, tags the commit, and starts the release, desktop installer and Android workflows on the tag. No one pushes a tag. If the four versions disagree it stops with an error and releases nothing. A tag pushed by hand still works as before. The workflow starts the other three itself because a tag pushed with `GITHUB_TOKEN` starts no workflow; that is why `release.yml` has a hand-added `workflow_dispatch` trigger and `dist-workspace.toml` sets `allow-dirty = ["ci"]` (keep both if you run `dist generate`).
- Terminal executable: [cargo-dist](https://opensource.axo.dev/cargo-dist/) (`dist-workspace.toml`, `.github/workflows/release.yml`). Pushing a tag such as `v0.1.0` builds Linux (x64, arm64), macOS (x64, arm64) and Windows (x64) archives, a shell and a PowerShell installer, and checksums, and attaches them to a GitHub release. Check the plan with `dist plan`; after changing `dist-workspace.toml` run `dist generate` and commit the workflow. Not done yet: Windows arm64, static musl, Homebrew (needs a `drksci/homebrew-tap` repository and a `HOMEBREW_TAP_TOKEN` secret; then add `installers = [..., "homebrew"]` and `tap = "drksci/homebrew-tap"`), and npm.
- Desktop: Tauri bundles (MSI or NSIS, DMG, AppImage, `.deb`, `.rpm`), signed where accounts exist, with updater manifests on GitHub releases.
- Mobile: store builds; APK on GitHub releases.
- Signing and store accounts are an open question ([Roadmap](roadmap.md#open-questions)).

## Conventions

- **Docs.** Plain English for a reader who has never heard of CKAN. Anything not checked against a source is marked **not verified**, and checked claims say what was checked and when. A design change updates the docs in the same pull request; settled choices go in [Decisions](decisions.md) with a date.
- **Commits.** Imperative subject under 72 characters; body says why.
- **Branches.** Work on a branch, open a pull request to `main`. `main` stays buildable.
- **Portals.** Every request sends the Pelickan user agent. No browser impersonation, no WAF evasion, no scraping of HTML pages when an API call exists.
- **Licence.** Code is MIT. Templates in `templates/` and the registry are CC0.
