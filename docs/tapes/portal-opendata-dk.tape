# dk.opendata: search, open the dataset, try to get it. Run from the repository root (needs the portal reachable).
Output docs/images/portal-opendata-dk.gif
Source docs/tapes/settings.tape

Hide
Type "export PELICKAN_DATA_DIR=$(mktemp -d) PELICKAN_DOWNLOAD_DIR=$(mktemp -d); clear"
Enter
Type "pelickan --data-dir $PELICKAN_DATA_DIR --site dk.opendata"
Enter
Sleep 2s
Show
Sleep 10s
Screenshot docs/images/portal-opendata-dk-home.png
Sleep 3s
Type "/"
Sleep 400ms
Type "trafiktal"
Sleep 300ms
Enter
Sleep 7s
Screenshot docs/images/portal-opendata-dk-search.png
Enter
Sleep 7s
Screenshot docs/images/portal-opendata-dk-dataset.png
Type "g"
Sleep 1500ms
Type "y"
Sleep 7s
Type "t"
Sleep 3s
Screenshot docs/images/portal-opendata-dk-get.png
Sleep 500ms
Escape
Type "q"
