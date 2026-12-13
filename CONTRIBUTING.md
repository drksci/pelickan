# Contributing

Thanks for helping. Pelickan is a small project with a working terminal app, a desktop app in test and a Rust core under both. The most useful contributions are portals, templates and bug reports, in that order.

## Ways to help

| You want to | Do this |
|---|---|
| Report a bug or a crash | Open an [issue](https://github.com/drksci/pelickan/issues/new/choose). The app can prefill a crash report for you |
| Ask for a portal | Open a *portal request* issue with the address and what you want to get from it |
| Add a portal | Write a [site template](docs/templates.md), one JSON file and no code, and open a pull request (see below) |
| Report a portal that behaves differently | Open an issue with its address and the request that differs. See [CKAN compatibility](docs/ckan-compatibility.md) |
| Fix or improve the code | Read [Development](docs/development.md), then open a pull request |
| Fix a typo or unclear page | Every page on the website has an *Edit page* link that opens the source in this repository |

## Adding a portal template

1. Run `pelickan template init <portal-address>`. It probes the portal and writes a starting file.
2. Edit it against the [template schema](docs/template-schema.md) and the [authoring guide](docs/templates.md).
3. Check it with `pelickan template lint <file>` and try it with `pelickan --site <id> search "…"`.
4. Put it at `templates/<id>/<version>.pelickan.json`, add a line to `templates/index.json` and a note in `templates/<id>/README.md` about anything you observed (with dates).
5. Open a pull request. Templates are released under CC0.

## Code changes

- Build and test: `cargo test --workspace`. Formatting and lints are checked in CI (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`).
- Website: `cd site && npm install && npm run dev`. Pages come from `docs/` and `templates/`; see [site/README](site/README.md).
- Docs: check links with `node scripts/check-links.mjs`. Change the docs in the same pull request as the code they describe.
- Be gentle with portals: an honest user agent, few requests, no attempt to get around a browser check.
- Code contributions are released under the [MIT licence](LICENSE).

## Where things are

The [documentation index](docs/README.md) lists every page. The [Handover](docs/HANDOVER.md) says what exists, what is next and what is open.
