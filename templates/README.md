# Sources directory

The registry of site templates: one folder per CKAN source, `templates/<id>/<version>.pelickan.json`, listed in `index.json`. Templates are CC0 ([Site templates](../docs/templates.md#publishing-discovery-versioning-updates)). Every file must pass `pelickan template lint`; the core's tests check each one against `schema/template.v1.json` and against `index.json`.

| Id | Portal | Notes |
|---|---|---|
| `au.qld.gsq-reports` | Geological Survey of Queensland | Built in. Observations in [docs/gsq.md](../docs/gsq.md) |
| `au.gov.data` | data.gov.au | Built in. CKAN is mounted at `/data/api/3/action/`; collections are organisations; files come straight from the portal (Range supported, checked 13 Dec 2026) |

Templates flagged `builtIn` in `index.json` are compiled into the app and installed on first run.
