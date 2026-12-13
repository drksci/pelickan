# Geological Survey of Queensland

The Geological Survey of Queensland (GSQ) open data portal is Pelickan's first target and built-in template. This page records what has been observed on the live portal, with dates, so the template and the client can be checked against it. Pelickan is not affiliated with GSQ.

- Portal: `https://geoscience.data.qld.gov.au`
- API base: `https://geoscience.data.qld.gov.au/api/3/action/` (the path in GSQ's own API guide)
- CKAN version: 2.11.6 (from `status_show`, 13 December 2026)

All observations below were made on 13 December 2026 with the user agent `Pelickan/0.0 (+https://github.com/drksci/pelickan)` unless stated.

## Access

| Request | Result |
|---|---|
| `GET /api/3/action/status_show` | 200, with any user agent tried (Pelickan, `ckanapi`, `python-requests`, none) |
| `GET /api/action/status_show` (no `3`) | 403 from the load balancer (`awselb/2.0`) to non-browser user agents. This is the path `gsq-sync` and `geobambi` used, and it is why they sent a browser user agent |
| CORS headers on the API | None sent for an `Origin: https://example.org` request. Irrelevant to Pelickan because the Rust core makes every request ([Architecture](architecture.md#network)) |
| Resource `url` (S3) | **403 `AccessDenied` to every client, browsers included.** Tested on both buckets (`gsq-prod-ckan-horizon-public`, `gsq-private`), with the key as given and re-encoded. The objects are not public; this field is not a usable link for anyone |
| Resource `download_url` (portal `/download/`) | From a browser: **302 to a signed S3 link** (`s3.ap-southeast-2.amazonaws.com/gsq-prod-ckan-horizon-public/<key>?X-Amz-…`, `X-Amz-Expires=3600`, `X-Amz-SignedHeaders=host`). From a non-browser client with Pelickan's user agent: **302 to the same signed S3 link from a home connection**, but 202 with an empty body and `x-amzn-waf-action: challenge` from a datacentre address |
| The signed S3 link | 206 for a ranged GET, `Accept-Ranges: bytes`, an ETag (MD5 form), correct `Content-Range` total. Signed for `host` only, so any client can use it until it expires |
| Portal-hosted uploads (`url_type: upload`, e.g. map collections) | `url` is already a portal `/download/` link and also redirects off the portal host |
| Borehole files (`gsq-private` bucket) | **No `download_url` at all.** The portal offers them only through its own download cart (`/data/download-cart/check-out`). Not reachable through the API |
| DataStore | `datastore_active` false on every resource sampled |

Sampled on 13 December 2026: two recent datasets of each of report, borehole, map-collection, geochemistry, seismic, magnetic, radiometric, gravity and dataset, up to three files each. The browser tests ran in a desktop browser with cookies left off the requests. The non-browser rows were first seen in the morning round and repeated later that day from a new cloud environment (a datacentre address) with the fetch prototype's own user agent: the API answered 200, the raw S3 `url` gave 403, and two report `download_url` links gave 202 with `x-amzn-waf-action: challenge`, which the prototype reported as a challenge and stopped. The same evening the prototype was run again from a home connection (a residential Vodafone Australia address), unchanged and with the same user agent and no cookies. There it was not challenged: two report `download_url` links redirected straight to signed S3 links and both files downloaded in full (3,667,519 and 4,635,428 bytes, valid PDFs, ETags recorded), and one `download_url` each from map-collection, magnetic and dataset also gave 302 to the public bucket. So GSQ's firewall challenges by address reputation, not by client type: an honest non-browser client from a home connection gets the redirect, and the same client from a datacentre gets the challenge. Nothing was tried to get past the check in either place.

**What this means.** GSQ's files come from one route: the portal's `/download/` link, which hands out a signed S3 link valid for an hour. Only that first hop is behind the firewall; the bytes themselves come from S3 and support resume. From a home connection, which is where Pelickan normally runs, the core resolves and downloads with no session at all. From an address the firewall distrusts (a datacentre, a VPN, perhaps some mobile carriers) the first hop is challenged, and then Pelickan needs a person to clear GSQ's check once in a visible window and reuses that session only to get signed links ([Architecture](architecture.md#file-fetch)). The template says so in `files.link` and `files.session` ([Site templates](templates.md#worked-example-for-gsq)). Nothing in the core is specific to GSQ.

**Still open.** Which other addresses get challenged (VPNs, mobile carriers, a home address after many requests); about seven `/download/` requests were made from home, too few to see a rate limit. Whether a session cleared in a webview, sent from the core's own HTTP client with Pelickan's user agent, satisfies the firewall. A browser request with no cookies was redirected rather than challenged, which suggests the firewall also looks at browser signals and not only at its token. This was not tested from home, because no challenge came up there to clear; it needs a challenged address and a person. If cookie reuse fails, the visible window resolves each link itself and hands the signed link to the core ([Architecture](architecture.md#file-fetch)). Pelickan does not try to solve challenges or impersonate a browser ([Decisions](decisions.md#portal-checks-are-cleared-by-a-person)).

## Size and shape

| Measure | Value |
|---|---|
| All datasets (`package_search?rows=0`) | 193,355 |
| `type:report` | 107,676 |
| Organisations | 1 (`geological-survey-of-queensland`) |
| Groups | 1 (`geoscience`) |
| `ext_bbox=146,-21,147,-20` | 4,100 matches, so spatial search works |

Dataset types from the `type` facet: report 107,676 · borehole 63,644 · map-collection 10,958 · geochemistry 7,275 · seismic 1,404 · magnetic 1,058 · radiometric 792 · electromagnetic 182 · gravity 139 · dataset 127 · gravity-gradiometry 35 · spectral 28 · magnetotelluric 28 · electrical 9.

Because there is one organisation and one group, the bare-URL fallback ("organisations, else groups") would give GSQ a single collection. The template's facet-based collections are what make it browsable.

## Extensions

From `status_show`: `stats`, `text_view`, `image_view`, `spatial_metadata`, `spatial_query`, `security`, `gsq_theme`, `gsq_shared`, `scheming_datasets`, `scheming_organizations`, `resource_proxy`, `zip_view`, `pdf_view`, `or_facet`, `create_typed_package`, `resource_indexer`, `cloudstorage`, `fpx`, `googleanalytics`, `datastore`, `syndicate`, `tables`, `activity`, `drupal_idp`, `drupal_api`, `resource_type_validation`.

So GSQ exposes the `extensions` list, uses ckanext-scheming (field labels are available from the API), has DataStore enabled, and has spatial search.

## Report type collections

`georesource_report_type` holds a URI from `http://linked.data.gov.au/def/georesource-report/`. The facet result already carries a human `display_name`, so the template's `collections.label` of `["display_name", "{value|uriTail}"]` is correct. The five largest on 13 December 2026:

| URI tail | Display name | Reports |
|---|---|---|
| `permit-report-annual` | Coal or Mineral Permit Report - Activity Report (EPC, EPM, MDL) | 37,165 |
| `well-completion-report` | Well or Bore Completion Report | 16,770 |
| `permit-report-final` | Coal or Mineral Permit Report - Final (End of Tenure) | 11,031 |
| `permit-report-partial-relinquishment` | Coal or Mineral Permit Report - Partial Relinquishment (End of Tenure) (EPC, EPM) | 9,875 |
| `permit-report-six-month` | Permit Report - Six Month | 7,092 |

## Report fields

From `scheming_dataset_schema_show?type=report`. Custom fields sit at the **top level** of the dataset JSON, not under `extras`; some keys carry an `extra:` prefix in their name. This settles the open point in [CKAN compatibility](ckan-compatibility.md).

| Field | Schema label | Example value (CR121031) |
|---|---|---|
| `title` | Report title | EPM 25853, Southern Hub Extended, annual report for the period ending 17/9/2020 |
| `name` | Report PID URL | `cr121031` |
| `extra:identifier` | Report persistent identifier | `CR121031` |
| `notes` | Description | This report details the work conducted over EPM 25853… |
| `georesource_report_type` | Report type | URI, see above |
| `resource_authority_permit` | Permit number | `EPM 25853` |
| `owner` | Report owner | CARNABY RESOURCES LIMITED |
| `was_generated_by` | Report was generated by | — |
| `earth_science_data_category` | Dataset contains these earth science data categories | list of URIs |
| `commodity` | Targeted or actual commodity | list of URIs, e.g. `…/geo-commodities/copper` |
| `geologic_feature` | Report is of geological features | — |
| `dataset_start_date` | Report period start date | `2019-09-18` |
| `dataset_completion_date` | Report end date | `2020-09-17` |
| `GeoJSONextent` | Report extents in GeoJSON | MultiPolygon, CRS `EPSG:7844` |
| `spatial` | Bounding box in GeoJSON for report | Polygon, CRS `EPSG:7844` |
| `open_file_date` | (no label) | `2025-10-18` |
| `extra:access_rights` | (no label) | `…/data-access-rights/open` |
| `extra:contact_uri` | Maintainer email | `GSQOpenData@resources.qld.gov.au` |
| `license_id` | Licence | `cc-by` |
| `related_reports` | Related reports | — |

Geometry is in GDA2020 (`EPSG:7844`), not WGS84. The difference is under two metres, which is invisible at footprint scale, so the map may draw it as WGS84; the preview and export code should keep the CRS rather than drop it.

Other schemas exist for each dataset type (`borehole`, `geochemistry`, `map-collection` and the rest). Only `report` has been inspected.

## Resource fields

| Field | Example | Note |
|---|---|---|
| `id` | `geo-doc1295812-cr121031` | Not a UUID |
| `name` | `EPM25853_Annual_Report_2020.pdf` | Use for the saved file name |
| `format` / `resource:format` | `PDF` | Both present |
| `size` | `null` | Standard field empty |
| `resource:size` | `6.25 MB` | Human string; parse it as an estimate, never as an exact byte count |
| `url` | `https://gsq-prod-ckan-horizon-public.s3.ap-southeast-2.amazonaws.com/Report%2f121031%2fDocument%2f1295812%2f<original file name>.pdf` | Object key is `Report/<n>/Document/<doc id>/<original name>`, URL-encoded. Refused to every client |
| `download_url` | `https://geoscience.data.qld.gov.au/data/dataset/<package id>/resource/<resource id>/download/<double-encoded key>` | The working route: redirects to a signed S3 link. First hop behind the WAF challenge |
| `datastore_active` | `false` | The flag is present on GSQ resources |
| `resource:resource_type` | `ASSOCIATED_DOCUMENT` | GSQ-specific |
| `hash` | empty | No checksum to verify against |

The template uses `download_url` (`files.link: "download_url"`), not `url`, and needs no URL rewrite. The earlier `files.downloadUrl` pattern (`/resources/{resource.id}/{basename}`) does not match the real object keys and has been removed from the example in [Site templates](templates.md).

## Still to check

- Whether cookie reuse from the core's HTTP client passes the firewall, or the visible window has to resolve each link (prototype on a desktop, see [HANDOVER](HANDOVER.md#next-steps-in-order)).
- Whether a non-browser request from a home connection is also challenged (a datacentre address was, on 13 December 2026).
- How long a cleared session lasts before GSQ asks again.
- Whether borehole files can be reached any way other than the portal's download cart.
- Field lists for the non-report dataset types.
- Rate limits: none observed at a few requests a minute; nothing published.
