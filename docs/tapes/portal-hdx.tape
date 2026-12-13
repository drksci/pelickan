# org.humdata.hdx: search, open the dataset, try to get it. Run from the repository root (needs the portal reachable).
Output docs/images/portal-hdx.gif
Source docs/tapes/settings.tape

Hide
Type "export PELICKAN_DATA_DIR=$(mktemp -d) PELICKAN_DOWNLOAD_DIR=$(mktemp -d); clear"
Enter
Type "pelickan --data-dir $PELICKAN_DATA_DIR --site org.humdata.hdx"
Enter
Sleep 2s
Show
Sleep 7s
Screenshot docs/images/portal-hdx-home.png
Type "/"
Sleep 400ms
Type "pakistan subnational administrative boundaries"
Sleep 300ms
Enter
Sleep 7s
Screenshot docs/images/portal-hdx-search.png
Enter
Sleep 7s
Screenshot docs/images/portal-hdx-dataset.png
Type "g"
Sleep 1500ms
Type "y"
Sleep 7s
Type "t"
Sleep 3s
Screenshot docs/images/portal-hdx-get.png
Sleep 500ms
Escape
Type "q"
