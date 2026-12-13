# Search a whole series on GSQ and queue every match with b (stops at the confirm box).
Output docs/images/tui-series.gif
Source docs/tapes/settings.tape

Hide
Type "export PELICKAN_DATA_DIR=$(mktemp -d) PELICKAN_DOWNLOAD_DIR=$(mktemp -d); clear"
Enter
Type "pelickan --data-dir $PELICKAN_DATA_DIR --site gsq"
Enter
Sleep 2s
Show
Sleep 10s
Type "/"
Sleep 400ms
Type "queensland government mining journal"
Enter
Sleep 8s
Screenshot docs/images/tui-series-results.png
Type "b"
Sleep 25s
Screenshot docs/images/tui-series-confirm.png
Sleep 500ms
Escape
Type "q"
