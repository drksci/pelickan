# Template schema reference

Field-by-field reference for schema version 1 of a site template. [Site templates](templates.md) explains what templates are, shows worked examples and covers publishing and trust; this page is the lookup table. The JSON Schema file is `schema/template.v1.json` in this repository and is the source of truth; this page explains it. The core (`crates/pelickan-core/src/template.rs`) runs the schema first, then the checks a schema cannot express: placeholders and filters in the closed lists and available where they are used, `site.url`'s host in `hosts.api`, and a relative `files.layout`.

Schema 1 is a draft. It is frozen in Phase 3 ([Roadmap](roadmap.md)); fields may change before then.

## Conventions

- A template is one strict JSON file (no comments, no trailing commas), UTF-8, at most 256 KiB.
- Unknown top-level keys fail validation, so typos are caught. Keys beginning `x-` are allowed and ignored, for authors' notes.
- "Pattern" means a string that may contain placeholders. Every placeholder and filter must be in the closed lists below.
- Everything except `schema`, `id`, `version`, `name`, `site` and `hosts` is optional. A missing field takes the default the bare-URL probe would pick ([Site templates](templates.md#with-no-template)).

## Placeholders and filters

| Placeholder | Value |
|---|---|
| `{value}` | The current value in context: a facet value, a field value |
| `{field}` | In `collections` patterns only: the facet field (`collections.field`) |
| `{site.url}` | `site.url` |
| `{collection.slug}` | The collection's slug, from `collections.slug` |
| `{dataset.id}` | Dataset UUID |
| `{dataset.name}` | Dataset `name` (URL slug) |
| `{resource.id}` | Resource id |
| `{resource.url}` | Resource `url` as returned by the API |
| `{file.name}` | Saved file name: resource `name`, else the last segment of `url`, sanitised. A name with no extension gets one from the URL, else from the resource format (GSQ names have none) |
| `{file.stem}`, `{file.ext}` | Saved name without its extension; its extension, lower case (empty if none). Only in `get --to` for now; templates may not use them until schema v1 freezes |
| `{resource.format}` | CKAN format as given, or empty. Only in `get --to` for now |
| `{id}` | **New.** The text matched by an `identifiers` pattern (the whole match, or capture group 1 if the pattern has one) |
| `{q}` | **New.** The text the person typed |

Filters are applied with `|`, left to right: `{resource.url|basename|urlencode}`.

| Filter | Effect |
|---|---|
| `basename` | Last path segment of a URL or path, URL-decoded |
| `urlencode` | Percent-encode for one URL path segment |
| `uriTail` | Last segment of a URI after `/` or `#` |
| `slug` | Lower case, ASCII, words joined by `-` |
| `solrQuote` | Escape for use inside a double-quoted Solr term |
| `year` | Four-digit year from an ISO date |

## Top level

| Key | Type | Required | Meaning |
|---|---|---|---|
| `schema` | integer | yes | Format version. `1` |
| `id` | string | yes | Reverse-DNS style, lower case: `au.qld.gsq-reports`. Unique in the registry. Never reused for a different portal |
| `version` | string | yes | Semver of this template |
| `name` | string | yes | Display name of the site |
| `summary` | string | | One line shown in the directory |
| `publisher` | object | | `name` (string), `official` (boolean: true only if the portal operator publishes it) |
| `notice` | string | | Short text shown on the site home, e.g. a non-affiliation line |
| `site` | object | yes | See [site](#site) |
| `hosts` | object | yes | See [hosts](#hosts) |
| `http` | object | | See [http](#http) |
| `auth` | object | | See [auth](#auth) |
| `nouns` | object | | See [nouns](#nouns) |
| `collections` | object | | See [collections](#collections) |
| `datasets` | object | | See [datasets](#datasets) |
| `facets` | array | | See [facets](#facets) |
| `fields` | array | | See [fields](#fields) |
| `files` | object | | See [files](#files) |
| `datastore` | object | | See [datastore](#datastore) |
| `spatial` | object | | See [spatial](#spatial) |
| `citation` | object | | See [citation](#citation) |
| `identifiers` | array | | **New.** See [identifiers](#identifiers) |
| `starters` | array | | **New.** See [starters](#starters) |
| `search` | object | | **New.** See [search](#search) |
| `links` | array | | **New.** See [links](#links) |
| `refresh` | object | | `suggestedMinutes` (integer ≥ 5): how often the app suggests refreshing |
| `branding` | object | | See [branding](#branding) |
| `ai` | object | | `policy`: `"any"` (default), `"local-only"` or `"off"`. A ceiling only ([AI policy](templates.md#ai-policy)) |

## site

| Key | Type | Default | Meaning |
|---|---|---|---|
| `url` | string | required | Portal root, `https://` only, no trailing slash |
| `apiPath` | string | `/api/3/action/` | Path to the Action API under `url`. Change only for portals mounted under a prefix |

## hosts

Every host the app may contact for this site. Shown at install; a change needs approval on update.

| Key | Type | Meaning |
|---|---|---|
| `api` | array of hostnames | Hosts for API calls. Must include the host of `site.url`. Portal tokens go only here |
| `files` | array of host rules | Where files may be downloaded from without asking, including redirect targets such as signed storage links. A rule is `host`, `host:port` or `host/path/prefix/`; with a prefix only URLs under it match (`s3.ap-southeast-2.amazonaws.com/gsq-prod-ckan-horizon-public/`). A resource elsewhere asks the user once per host |

Exact hostnames only: no wildcards or IP addresses. Ports are allowed in `files` rules only.

## http

| Key | Type | Default | Limit |
|---|---|---|---|
| `pageSize` | integer | 100 | 1–1000. Lowered automatically if the portal returns fewer rows than asked |
| `maxConcurrent` | integer | 4 | 1–app ceiling (8). Per host |
| `minIntervalMs` | integer | 0 | Minimum gap between API requests |

There is no user-agent field. The app always identifies itself as `Pelickan/<version> (+url)` ([Decisions](decisions.md#honest-user-agent-and-the-documented-api-path)).

## auth

| Key | Type | Default | Meaning |
|---|---|---|---|
| `header` | string | `Authorization` | Header that carries a user's API token. `X-CKAN-API-Key` is tried on a 403 if this is left default |

The token itself is never in a template.

## nouns

What the site calls each level, as `[singular, plural]`.

| Key | Default |
|---|---|
| `collection` | `["collection", "collections"]` |
| `dataset` | `["dataset", "datasets"]` |
| `resource` | `["file", "files"]` |

## collections

| Key | Type | Default | Meaning |
|---|---|---|---|
| `source` | string | probed | `"facet"`, `"organizations"`, `"groups"`, `"tags"` or `"all"` |
| `field` | string | | With `facet`: the facet field whose values become collections |
| `q` | string | | Extra Solr query applied to every collection, e.g. `type:report` |
| `limit` | integer | 100 | Facet values to request |
| `label` | array | `["display_name", "{value}"]` | Candidates tried in order: a key of the facet item, or a pattern |
| `slug` | pattern | `{value\|slug}` | Used in paths and file layout |
| `filter` | pattern | `{field}:"{value\|solrQuote}"` | The `fq` that selects a collection's datasets |
| `fallback` | string | `"all"` | Source to use if this one returns nothing |

## datasets

| Key | Type | Default | Meaning |
|---|---|---|---|
| `sort` | string | `metadata_modified desc` | Solr sort for lists |
| `columns` | array | `["title", "formats", "modified"]` | From `name`, `title`, `formats`, `fileCount`, `modified`, `created`, `status`, `size`, or any field key |
| `searchFields` | array | `["title", "name", "notes"]` | Fields indexed for offline search, in addition to tags |
| `groupBy` | string | | **New.** A field (or `year` of `modified`, `created` or a date field) to group long lists under headings, e.g. `"year:extra:issue_date"`. Groups are collapsible; the app never groups fewer than 30 rows |
| `columns` also accepts | | | **New.** `license` and `thumbnail`. `thumbnail` shows a first-page or footprint thumbnail where the preview cache has one |

## facets

Array of filters shown on dataset lists.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `field` | string | required | Solr facet field |
| `label` | string | field name | Display label |
| `kind` | string | `"terms"` | `"terms"` (pick values) or `"dateRange"` |
| `format` | string | | `"uriTail"` to show the end of URI values |

## fields

Array of dataset fields to show with friendly labels, in this order, before "All fields".

| Key | Type | Default | Meaning |
|---|---|---|---|
| `field` | string | required | Key in the dataset JSON (top level, or under `extras`; the app reads both) |
| `label` | string | schema label, else key | Display label |
| `format` | string | `"text"` | `"text"`, `"uriTail"`, `"date"`, `"list"`, `"email"`, `"url"` |

## files

| Key | Type | Default | Meaning |
|---|---|---|---|
| `link` | string | `"url"` | Which resource field to fetch: `"url"`, or `"download_url"` (falls back to `url` when a resource has none) |
| `session` | string | `"none"` | `"browser"`: the portal checks for a person on file links, and the app may ask the person to clear it in a visible window and reuse that session for resolve hops ([File fetch](architecture.md#file-fetch)). `"none"`: a challenge is reported with "Open in browser" |
| `unavailable` | string | | Short note shown when a file is refused through the API, next to "View on portal" |
| `downloadUrl` | pattern | | Rewrite for the URL a file is fetched from |
| `downloadUrlMode` | string | `"off"` | `"prefer"` (use the rewrite, fall back to `url`), `"fallback"` (use `url`, try the rewrite on failure), `"off"` |
| `sizeField` | string | `size` | Field holding a size. Strings like `6.25 MB` are read as estimates |
| `formats` | object | | Map of file extension to previewer: `{"las": "well-log"}` |
| `layout` | pattern | `{collection.slug}/{dataset.name}/{file.name}` | Path under the download folder. Sanitised per segment; must stay under the root |
| `primary` | object | largest document | **New.** Which files count as "the main file" and are pre-ticked on a dataset page. See [files.primary](#filesprimary-hide-and-presets) |
| `hide` | array | `[]` | **New.** Rules for files collapsed under "Other files". Same rule shape as `primary` |
| `presets` | array | `[]` | **New.** Named bundles for the **Get** menu |

## files.primary, hide and presets

**New.** A *rule* selects files in one dataset. Every key that is present must match (AND); several rules in an array are tried in order and the first that selects at least one file wins.

| Key | Type | Meaning |
|---|---|---|
| `formats` | array | File extensions or MIME types |
| `name` | string | Regular expression on the file name (case-insensitive, RE2 syntax, 200 chars) |
| `pick` | string | `"all"` (default), `"largest"`, `"smallest"`, `"newest"` |
| `maxSize` | string | e.g. `"200 MiB"`; larger files do not match |

`files.primary` is a rule or an array of rules; matching files are pre-ticked and **Get** on a dataset fetches them. `files.hide` is an array of rules; matching files are collapsed, never deleted or blocked.

`files.presets` is an array of `{ "label": "Report PDFs", "rule": { … } }`. Each shows in the dataset **Get** menu and as a preflight filter for a collection get. At most 6 presets, labels 24 characters.

```json
"files": {
  "primary": [
    { "name": "(^|[-_])(report|body|main)", "formats": ["pdf"], "pick": "largest" },
    { "formats": ["pdf"], "pick": "largest" }
  ],
  "hide": [ { "formats": ["prj", "dbf", "xml"] }, { "name": "thumb" } ],
  "presets": [
    { "label": "Report PDFs", "rule": { "formats": ["pdf"] } },
    { "label": "Logs (LAS)",  "rule": { "formats": ["las"] } }
  ]
}
```

## datastore

| Key | Type | Default | Meaning |
|---|---|---|---|
| `preview` | boolean | probed | Use `datastore_search` for table previews of resources with `datastore_active` |

## spatial

| Key | Type | Default | Meaning |
|---|---|---|---|
| `geometryField` | string | `spatial` if present | Field holding GeoJSON for the footprint |
| `search` | string | probed | `"ext_bbox"` if the portal supports bounding-box search, else `"none"` (local filter only) |

## citation

| Key | Type | Meaning |
|---|---|---|
| `type` | string | BibTeX entry type: `misc`, `techreport`, `dataset` |
| `institution` | string | Publisher for the citation |
| `url` | pattern | Landing page for a dataset |
| `formats` | array | **New.** Offered in **Cite**: any of `bibtex` (default), `ris`, `csl-json`, `text`. `text` is a plain source line: title, publisher, date, licence, URL |

## identifiers

**New.** Patterns for things a person types or pastes that name one dataset. The smart box tries them before a text search ([Personas](design/personas.md#the-smart-box)).

| Key | Type | Meaning |
|---|---|---|
| `label` | string | What the pattern is, shown in the interpretation chip: "Report ID" |
| `match` | string | Regular expression, anchored, case-insensitive, RE2 syntax, 200 chars. Capture group 1, if present, is `{id}` |
| `query` | pattern | The search that finds it, e.g. `extra_identifier:"{id}"` or `name:{id\|slug}` |
| `example` | string | Shown as the search box hint |

```json
"identifiers": [
  { "label": "Report ID", "match": "^(CR\\d{3,6})$", "query": "extra_identifier:\"{id}\"", "example": "CR122290" }
]
```

If the query finds exactly one dataset the app opens it; otherwise it shows the matches under the chip.

## starters

**New.** Featured searches shown as **Start here** on the site home, in order, at most 8. A starter is a saved view the author thinks is worth opening.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `label` | string | required | 40 characters |
| `hint` | string | | One line, 80 characters |
| `collection` | string | | Collection value to open it in; none means site-wide |
| `q` | string | | Search text |
| `fq` | string | | Extra Solr filter |
| `facets` | object | | Pre-set facet values, `{ "res_format": ["LAS"] }` |
| `sort` | string | `datasets.sort` | Solr sort |
| `series` | boolean | `false` | Treat results as a series: sort oldest first, group by `datasets.groupBy`, and offer **Get series** and **Keep in sync** at the top |
| `icon` | string | | One of the built-in icon names (`well`, `map`, `book`, `flask`, `chart`, `calendar`, `new`) |

## search

**New.**

| Key | Type | Default | Meaning |
|---|---|---|---|
| `suggest` | string | probed | Type-ahead source: `"autocomplete"` (`package_autocomplete`), `"tags"` (`tag_autocomplete`), `"facet"` (values of `collections.field`), `"none"` |
| `sortWhenQuery` | string | `score desc, metadata_modified desc` | Sort used while a query is typed; the list's own sort returns when it is cleared |
| `defaultFacets` | object | | Facets applied to every site-wide search, shown as removable chips |

## links

**New.** URL patterns on the portal that Pelickan should open in the app when pasted, or when the system hands a link to it. Each item is `{ "match": pattern, "open": "dataset" | "resource" | "collection" | "search" }`; `match` is a regular expression over the full URL with named groups `id`, `name`, `rid`. Without this key the app recognises the standard CKAN shapes (`/dataset/<name>`, `/dataset/<name>/resource/<id>`, `/organization/<name>`, `/group/<name>`).

## branding

| Key | Type | Limit | Meaning |
|---|---|---|---|
| `accent` | string | `#rrggbb` | Accent colour. The app adjusts contrast for light and dark themes |
| `tagline` | string | 80 chars | Shown under the site name |
| `host` | string | | Short host label in the header |
| `motd` | array of strings | 20 items, 120 chars each | Rotating messages of the day |
| `logo` | string | PNG or JPEG, 256 KiB, HTTPS on a `hosts.api` host or a data URI | No SVG |

## Validation

`pelickan template lint <file>` and the editor's Check button run, in order:

1. JSON Schema validation.
2. Placeholder and filter names against the closed lists.
3. `site.url` host is in `hosts.api`.
4. Live checks (skipped with `--offline`): `status_show` answers; the collections query returns at least one row; a sample dataset resolves every `fields` key; a sample file link resolves, hop by hop, to a ranged GET on a `hosts.files` host. A firewall challenge on that check is a warning, and an error unless `files.session` is `"browser"`.

Errors block export and publishing. Warnings (an unlabelled custom field, a facet with no values) do not.
