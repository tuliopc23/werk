#!/usr/bin/env bash
# Captures the 1200x630 share images into public/og/ from the /og-card routes.
# Needs Chrome and the taste kit's shoot.mjs. Run from anywhere; it works in packages/landing.
set -euo pipefail
cd "$(dirname "$0")/.."
SHOOT="${SHOOT:-$HOME/.claude/skills/design-taste-frontend/scripts/shoot.mjs}"
OUT=public/og; TMP="$(mktemp -d)"; mkdir -p "$OUT"
OG_CARDS=1 pnpm exec astro dev --port 4399 >"$TMP/dev.log" 2>&1 & PID=$!
# astro 7 keeps its dev server in a child process, so stop whatever listens on the port
trap 'kill $PID 2>/dev/null || true; L=$(lsof -ti :4399 -sTCP:LISTEN 2>/dev/null || true); [ -n "$L" ] && kill $L 2>/dev/null || true' EXIT
# astro 7 refuses a second dev server for the same project: stop `pnpm dev` first.
UP=0
for i in $(seq 1 80); do curl -sf localhost:4399/og-card/home-pt >/dev/null && { UP=1; break; }; sleep 0.5; done
[ "$UP" = 1 ] || { echo "The card server did not start. Is another astro dev server running for this project?" >&2; tail -5 "$TMP/dev.log" >&2; exit 1; }
for id in home-pt home-en features-pt features-en connect-pt connect-en; do
  node "$SHOOT" --url "http://localhost:4399/og-card/$id" --w 1200 --h 630 --no-tiles --wait 900 --out "$TMP/$id.png" --profile "$TMP/chrome"
  magick "$TMP/$id.png" -crop 1200x630+0+0 +repage -quality 88 "$OUT/$id.jpg"
done
ls -la "$OUT"
