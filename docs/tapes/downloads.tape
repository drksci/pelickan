# The downloads panel, getting a small dataset from data.gov.au (files there need no person check).
Output docs/images/tui-downloads.gif
Source docs/tapes/settings.tape

Hide
Type "export PELICKAN_DATA_DIR=$(mktemp -d) PELICKAN_DOWNLOAD_DIR=$(mktemp -d); clear"
Enter
Type "pelickan --data-dir $PELICKAN_DATA_DIR --site data.gov.au"
Enter
Sleep 5s
Show
Sleep 1s
Type "/"
Sleep 300ms
Type "super sunday bike count"
Enter
Sleep 5s
Enter
Sleep 5s
Type "G"
Sleep 1.5s
Type "y"
Sleep 2s
Type "t"
Sleep 5s
Screenshot docs/images/tui-downloads.png
Sleep 1s
Escape
Type "q"
