#!/usr/bin/env bash
# Re-capture the TUI screenshots and GIFs in docs/images/ from the current build.
# Needs vhs (https://github.com/charmbracelet/vhs), ttyd and ffmpeg, and network access to the portals.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -p pelickan-cli
export PATH="$PWD/target/release:$PATH"
for tape in docs/tapes/tour.tape docs/tapes/series.tape docs/tapes/queue.tape docs/tapes/palette.tape docs/tapes/portal-hdx.tape docs/tapes/portal-openafrica.tape docs/tapes/portal-opendata-dk.tape docs/tapes/portal-open-canada.tape docs/tapes/portal-any.tape; do
  echo "capturing $tape"
  vhs "$tape"
done
rm -f docs/images/portal-*.gif docs/images/tui-downloads.gif docs/images/tui-series.gif docs/images/tui-palette.gif
ls -la docs/images/
