# Use cases

Stories that shaped Pelickan, written from the point of view of the person doing the work. Each one names the features it needs and whether they exist yet.

## Compile a historic record from a report series

**The person.** A hobbyist researcher piecing together the production history of old mines in one district: what each mine produced, year by year, from the 1880s on. They are not a programmer and have never heard of CKAN.

**What they want.** Every edition of a state mining journal and every annual report of the old mines department, a couple of hundred scanned documents, on their own computer, and the ability to search all of them at once for a mine's name, the way a newspaper archive lets you search every page.

**Where the documents are.** The Geological Survey of Queensland portal holds both series as ordinary datasets: the *Queensland Government Mining Journal* is a report type of its own with over 1,200 issues, and the annual reports turn up in a site search for "department of mines annual report", next to a published index of them. Each dataset has a scanned PDF or TIFF, and the older scans have poor or no text layer.

**What they do today.** Open each report page in a browser, click through to the file, save it, rename it, and repeat a few hundred times. Then open each PDF and use its own search box, one file at a time. Old scans with no text cannot be searched at all.

**What Pelickan does.**

1. **Find the series.** Search the site, or open the report type, and narrow with filters until the list is the series. The list shows how many reports and how many files that is.
2. **Get the series in one go.** "Get all 214" on the result list, with a preflight that shows the total size, the free space and the folder, and lets them keep only PDFs. Files are named and foldered consistently and the queue survives a closed laptop. If the portal wants a person to confirm once, the app asks once and carries on.
3. **Make it searchable.** Pelickan reads the text of every downloaded file into its local library index. Scans with no usable text are OCR'd on the device, page by page, in the background.
4. **Search every page.** One search box over the library: "Mount Morgan 1897" lists every page that mentions it across all the documents, with the snippet and a click through to that page of the scan.
5. **Ask across the documents (optional).** With an AI provider connected, "Which years does the journal report gold output for the Alpha mine, and how much?" comes back as a table with a page citation for every number, so each figure can be checked against the scan.
6. **Take it with them.** Export the hits as CSV, or the whole library index, to carry on in a spreadsheet.

**Features it needs.** Get a search result or collection as a series ([Getting files](features.md#getting-files), built in the terminal); text extraction, OCR and full-text search of downloaded files, and Ask over them ([Library](features.md#library-full-text-search-of-what-you-got)). Status: browsing, search and series gets (`pelickan get --query … --formats pdf`, with a resumable queue) work in the terminal today; the library and OCR are on the [roadmap](roadmap.md).

## Keep a mirror of a collection current

**The person.** An analyst who uses one portal every week and wants a local copy of a collection that stays up to date.

**What Pelickan does.** "Watch" the collection to be told what is new, then "Keep in sync" to mirror it to a folder. Each sync fetches only what changed and writes an index spreadsheet beside the files. On a server, `pelickan sync` runs from cron. See [Watch and mirror](features.md#watch-and-mirror).

## Make a new portal friendly for everyone

**The person.** Someone who knows a portal well, perhaps on its staff, and wants it to make sense to people who have never used it.

**What Pelickan does.** Any CKAN portal already works from its address. A site template, one JSON file written in an afternoon with `pelickan template init` and `lint`, renames collections and datasets in the portal's own words, picks the useful filters and fields, and adds a tagline. A pull request to the `templates/` folder makes it available to everyone. See [Site templates](templates.md).
