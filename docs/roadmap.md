# Roadmap

Each phase ends with something usable. Feature groups named below are the sections of [Features](features.md).

| Phase | Delivers | Proof it is done |
|---|---|---|
| **Phase 0: Core and terminal** | The Rust core: template loader, validator and placeholder engine; CKAN client; per-site SQLite cache; download worker with a stored queue. A built-in GSQ template in the schema of [Site templates](templates.md). The `pelickan` executable with `sites`, `list`, `search`, `packages`, `show`, `get`, `status`, built and packaged for Windows, macOS and Linux | GSQ report types, reports and a file download work from the CLI with no GSQ-specific code; a bare URL for a second portal lists its collections; the executable runs on a clean machine of each OS with nothing else installed |
| **Phase 1: App on five platforms** | Tauri app for Windows, macOS, Linux, Android and iOS with desktop and phone layouts: site picker (built-in GSQ, or bare URL with probing), site home, dataset list with server search and filters, dataset page, get file / ticked files / dataset, Downloads, key map and help. Prototypes that settle the unverified items: map and PDF rendering in mobile webviews, keychain access, file locations on iOS and Android. Installers for each platform | A non-technical tester gets from install to a chosen PDF on a laptop and on a phone without help; [Sites and start-up](features.md#sites-and-start-up), [Collections](features.md#collections), [Datasets and search](features.md#datasets-and-search) and the single-file parts of [Getting files](features.md#getting-files) |
| **Phase 2: Preview and map** | Structured previewers for every listed format, PDF pages, grid, images, archive browsing with range requests, DataStore table preview, map footprint, results map, draw-to-filter, text renderers for the terminal; the TUI on the same screens | [Preview](features.md#preview); preview of a 500 MiB ZIP lists contents without downloading it (where the host allows ranges); the TUI browses, previews and gets over SSH |
| **Phase 3: Templates in public** | Schema v1 frozen. Template editor with live preview and linter (desktop), export/import, registry repository with CI, in-app directory, tiers, consent screen, update rules, signed index, local overlays | A second real portal is supported by a template written in the editor with no code change, and installs on a phone from the directory |
| **Phase 4: Watch and mirror** | Watch with notifications, get-collection with preflight, keep-in-sync with delta scans, ETag and hash checks, sidecars, BibTeX, index export, offline index and local search, tray mode, the mobile background-transfer plugin and background checks, updater, store listings, complete CLI | [Watch and mirror](features.md#watch-and-mirror) and the rest of [Getting files](features.md#getting-files); a mirrored collection re-syncs with no re-downloads when nothing changed; a 2 GiB get on each phone OS completes after the app is sent to the background |
| **Phase 5: Ask** | Provider interface and adapters, connect screen (OpenRouter sign-in, API keys, local model), read-only tools over the core, Ask panel in the app and TUI, `pelickan ask`, citations, "what gets sent", per-site policy, token and cost display | [Ask](features.md#ask-optional); a plain-language question returns a cited shortlist on GSQ with a hosted model and with a local one; with no provider connected, a network capture shows no request to any AI host |
| **Phase 6: Later** | API tokens for private datasets; KML/WKT; saved searches; Sign in with ChatGPT if OpenAI admits the app | — |

Phases 2 and 3 can swap if getting a second portal working matters more than rich preview. Phase 5 depends only on Phases 1 and 2 and can move ahead of Phase 4.

## Open questions

- **Registry.** Which GitHub organisation hosts the template registry, who reviews submissions, and whether anyone may submit or it is curated.
- **Voice.** The proposal is a plain app, with taglines and messages of the day living in each template's `branding`. GSQ's are Australian in tone, and other portals should not be greeted with "mate".
- **Basemap.** A bundled offline basemap only, or online tiles as well (which provider, who pays, and whether templates may add their own tile host).
- **Signing and store accounts.** Shipping on iOS and Google Play needs developer accounts with each store, and macOS distribution outside the App Store needs signing and notarisation. Whether to also pay for Windows code signing so installs raise no warning is open. Costs: **not verified**.
- **Store review.** Whether the App Store and Google Play accept an app that downloads arbitrary files from third-party portals and installs community templates, and under what conditions: **not verified**.
- **Minimum OS versions.** Not set for any platform. Android 14 is needed for user-initiated data transfer jobs; older versions use the fallback in [Architecture](architecture.md#large-downloads).
- **Default local model.** Which local model is the stated minimum for Ask, once multi-step tool use has been tested.
- **Trademark.** A search on "Pelickan" before any public launch.
