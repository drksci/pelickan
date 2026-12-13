# Fixtures

CKAN responses recorded with Pelickan's user agent, used by the contract tests in `crates/pelickan-core/tests/ckan.rs`. No live network in CI.

| File | Request | Recorded |
|---|---|---|
| `gsq/status_show.json` | `status_show` | 13 Dec 2026 |
| `gsq/package_search_facet.json` | `package_search?q=type:report&rows=0&facet.field=["georesource_report_type"]&facet.limit=100` | 13 Dec 2026 |
| `gsq/package_search_page.json` | `package_search?fq=type:report&rows=2&sort=metadata_modified desc` | 13 Dec 2026 |
| `data.gov.au/status_show.json` | `status_show` (API at `/data/api/3/action/`) | 13 Dec 2026 |
| `data.gov.au/package_search_organizations.json` | `package_search?rows=0&facet.field=["organization"]&facet.limit=1000` | 13 Dec 2026 |
| `data.gov.au/package_search_page.json` | `package_search?rows=2&facet.field=["organization","res_format"]&facet.limit=5` | 13 Dec 2026 |

Re-record when a portal changes; the diff shows what moved. Live checks against the real portals are in `crates/pelickan-core/tests/live.rs`, ignored by default:

```
cargo test -p pelickan-core --test live -- --ignored
```
