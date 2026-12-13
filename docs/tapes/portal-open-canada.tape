# ca.gc.open: search, open the dataset, try to get it. Run from the repository root (needs the portal reachable).
Output docs/images/portal-open-canada.gif
Source docs/tapes/settings.tape

Hide
Type "export PELICKAN_DATA_DIR=$(mktemp -d) PELICKAN_DOWNLOAD_DIR=$(mktemp -d); clear"
Enter
Type "pelickan --data-dir $PELICKAN_DATA_DIR --site ca.gc.open"
Enter
Sleep 2s
Show
Sleep 7s
Screenshot docs/images/portal-open-canada-home.png
Sleep 3s
Type "/"
Sleep 400ms
Type "fire cycle area burned grasslands"
Sleep 300ms
Enter
Sleep 7s
Screenshot docs/images/portal-open-canada-search.png
Enter
Sleep 7s
Screenshot docs/images/portal-open-canada-dataset.png
Type "g"
Sleep 1500ms
Type "y"
Sleep 7s
Type "t"
Sleep 3s
Screenshot docs/images/portal-open-canada-get.png
Sleep 500ms
Escape
Type "q"
