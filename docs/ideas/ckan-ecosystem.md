# Ideas from the CKAN ecosystem

Survey date: 2026-12-13. Sources: the top-starred CKAN repos on GitHub (ckan/ckan, ckanapi, ckanext-dcat, harvest, spatial, scheming, xloader, ondata/ckan-mcp-server, datopian/portaljs, kukan). Only public READMEs were read; nothing was run.

Rules for every idea: user-first (pleasure path), local-first, works on any CKAN from a pasted URL, and read-only against the portal. Pelickan never writes to a portal. Most CKAN tooling is for publishers; Pelickan is for the person downloading, so we borrow the ideas and flip them.

Personas: **L** librarian/archivist, **R** researcher, **P** professional (analyst, consultant, geologist).
Effort: **S** days, **M** about a week or two, **L** several weeks.

## Ranked list

### 1. Portal finder (directory of CKAN sites)
- **Source:** ondata/ckan-mcp-server (`ckan_find_portals`, a registry of about 950 portals filterable by country, language, size, DataStore).
- **Our way:** A bundled, offline portal list that powers the "paste a URL" box as a search ("Queensland", "health", "Canada"). Picking one runs the usual probe. The list is a data file, refreshed with each release and never fetched silently. Users can add their own.
- **Value:** L high, R high, P medium. Removes the "what is the URL?" step.
- **Effort:** S to M (build the list from the public CKAN site registry; check licence first).

### 2. Mirror a whole portal or organisation to a local library (dump and resume)
- **Source:** ckanapi `dump datasets` (JSON Lines, gzip, parallel workers, resume from last record, split ranges).
- **Our way:** "Keep a copy of this organisation's catalogue" saves metadata only (not files) into the local SQLite cache as one JSON Lines snapshot. Resumable, polite (our existing rate limits), and the snapshot is a plain file the person owns. This is the foundation for offline search and the full-text library.
- **Value:** L high (preservation), R high, P medium.
- **Effort:** M. It extends the planned metadata cache plus FTS5.

### 3. Data package export (datapackage.json beside every download)
- **Source:** ckanapi datapackage export; portaljs and ckanext-datapackager (Frictionless).
- **Our way:** After a get, write a small `datapackage.json` (or `pelickan.json`) sidecar with title, licence, source URL, resource list, checksums and fetch date. Tidy provenance with zero extra clicks, and a folder that explains itself in five years.
- **Value:** L high, R high, P medium.
- **Effort:** S. Most fields are already in the queue and portal stores.

### 4. Change-aware sync using hashes and metadata_modified
- **Source:** ckanext-xloader (re-run only when the file hash changed); ckanext-harvest (scheduled jobs with run reports).
- **Our way:** Follow/Sync already exists; add hash and size comparison so "nothing changed" is the common, quiet answer. Show a plain-language run report in Activity ("3 new, 1 updated, 0 failed") with the failures one tap from retry. No scheduler server: the OS scheduler or an app-open check is enough.
- **Value:** L high, R medium, P high.
- **Effort:** S to M.

### 5. Ask over the portal (traceable AI answers)
- **Source:** ondata/ckan-mcp-server and okfn/mcp-server ("answers fully traceable to datasets"); kukan (optional AI with Bedrock/OpenAI/Ollama).
- **Our way:** Already planned as Ask. Borrow two things: every answer cites the dataset and resource it came from, and tool output is capped (the MCP server caps at 50,000 characters and flags truncation) so a small local model copes. Also ship Pelickan itself as an MCP server (read-only tools: search, show, plan download) so Claude Desktop or any agent can drive the same core. AI still only proposes downloads.
- **Value:** R high, P high, L medium.
- **Effort:** M (MCP wrapper over existing core is small; citations are in the Ask work).

### 6. Spatial search by drawing a box
- **Source:** ckanext-spatial (bbox search through Solr; many portals expose the `ext_bbox` parameter), ckanext-geoview.
- **Our way:** A "within this map area" filter on portals that support `ext_bbox`, detected by probe (if it fails, hide it). Map link and a tiny preview for GeoJSON; no tile server of our own. Ties into the planned spatial viewer.
- **Value:** P high (geologists, planners), R medium.
- **Effort:** M. Needs probe support for `ext_bbox` and a map widget.

### 7. Portal-wide stats ("what is on this portal?")
- **Source:** ondata/ckan-mcp-server (`ckan_catalog_stats`, `rows: 0` for counts and facets).
- **Our way:** A first-run overview card after pasting a URL: dataset count, top organisations, top formats, newest and oldest. One facet-only request (`rows=0`), cached. It answers "is this the right portal?" in one second and gives the filters a starting point.
- **Value:** L medium, R high, P high.
- **Effort:** S.

### 8. Peek at tables without downloading (DataStore)
- **Source:** ondata/ckan-mcp-server (`datastore_search`, `datastore_search_sql`); xloader (what makes DataStore tables exist).
- **Our way:** If a resource has a DataStore table, show the first 100 rows and column types straight from `datastore_search` before any file is downloaded. Offer "download only these rows as CSV" through the same API with filters, which is often smaller than the file. Read-only, and falls back to a normal download when no table exists.
- **Value:** R high, P high.
- **Effort:** S to M.

### 9. Export-ready RDF and DCAT for the librarian
- **Source:** ckanext-dcat (DCAT, DCAT-AP 1.1/2.1/3, RDF serializations, Croissant ML for datasets).
- **Our way:** Many portals already serve `/dataset/{id}.rdf` or `.jsonld`. Offer "also save the catalogue record as DCAT" next to the file, and read DCAT from non-CKAN catalogues in the long run. Pairs well with idea 3 (one metadata sidecar, two formats).
- **Value:** L high, R medium, P low.
- **Effort:** S for saving what the portal serves, L for reading DCAT-only catalogues.

### 10. Data quality hints before you download
- **Source:** ondata/ckan-mcp-server (MQA quality scores for dati.gov.it); portaljs (infer a Table Schema, check data quality).
- **Our way:** Small, honest badges from metadata we already have: licence present, last updated, file format, size, link reachable (HEAD, only when asked). Do not invent scores. After download, optional local checks (row count, encoding, empty columns) shown as plain notes.
- **Value:** R high, P high, L medium.
- **Effort:** M.

### 11. Output caps and a calm failure mode for huge portals
- **Source:** ondata/ckan-mcp-server (caps, `_truncated` flags, default-deny hostnames, SSRF checks, audit log levels).
- **Our way:** Not a feature people see, but worth copying: cap result sizes shown in the UI and to Ask, refuse private-network addresses when a pasted URL resolves to one (unless the person confirms), and keep a local, plain-text request log the person can read (full, minimal or off). It supports the privacy promise.
- **Value:** all personas, indirect trust.
- **Effort:** S.

### 12. Custom field display from portal schemas
- **Source:** ckanext-scheming (portals define custom dataset fields such as "licence type" or "report year"); ckanext-canada.
- **Our way:** When `package_show` returns extras or scheming fields, show them in a tidy "Details" table with the portal's own labels where `scheming_dataset_schema_show` is available, and let templates name the fields that matter (e.g. GSQ report number as a filter and a filename token). Fully read-only.
- **Value:** L high, P high.
- **Effort:** M.

## Considered and left out
- **Publishing, harvesting into a portal, loading into DataStore** (harvest, xloader, ckanapi `load`/`delete`): these write to a portal. Out of scope by design.
- **Running our own catalogue server** (kukan, portaljs): different product. We could, however, export a static "my library" page from the local cache later.
- **Google Analytics download stats** (ckanext-googleanalytics): server-side data we cannot read. If a portal shows `tracking_summary`, we can display "popular" for free.
- **Pages, showcase, cloud storage extensions**: publisher features. The showcase idea (who used this dataset) might make a nice read-only link if a portal exposes it.

## Suggested order
1. Quick wins that need no new foundations: #7 portal stats, #3 sidecar, #11 caps and request log.
2. With the metadata cache: #2 mirror, #4 sync reports, #10 hints.
3. With the viewers: #8 table peek, #6 spatial filter, #12 portal fields.
4. With Ask: #5 (citations and a read-only MCP server), then #1 portal finder, #9 DCAT.
