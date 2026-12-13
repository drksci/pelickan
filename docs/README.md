# Pelickan documentation

Design documents for Pelickan, a CKAN explorer for Android, iOS, Windows, macOS, Linux and the terminal, with publishable site templates. They describe the planned app. The Rust core (`crates/pelickan-core`) is the first code; the [Handover](HANDOVER.md) says what exists. New to the project? Start with the [Handover](HANDOVER.md).

**Product and design**

- [Product](product.md): audience, platforms, user path, desktop and phone wireframes, optional AI assistance, keys.
- [Getting started](getting-started.md) and [User guide](user-guide.md): install, first run, everyday use.
- [Use cases](use-cases.md): the stories that shaped it, starting with a report series made searchable.
- [Features](features.md): every specified feature and where it lives.
- [Terminal: TUI and CLI](cli.md): commands, options, exit codes, TUI.
- [User journeys](design/journeys.md): screen designs for desktop, phone and terminal, made with Google Stitch.
- [Personas and pleasure paths](design/personas.md): who uses the data, their shortest journeys, and what the app and templates anticipate.
- [Design system](design/DESIGN.md): colours, type, components and the terminal theme.

**Templates**

- [Site templates](templates.md): format, examples, authoring, registry, trust model.
- [Template schema reference](template-schema.md): every key, type, default and limit.

**Engineering**

- [Architecture](architecture.md): stack, install and distribution, cache and index, downloads, previews, map, AI, what has been verified.
- [Development](development.md): repository layout, toolchain, testing, CI, releases, conventions.
- [Security and privacy](security-and-privacy.md): what is sent where, secrets, untrusted input, AI.
- [CKAN compatibility](ckan-compatibility.md): differences between portals and how they are handled.
- [GSQ portal reference](gsq.md): the first portal, as observed live.

**Planning and record**

- [Roadmap](roadmap.md): phases and open questions.
- [Decisions](decisions.md): settled choices.
- [History](history.md): earlier projects and the design timeline.
- [Glossary](glossary.md): terms.
- [Handover](HANDOVER.md): current state, next steps, open items.
