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

# Site picker
Sleep 2s
Screenshot docs/images/tui-sites.png

# Report types (the first load from a fresh cache takes a few seconds)
Enter
Sleep 9s
Screenshot docs/images/tui-collections.png
Sleep 1s

# The Queensland Government Mining Journal series
Down@120ms 12
Sleep 1s
Enter
Sleep 7s
Screenshot docs/images/tui-datasets.png

# One issue
Down 2
Sleep 600ms
Enter
Sleep 6s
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
