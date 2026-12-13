# Handover

For whoever picks up Pelickan next, human or agent. Read this first, then [docs/README](README.md). Written 13 December 2026.

## State in one paragraph

Pelickan is a design with no code. This repository (`drksci/pelickan`, public, MIT) holds the complete design: product, templates, architecture, CKAN behaviour, GSQ observations, CLI, security, development plan and roadmap. The stack is decided: a Rust core, a Tauri 2 app for Android, iOS, Windows, macOS and Linux, and one Ratatui terminal executable. The next job is Phase 0: the core and the terminal executable. One blocker has surfaced: GSQ's file downloads were refused to non-browser clients on 13 December 2026 ([GSQ portal reference](gsq.md#access)).

## Owner

Blake (GitHub org `drksci`) decides scope, naming and anything public. Ask before anything outward-facing: contacting GSQ, publishing to stores, registering domains, changing repository visibility.

## Settled, do not reopen without the owner

Full list with reasons in [Decisions](decisions.md). In short:

- Name **Pelickan**; CLI `pelickan`; template files `*.pelickan.json`; env var `PELICKAN_DOWNLOAD_DIR`.
- MIT for code, CC0 for registry templates. No Pelickan account or server between users and data.
- Rust core + Tauri 2 + Ratatui. No web version.
- API path `/api/3/action/`. User agent `Pelickan/<version> (+url)`. No browser impersonation, no WAF evasion.
- Templates are JSON data only, no code.
- Keys: `↵` opens, `g` gets, on every screen.
- AI is optional and user-connected (OpenRouter sign-in, API keys, local models). Claude is API-key only. The model proposes, the user confirms.
- `geobambi` and `gsq-sync` are deprecated and left untouched. Do not offer to fix them.

## Where things are

| Need | Document |
|---|---|
| What the app is and how it looks | [Product](product.md) |
| Template format, examples, registry, trust | [Site templates](templates.md), [Template schema reference](template-schema.md) |
| How it is built | [Architecture](architecture.md), [Development](development.md) |
| Portal differences | [CKAN compatibility](ckan-compatibility.md) |
| GSQ specifics, observed live | [GSQ portal reference](gsq.md) |
| Terminal commands | [Terminal: TUI and CLI](cli.md) |
| Privacy and threat model | [Security and privacy](security-and-privacy.md) |
| Every feature and its phase | [Features](features.md), [Roadmap](roadmap.md) |
| Where it came from | [History](history.md) |
| Terms | [Glossary](glossary.md) |

## Next steps, in order

1. **Re-test GSQ file access.** Ranged GETs on several resources across dataset types (report, borehole, map-collection), from more than one network, with the Pelickan user agent. Record results in [gsq.md](gsq.md#access). Do not try to get past the WAF.
2. **Scaffold the workspace** per [Development](development.md#repository-layout): `crates/pelickan-core`, `crates/pelickan-cli`, CI with fmt, clippy and test.
3. **Template engine** in the core: load, validate against `schema/template.v1.json` (write it from [template-schema.md](template-schema.md)), placeholder and filter engine with unit tests. Note: an earlier session said the engine was "done", but no code was ever committed anywhere found. Treat it as not started.
4. **Fixtures.** Record GSQ and demo.ckan.org responses into `fixtures/`.
5. **CKAN client** on `/api/3/action/`: `status_show`, `package_search` with facets and paging, `package_show`, `organization_list`, `group_list`, `scheming_dataset_schema_show`. Contract tests on the fixtures.
6. **SQLite cache** (`rusqlite`, bundled, FTS5) and the download worker with a stored queue, Range resume, size checks.
7. **CLI commands** `sites`, `list`, `search`, `packages`, `show`, `get`, `status`.
8. **Phase 0 acceptance** ([Roadmap](roadmap.md)): GSQ report types, reports and a download from the CLI with no GSQ-specific code; a bare URL for a second portal; a clean-machine run on each OS. If GSQ files stay blocked, take the download test from demo.ckan.org and say so.

## Waiting on the owner

- **Note to GSQ.** Offered, not yet answered. A short, polite email from the owner to GSQ (`GSQOpenData@resources.qld.gov.au`, the contact on its records) saying what Pelickan is, that it uses `/api/3/action/` and identifies itself, and asking whether GSQ will allow it through the WAF for file downloads, or prefers another route, and what request rate it is comfortable with. Draft it for the owner to send; never send it yourself.
- **Store and signing accounts**, minimum OS versions, default local model.
- **Trademark search and domains** for "Pelickan". Neither done.
- **Registry home**: which GitHub organisation hosts the template registry and who reviews.

## Unverified claims to settle by prototype

Marked **not verified** in the docs; listed here so none is forgotten:

- GSQ file access (above).
- MapLibre GL JS and PDF.js performance in iOS and Android webviews (Phase 1).
- Keychain access from Rust on Android and iOS; the `keyring` crate's behaviour there.
- iOS background URL sessions, background refresh, exposing Documents in the Files app.
- Saving into Android's shared Downloads.
- The mobile background-transfer plugin as a whole.
- App Store and Google Play review of an app that downloads arbitrary files and installs community templates.
- Rust crates for PDF text, DOCX, XLSX, shapefile, GeoTIFF and LAS parsing.
- Static musl build of the terminal executable with the final dependencies.
- OpenRouter PKCE callback forms (custom scheme, loopback).
- Small local models' multi-step tool use.
- CKAN spatial search and field layouts on portals other than GSQ.

## Things that will catch you out

- GSQ's unversioned `/api/action/` path returns 403 to non-browser clients. Always use `/api/3/action/`.
- GSQ has one organisation and one group, so collections must come from the `georesource_report_type` facet.
- GSQ resource `size` is null; the size is a string like `6.25 MB` in `resource:size`.
- GSQ resource ids are not UUIDs (`geo-doc1295812-cr121031`).
- GSQ geometry is GDA2020 (`EPSG:7844`).
- Custom fields on GSQ are top-level keys with names like `extra:identifier`; other portals use `extras`.
- `package_search` counts all dataset types (193,355 on GSQ); reports alone are 107,676. Use `fq=type:report` for the report collections.

## Working in a cloud session

A cloud session started on this repository gets a fresh clone. Commit and push to a branch before the session ends; the container is not kept. The GitHub GraphQL API is not available from those sessions, so use `git` and `gh api` (REST) rather than `gh repo clone` or `gh pr create`.
