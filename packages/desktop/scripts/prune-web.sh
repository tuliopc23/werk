#!/bin/sh
# Takes the browser's own players and subtitle renderer out of a packaged copy of
# the web app: these apps play through mpv, which draws subtitles itself.
#   ./scripts/prune-web.sh <the copied web folder>
set -eu
web=$1
rm -rf "$web/static/webgpu-player" "$web/static/wasm"
rm -f "$web"/static/assets/jassub-worker* "$web"/static/font/default.*
