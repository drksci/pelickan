#!/usr/bin/env bash
# Sets the GitHub repository description, homepage and topics for discoverability.
# Needs the gh CLI signed in with admin rights on the repository. Run once.
set -euo pipefail
repo="${1:-drksci/pelickan}"
gh api -X PATCH "repos/$repo" \
  -f description="Free open-source CKAN data explorer and bulk downloader for desktop, phone and terminal (TUI/CLI). Browse, search and download open data from data.gov.au, HDX, open.canada.ca and any CKAN portal." \
  -f homepage="https://drksci.github.io/pelickan/" >/dev/null
gh api -X PUT "repos/$repo/topics" --input - >/dev/null <<'JSON'
{"names":["ckan","open-data","opendata","open-government","data-portal","dataset","data-download","bulk-download","downloader","tui","cli","rust","ratatui","tauri","cross-platform","geoscience","humanitarian-data","data-explorer","gis","open-source"]}
JSON
echo "updated $repo"
