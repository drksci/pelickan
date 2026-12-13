# The tour GIF and the TUI screenshots in docs/images/, browsing the live GSQ portal.
# Run from the repository root with scripts/capture-screens.sh (it builds pelickan first).
Output docs/images/pelickan-tour.gif
Source docs/tapes/settings.tape

Hide
Type "export PELICKAN_DATA_DIR=$(mktemp -d); clear"
Enter
Type "pelickan --data-dir $PELICKAN_DATA_DIR"
Enter
Sleep 2s
Show

# With one site installed the app opens straight into it: report types on GSQ
Sleep 12s
Screenshot docs/images/tui-collections.png
Sleep 1s

# Back to the site picker
Escape
Sleep 1.5s
Screenshot docs/images/tui-sites.png
Enter
Sleep 4s

# The Queensland Government Mining Journal series
Down@150ms 12
Sleep 1.5s
Enter
Sleep 10s
Screenshot docs/images/tui-datasets.png

# One issue
Down 2
Sleep 800ms
Enter
Sleep 8s
Screenshot docs/images/tui-dataset.png
Sleep 1s

# Search the whole portal
Escape
Sleep 800ms
Escape
Sleep 1s
Type "/"
Sleep 400ms
Type "department of mines annual report"
Sleep 400ms
Enter
Sleep 6s
Screenshot docs/images/tui-search.png
Sleep 1.5s

Sleep 500ms
Type "q"
