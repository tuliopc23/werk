#!/usr/bin/env bash
# Turns a raw window capture of the app into a site picture: window buttons covered with header
# background, rounded corners, 2400px wide JPEG.
#   scripts/prep-shot.sh <capture.png> <out-name> [crop WxH+X+Y]
# The out name lands in src/assets/shots/<out-name>.jpg.
# Look at the capture first: nothing private (notifications, chats) may be in it.
set -euo pipefail
cd "$(dirname "$0")/.."
IN="$1"; NAME="$2"; CROP="${3:-}"
OUT="src/assets/shots/$NAME.jpg"
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
if [ -n "$CROP" ]; then magick "$IN" -crop "$CROP" +repage "$TMP/a.png"; else cp "$IN" "$TMP/a.png"; fi
W=$(magick identify -format %w "$TMP/a.png"); H=$(magick identify -format %h "$TMP/a.png")
# Header background from the empty stretch beside the back button, laid over the traffic lights.
magick "$TMP/a.png" \( +clone -crop 170x58+700+0 +repage \) -geometry +0+0 -composite "$TMP/b.png"
# Rounded corners (radius 38 on the dark window colour).
magick -size "${W}x${H}" xc:black -fill white -draw "roundrectangle 0,0,$((W-1)),$((H-1)),38,38" "$TMP/mask.png"
magick -size "${W}x${H}" xc:'#141413' "$TMP/b.png" "$TMP/mask.png" -composite "$TMP/c.png"
magick "$TMP/c.png" -resize 2400x -quality 86 "$OUT"
magick identify "$OUT"
