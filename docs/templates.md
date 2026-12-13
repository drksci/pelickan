# Site templates

## What a template is

One JSON file, validated against a published JSON Schema. It contains data only: strings, numbers, lists, and URL patterns with a fixed set of placeholders. There are no scripts, no expressions with conditionals or loops, and no HTML.

Placeholders are `{value}`, `{field}` (collections only), `{site.url}`, `{collection.slug}`, `{dataset.id}`, `{dataset.name}`, `{resource.id}`, `{resource.url}`, `{file.name}`, with a closed set of filters: `basename`, `urlencode`, `uriTail`, `slug`, `solrQuote`, `year`. Anything else fails validation.

## Worked example for GSQ

GSQ is a real portal with an unusual shape: its collections come from a custom facet holding URIs, and its files are reached through the portal's download link, which sits behind a firewall check and redirects to a signed S3 link. The format is strict JSON; comments are for this document only.

```jsonc
{
  "schema": 1,
  "id": "au.qld.gsq-reports",
  "version": "1.0.0",
  "name": "Geological Survey of Queensland",
  "summary": "Company and government geoscience reports, maps and well logs.",
  "publisher": { "name": "Pelickan contributors", "official": false },
  "notice": "Not affiliated with GSQ. Data is published by GSQ; check its terms.",

  "site": {
    "url": "https://geoscience.data.qld.gov.au",
    "apiPath": "/api/3/action/"
  },

  // Every host the app may contact for this site. Shown at install.
  "hosts": {
    "api":   ["geoscience.data.qld.gov.au"],
    // A host may carry a path prefix: only this bucket on the regional S3 endpoint.
    "files": ["s3.ap-southeast-2.amazonaws.com/gsq-prod-ckan-horizon-public/"]
  },

  "http": {
    "pageSize": 50,
    "maxConcurrent": 4
  },

  "nouns": {
    "collection": ["report type", "report types"],
    "dataset":    ["report", "reports"],
    "resource":   ["file", "files"]
  },

  "collections": {
    "source": "facet",
    "field": "georesource_report_type",
    "q": "type:report",
    "limit": 100,
    "label": ["display_name", "{value|uriTail}"],
    "slug": "{value|uriTail}",
    "filter": "georesource_report_type:\"{value|solrQuote}\"",
    "fallback": "groups"
  },

  "datasets": {
    "sort": "metadata_modified desc",
    "columns": ["name", "title", "formats", "fileCount", "modified", "license", "thumbnail", "status"],
    "searchFields": ["title", "name", "notes"],
    "groupBy": "year:modified"
  },

  // Pleasure-path keys (proposed; see design/personas.md). Values here are illustrative
  // until checked against GSQ's real data.
  "identifiers": [
    { "label": "Report ID", "match": "^(CR\\d{3,6})$", "query": "extra_identifier:\"{id}\"", "example": "CR122290" }
  ],
  "starters": [
    { "label": "New this week", "hint": "Reports lodged in the last 7 days", "sort": "metadata_modified desc", "icon": "new" },
    { "label": "Well logs (LAS)", "facets": { "res_format": ["LAS"] }, "icon": "well" },
    { "label": "Mining Journal, every issue", "collection": "Queensland Government Mining Journal", "series": true, "icon": "book" }
  ],
  "search": { "suggest": "autocomplete", "sortWhenQuery": "score desc, metadata_modified desc" },

  "facets": [
    { "field": "res_format", "label": "File type" },
    { "field": "metadata_modified", "label": "Updated", "kind": "dateRange" }
  ],

  "fields": [
    { "field": "extra:identifier", "label": "Report ID" },
    { "field": "georesource_report_type", "label": "Report type", "format": "uriTail" },
    { "field": "resource_authority_permit", "label": "Permit" },
    { "field": "owner", "label": "Report owner" },
    { "field": "commodity", "label": "Commodity", "format": "uriTail" },
    { "field": "dataset_start_date", "label": "Period start", "format": "date" },
    { "field": "dataset_completion_date", "label": "Period end", "format": "date" },
    { "field": "open_file_date", "label": "Open file date", "format": "date" }
    // labels and keys from scheming_dataset_schema_show?type=report, 13 Dec 2026 (see gsq.md)
  ],

  "files": {
    // GSQ's resource `url` (S3) is refused to everyone; its portal download link
    // redirects to a signed S3 link. The download link is behind a firewall check
    // that a person clears once per session (13 Dec 2026, see gsq.md).
    "link": "download_url",
    "session": "browser",
    "unavailable": "Some GSQ files (boreholes) are only offered through the portal's download cart.",
    "sizeField": "resource:size",             // "6.25 MB": read as an estimate
    "formats": { "las": "well-log" },
    "layout": "{collection.slug}/{dataset.name}/{file.name}",
    "primary": [
      { "name": "(^|[-_])(report|body|main)", "formats": ["pdf"], "pick": "largest" },
      { "formats": ["pdf"], "pick": "largest" }
    ],
    "hide": [ { "formats": ["prj", "dbf", "xml"] } ],
    "presets": [
      { "label": "Report PDFs", "rule": { "formats": ["pdf"] } },
      { "label": "Logs (LAS)", "rule": { "formats": ["las"] } }
    ]
  },

  "spatial": { "geometryField": "spatial", "search": "ext_bbox" },  // GeoJSON in EPSG:7844; ext_bbox tested live 13 Dec 2026

  "citation": {
    "type": "techreport",
    "institution": "Geological Survey of Queensland",
    "url": "{site.url}/dataset/{dataset.id}",
    "formats": ["bibtex", "ris", "text"]
  },

  "refresh": { "suggestedMinutes": 15 },

  "branding": {
    "accent": "#c5a3ff",
    "tagline": "Over 100,000 reports. Zero excuses.",
    "host": "data.qld.gov.au",
    "motd": [
      "Over 100,000 reports. Zero excuses.",
      "Minerals don't download themselves, mate."
    ]
  }
}
```

With this file loaded, the generic client lists GSQ's report types, pages their reports and downloads their files using GSQ's documented `/api/3/action/` path and Pelickan's own user agent, with no GSQ-specific code. That is the acceptance test for Phase 0. Listing and paging work today. Downloading works through the portal's download link once a person has cleared GSQ's check ([File fetch](architecture.md#file-fetch)); whether the cleared session can be reused from the core's HTTP client is still to be proven by prototype. Every key is defined in the [Template schema reference](template-schema.md).

## Second example, a differently shaped portal

Illustrative (`data.example.org` is not a real portal). Organisations instead of a custom facet, tabular data in the DataStore, standard download URLs.

```jsonc
{
  "schema": 1,
  "id": "org.example.city-open-data",
  "version": "0.3.1",
  "name": "Example City Open Data",
  "site": { "url": "https://data.example.org" },      // apiPath defaults to /api/3/action/
  "hosts": { "api": ["data.example.org"], "files": ["data.example.org"] },
  "collections": { "source": "organizations" },
  "facets": [
    { "field": "tags", "label": "Topic" },
    { "field": "res_format", "label": "File type" },
    { "field": "license_id", "label": "Licence" }
  ],
  "datastore": { "preview": true },                    // table preview straight from the API
  "spatial": { "geometryField": "spatial", "search": "ext_bbox" }
}
```

## With no template

Paste a URL and the app probes it, then builds a provisional template in memory. There is one code path: "no template" means "the generated default template".

| Probe | Used for |
|---|---|
| `status_show` | CKAN version, list of extensions (when exposed) |
| `package_search?rows=0` with `facet.field` for `organization`, `groups`, `tags`, `res_format`, `license_id` | Dataset count, default filters, and which grouping has content |
| `organization_list` / `group_list` | Collections. Organisations if any exist, else groups, else one collection called "All datasets" |
| `scheming_dataset_schema_list` / `_show` (if ckanext-scheming is listed) | Field labels and choice lists for custom schemas |
| First page of results | Whether resources carry `datastore_active`, whether datasets carry a `spatial` field |

Every entry in [Features](features.md) works on a bare URL: browse, search, filter, drill down, preview, get, watch, sync, CLI. What is missing is polish: custom facets get their raw field names, unknown fields appear under "All fields" as key and value, there is no download-URL rewrite, no session fallback (a firewall challenge on a bare URL is reported with "Open in browser"), no citation format, no map unless a standard `spatial` field is found, and no branding. GSQ works on a bare URL; its template adds report types, labels, citation and branding, which is why it ships built in.

## AI policy

Pelickan's optional AI assistance ([Ask](product.md#ask-optional-ai-assistance)) is configured by the user, never by a template. A template may carry one value, `"ai": { "policy": "any" | "local-only" | "off" }`, as a ceiling for its portal: `local-only` keeps the portal's data to models running on the user's own device or network, and `off` hides Ask for that site. The default is `any`. The user's per-site setting can be stricter than the template's and cannot be looser. A change to `ai.policy` that loosens it needs approval on update, like a change to `hosts`.

## Authoring

1. `Add site` → paste URL → the app shows the provisional template working.
2. `Customise this site` opens the template editor (desktop only): a form on the left (collections source, filters, field labels, file rules, branding), the live site on the right. Each change re-renders. No JSON is shown unless asked for.
3. A "Check" button runs the linter: schema validation, every host reachable, collections query returns rows, a sample download URL answers a `HEAD`, placeholders resolve.
4. `Export` writes `<id>-<version>.pelickan.json`. It can be emailed, put on a shared drive, or published.

CLI equivalent: `pelickan template init <url>`, edit, `pelickan template lint`.

## Publishing, discovery, versioning, updates

**Registry: the sources directory in this repository.** The registry is the `templates/` folder of `drksci/pelickan` itself, one folder per CKAN source: `templates/<id>/<version>.pelickan.json`, a `README.md` per source recording what was observed on that portal and when (the way [gsq.md](gsq.md) does for GSQ), and a generated `templates/index.json`. A source can be any organisation's, government's or open-data CKAN portal. Each template carries everything Pelickan needs to present that portal well: collections, labels, filters, fields, branding, and download behaviour such as `files.link` and `files.session`. Built-in templates are the ones flagged `builtIn` in the index and compiled into the app; the rest are fetched from the index. Publishing is a pull request; the editor's `Publish…` button exports the file and opens the repository's "new file" page in the browser, and the author submits it under their own account. CI runs the linter and a live smoke test against the portal. A maintainer merges. The app reads `index.json` over HTTPS and caches it, so discovery works offline after the first run.

**Three ways in.** The in-app directory (search by name, place or URL), a file opened in the app (dropped on the window on desktop, shared to Pelickan on a phone), or a URL to a template file. Pasting a portal URL also checks the directory for templates whose `site.url` matches and offers them.

**Tiers.**

| Tier | Meaning | Install behaviour |
|---|---|---|
| Verified | In the registry, reviewed, and the portal operator or a registry maintainer vouches for it | One click |
| Community | In the registry, passed CI, reviewed for form only | One click, with the hosts shown |
| Unlisted | From a file or URL | The consent screen in [Screens](product.md#desktop-screens), every time |

**Versioning.** `schema` is the format version (integer); the app reads the current and previous schema and migrates on load. `version` is semver for the template itself. Old versions stay in the registry so a user can pin or roll back.

**Updates.** Checked when the directory index refreshes. An update that only changes labels, filters, fields or branding applies automatically and is noted in "What changed". An update that changes `hosts`, `files.downloadUrl`, `files.link`, `files.session` or `site.url`, or loosens `ai.policy`, never applies automatically: the user sees the difference and approves or stays on the old version.

**Local changes.** User edits to an installed template are stored as an overlay on top of it, so an update does not discard them. "Reset to published" removes the overlay.

**Integrity.** `index.json` carries a SHA-256 for each template file and is signed with a registry key pinned in the app. This protects against a tampered mirror or CDN; it does not make a reviewed template trustworthy by itself, which is what the next section is for.

## Trust model

Templates contain no code, and that is deliberate. The app can write to disk and reach the network. A scripting hook in a template would hand both to whoever wrote the template, and the only way to make that safe is a sandbox plus a permission system, which is more product than the rest of this document. Every portal difference found so far (a facet name, a URL rewrite, a header, a label) fits in declarative fields. If a portal ever needs logic the schema cannot express, the answer is a new declarative field shipped in the app, reviewed once, available to everyone.

What a hostile template could still do, and what limits it:

| Risk | Limit |
|---|---|
| Point at a fake portal and show misleading data | Hosts are shown at install and in the site header; Verified tier requires the real operator's domain; `site.url` changes need re-approval |
| Send the user's requests or token to a third party | Network access for a site is restricted to its `hosts`. Tokens are stored per site origin in the OS keychain, sent only to `hosts.api`, never to `hosts.files`, never written into a template |
| Serve malware as a "dataset" | Same as any download: files are saved, never executed; "Open" hands the file to the OS with its usual warnings; previewers parse in a worker with size and time caps and no network |
| Inject script through text | Descriptions render as sanitised Markdown; HTML resources are shown as text or handed to the browser, never rendered in the app window; branding accepts PNG/JPEG under a size cap, no SVG |
| Write outside the download folder | `files.layout` output is sanitised per segment (reserved characters and names, length, case collisions), `..` and absolute paths are rejected, the result must stay under the chosen root |
| Hammer a portal | App-wide ceilings on concurrency and request rate that a template can lower but not raise |
| Send the user's data to an AI service | Templates cannot name an AI provider, endpoint, prompt or key. The only AI field is `ai.policy`, which can restrict and never enable ([AI policy](#ai-policy)) |
| Use a portal session for something else | A session the person cleared is stored per portal host and sent only on resolve hops to `hosts.api`, never to file hosts or redirect targets. A template can say a portal uses one (`files.session`); it cannot read, export or redirect it ([File fetch](architecture.md#file-fetch)) |
| Quietly change behaviour later | Sensitive fields need approval on update ([Publishing](templates.md#publishing-discovery-versioning-updates)); every version stays in Git history |

## Licence

Templates published to the registry are dedicated to the public domain under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/), so anyone can copy, adapt or ship them. The data they point at stays under each portal's own terms.
