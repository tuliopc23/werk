#!/usr/bin/env sh
set -eu

# Downloads static Latin WOFF2 font files for Werk from Fontsource CDN (jsDelivr).
# Static WOFF2 files are preferred over variable fonts for older Chromium 76+ Smart TV WebViews.
# Alternatively, install directly via pnpm so Rsbuild bundles them into dist-standalone:
#   pnpm -F @aiostreams/web add @fontsource/familjen-grotesk @fontsource/host-grotesk @fontsource/fragment-mono

SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
FONT_DIR="${SCRIPT_DIR}/fonts"
mkdir -p "$FONT_DIR"

BASE="https://cdn.jsdelivr.net/npm"

fetch() {
  out="$1"
  pkg_path="$2"
  echo "Downloading ${out} ..."
  curl -fsSL "${BASE}/${pkg_path}" -o "${FONT_DIR}/${out}"
}

fetch "familjen-grotesk-latin-600-normal.woff2" "@fontsource/familjen-grotesk/files/familjen-grotesk-latin-600-normal.woff2"
fetch "familjen-grotesk-latin-700-normal.woff2" "@fontsource/familjen-grotesk/files/familjen-grotesk-latin-700-normal.woff2"
fetch "host-grotesk-latin-400-normal.woff2"     "@fontsource/host-grotesk/files/host-grotesk-latin-400-normal.woff2"
fetch "host-grotesk-latin-500-normal.woff2"     "@fontsource/host-grotesk/files/host-grotesk-latin-500-normal.woff2"
fetch "host-grotesk-latin-600-normal.woff2"     "@fontsource/host-grotesk/files/host-grotesk-latin-600-normal.woff2"
fetch "fragment-mono-latin-400-normal.woff2"    "@fontsource/fragment-mono/files/fragment-mono-latin-400-normal.woff2"

echo "Done. WOFF2 fonts saved in: ${FONT_DIR}"
ls -lh "$FONT_DIR"
