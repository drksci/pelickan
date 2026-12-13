# Sources directory

The registry of site templates: one folder per CKAN source, `templates/<id>/<version>.pelickan.json`, listed in `index.json`. Templates are CC0 ([Site templates](../docs/templates.md#publishing-discovery-versioning-updates)). Every file must pass `pelickan template lint`; the core's tests check each one against `schema/template.v1.json` and against `index.json`.

| Id | Portal | Notes |
|---|---|---|
| `au.qld.gsq-reports` | Geological Survey of Queensland | Built in. Observations in [docs/gsq.md](../docs/gsq.md) |
| `au.gov.data` | data.gov.au | Built in. CKAN is mounted at `/data/api/3/action/`; collections are organisations; files come straight from the portal (Range supported, checked 13 Dec 2026) |

| `org.humdata.hdx` | Humanitarian Data Exchange | Built in. Files redirect to HDX's S3 bucket (listed); some datasets link elsewhere and ask once per host |
| `africa.open` | openAFRICA | Built in. Downloads sit behind a Cloudflare person check (`files.session: browser`) |
| `dk.opendata` | Open Data DK | Built in. The API is on `admin.opendata.dk`; Copenhagen files come from `wfs-kbhkort.kk.dk` |
| `ca.gc.open` | Open Government Canada | Built in. CKAN is under `/data/`; files come from an Azure storage account |

Templates flagged `builtIn` in `index.json` are compiled into the app and installed on first run.
