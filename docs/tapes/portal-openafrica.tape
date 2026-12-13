# africa.open: search, open the dataset, try to get it. Run from the repository root (needs the portal reachable).
Output docs/images/portal-openafrica.gif
Source docs/tapes/settings.tape

Hide
Type "export PELICKAN_DATA_DIR=$(mktemp -d) PELICKAN_DOWNLOAD_DIR=$(mktemp -d); clear"
Enter
Type "pelickan --data-dir $PELICKAN_DATA_DIR --site africa.open"
Enter
Sleep 2s
Show
Sleep 7s
Screenshot docs/images/portal-openafrica-home.png
Type "/"
Sleep 400ms
Type "kenya master health facility list"
Sleep 300ms
Enter
Sleep 7s
Screenshot docs/images/portal-openafrica-search.png
Enter
Sleep 7s
Screenshot docs/images/portal-openafrica-dataset.png
Type "g"
Sleep 1500ms
Type "y"
Sleep 7s
Type "t"
Sleep 3s
Screenshot docs/images/portal-openafrica-get.png
Sleep 500ms
Escape
Type "q"
