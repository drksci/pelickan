# The command palette (colon or ctrl-k) over a portal's report list.
Output docs/images/tui-palette.gif
Source docs/tapes/settings.tape

Hide
Type "export PELICKAN_DATA_DIR=$(mktemp -d) PELICKAN_DOWNLOAD_DIR=$(mktemp -d); clear"
Enter
Type "pelickan --data-dir $PELICKAN_DATA_DIR --site gsq"
Enter
Sleep 2s
Show
Sleep 10s
Type ":"
Sleep 1500ms
Type "down"
Sleep 1s
Screenshot docs/images/tui-palette.png
Sleep 500ms
Escape
Type "q"
