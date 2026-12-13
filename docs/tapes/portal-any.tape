# Any CKAN portal from a pasted address, with no template: add it from the picker, search, open, get.
Output docs/images/portal-any.gif
Source docs/tapes/settings.tape

Hide
Type "export PELICKAN_DATA_DIR=$(mktemp -d) PELICKAN_DOWNLOAD_DIR=$(mktemp -d); clear"
Enter
Type "pelickan --data-dir $PELICKAN_DATA_DIR"
Enter
Sleep 3s
Show
Sleep 6s
Escape
Sleep 1500ms
Type "a"
Sleep 1500ms
Type "https://data.gov.ie/dataset/air-quality-monitoring-data-dublin-city"
Sleep 1200ms
Screenshot docs/images/portal-any-paste.png
Sleep 2s
Enter
Sleep 9s
Screenshot docs/images/portal-any-home.png
Sleep 3s
Type "/"
Sleep 400ms
Type "air quality monitoring dublin"
Sleep 300ms
Enter
Sleep 8s
Screenshot docs/images/portal-any-search.png
Sleep 3s
Enter
Sleep 8s
Type "g"
Sleep 3s
Screenshot docs/images/portal-any-host.png
Sleep 3s
Escape
Type "q"
