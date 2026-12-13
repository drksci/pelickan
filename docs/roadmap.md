# Roadmap

Each phase ends with something usable.

| Phase | Delivers | Proof it is done |
|---|---|---|
| **Phase 0: Core split** | geobambi's code brought in and reorganised into `core`, `cli`, `tui`. All GSQ constants replaced by a built-in template in the schema of section 2. Template loader, validator and placeholder engine | geobambi's test suite passes; a request log shows identical URLs before and after |
| **Phase 1: Desktop browse and get** | Electrobun app: site picker (built-in GSQ, or bare URL with probing), site home, dataset list with server search and filters, dataset page, get file / ticked files / dataset, Downloads panel with pause, cancel, retry, persistent queue, folder choice, key map and help | A non-technical tester gets from install to a chosen PDF on disk without help; rows 3–22 and 46–55 of the [feature baseline](feature-baseline.md) |
| **Phase 2: Preview and map** | Structured previewers for every geobambi format, PDF pages, grid, images, archive browsing with range requests, DataStore table preview, map footprint, results map, draw-to-filter | Rows 23–45; preview of a 500 MiB ZIP lists contents without downloading it (where the host allows ranges) |
| **Phase 3: Templates in public** | Schema v1 frozen. Template editor with live preview and linter, export/import, registry repository with CI, in-app directory, tiers, consent screen, update rules, signed index, local overlays | A second real portal is supported by a template written in the editor with no code change |
| **Phase 4: Watch and mirror** | Watch with notifications, get-collection with preflight, keep-in-sync with delta scans, ETag and hash checks, sidecars, BibTeX, index export, offline index and local search, tray mode, auto-update, complete CLI | Rows 9–12 and 60–82; a mirrored collection re-syncs with no re-downloads when nothing changed |
| **Phase 5: Later** | TUI on the shared core; API tokens for private datasets; KML/WKT; saved searches; whatever the platforms question adds | — |

Phases 2 and 3 can swap if getting a second portal working matters more than rich preview.

## Open questions

- **Registry.** Which GitHub organisation hosts the template registry, who reviews submissions, and whether anyone may submit or it is curated.
- **Platforms for v1.** Desktop only (macOS, Windows, Linux) fits Electrobun and this plan. Phones or a pure web version would move the shell to Tauri with the core as a sidecar, and a web version needs a hosted proxy because most portals send no CORS headers.
- **TUI.** Whether Pelickan ships a terminal shell on its own core, for use over SSH. geobambi is deprecated either way.
- **Voice.** geobambi's personality is specific to GSQ and to Australia. The proposal is a plain app, with taglines and messages of the day living in the GSQ template's `branding`, so other portals are not greeted with "mate".
- **Basemap.** A bundled offline basemap only, or online tiles as well (which provider, who pays, and whether templates may add their own tile host).
- **Signing.** Whether to pay for Apple and Windows code signing so installs raise no warnings.
- **Trademark.** A search on "Pelickan" before any public launch.
