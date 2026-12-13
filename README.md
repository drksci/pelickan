# Pelickan

Pelickan is a desktop app for finding, previewing and downloading open data from CKAN portals, made for people who have never heard the word "CKAN". Each portal can have a site template, a small JSON file that gives its collections, filters and fields friendly names, so supporting another portal takes a config file and no new code.

Pelickan is at the design stage. Nothing is built yet; the documents below describe what is planned.

## What it will do

- Browse a portal's collections, search across all of it, narrow results with filters, and drill down from collection to dataset to file.
- Preview PDFs, tables, images, well logs, shapefiles and GeoTIFFs (on a map where they have a location) before downloading anything.
- Get a single file, a dataset or a whole collection, with resumable downloads and a free-space check before large ones.
- Watch a collection for new data, or keep it mirrored to a local folder.
- Do all of it from the keyboard or a command line as well as the mouse.
- Work with any CKAN portal from its bare URL. Templates add polish, not access.

## Documentation

| Document | Covers |
|---|---|
| [Product](docs/product.md) | Who it is for, the path from first launch to downloaded files, screen wireframes, keys and CLI |
| [Site templates](docs/templates.md) | Template format, worked examples, authoring, the public registry and its trust model |
| [Architecture](docs/architecture.md) | Stack, offline cache and index, large downloads, map preview |
| [CKAN compatibility](docs/ckan-compatibility.md) | How CKAN portals differ and how Pelickan copes |
| [Feature baseline](docs/feature-baseline.md) | Every feature carried over from the earlier GSQ clients |
| [Roadmap](docs/roadmap.md) | Build phases and open questions |
| [Decisions](docs/decisions.md) | Settled choices and the reasons for them |

## Licence

Pelickan's code is released under the [MIT licence](LICENSE). Site templates published to the registry are dedicated to the public domain under CC0. Data reached through Pelickan stays under each portal's own terms. Pelickan is not affiliated with any portal operator, including the Geological Survey of Queensland.
