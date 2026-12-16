# Glossary

Terms used in these docs. The app itself avoids most of them on screen ([Product](product.md#words-on-screen)).

| Term | Meaning |
|---|---|
| **Action API** | CKAN's JSON API, at `/api/3/action/<action>`. Version 3 is the only version |
| **Ask** | Pelickan's optional AI assistance |
| **Bare URL** | A portal added by its address with no template; the app probes it and builds a default template |
| **CKAN** | Open-source software that many governments use to publish open data portals |
| **Collection** | Pelickan's word for a group of datasets: a CKAN organisation, group, tag, or the values of a facet, depending on the template |
| **Core** | `pelickan-core`, the Rust library that does everything except draw the UI |
| **DataStore** | Optional CKAN extension that holds tabular data as rows queryable through the API |
| **Dataset** | CKAN's "package": one record with metadata and files. GSQ calls them reports |
| **Facet** | A field the search engine counts values of, used for filters |
| **GSQ** | Geological Survey of Queensland, whose portal is Pelickan's first target |
| **Get** | Pelickan's verb for downloading: a file, a dataset or a collection. Key `g` |
| **Hosts** | The hostnames a template allows the app to contact for a site |
| **Library** | A folder Pelickan downloads into, with its queued and finished files. Shown with its progress and free space, and can be moved to another drive without downloading again |
| **Mirror** | Keep a collection's files in sync with a local folder |
| **Preflight** | The check before a large get: count, size, free space, new hosts |
| **Spare room** | Space Pelickan leaves free on every drive it writes to (2%, between 1 GB and 10 GB). A download pauses rather than eat into it |
| **Preview model** | The structured result of a previewer (document, table, image, features, log, tree, text) that each front end renders |
| **Portal session** | Cookies from a visible window where a person cleared a portal's check; reused only for that portal's link hops until it expires |
| **Registry** | The sources directory: the `templates/` folder of this repository, one folder per CKAN source, with a signed index |
| **Resolve** | Following a file link hop by hop, checking each host, until it reaches the file, a refusal or a challenge |
| **Resource** | CKAN's word for a file or link attached to a dataset. Pelickan says "file" |
| **Scheming** | ckanext-scheming, a CKAN extension for custom fields; it publishes field labels through the API |
| **Site** | A portal installed in Pelickan, by template or bare URL |
| **Signed link** | A storage URL with a time-limited signature (GSQ's S3 links last an hour). Usable by any client until it expires |
| **Site template** | A JSON file describing one portal's collections, labels, filters, file rules and branding. File extension `.pelickan.json` |
| **Solr** | The search engine behind CKAN's `package_search` |
| **Tier** | A template's standing in the registry: Verified, Community or Unlisted |
| **TUI** | Text user interface: the full-screen terminal mode of the `pelickan` executable |
| **Watch** | Follow a collection for new or changed datasets |
| **WAF** | Web application firewall in front of a portal; GSQ's challenges the first hop of file downloads |
