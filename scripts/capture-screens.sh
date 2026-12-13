#!/usr/bin/env bash
# Re-capture the TUI screenshots and GIFs in docs/images/ from the current build.
# Needs vhs (https://github.com/charmbracelet/vhs), ttyd and ffmpeg, and network access to the portals.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -p pelickan-cli
export PATH="$PWD/target/release:$PATH"
for tape in docs/tapes/tour.tape docs/tapes/downloads.tape; do
  echo "capturing $tape"
  vhs "$tape"
done
rm -f docs/images/tui-downloads.gif
ls -la docs/images/
