#!/usr/bin/env bash
# The checks the web app must pass before any build is shipped:
# lint, typecheck, tests, the build, and no oklch()/color-mix() in the CSS
# (TVs before 2025 can't parse them). What CI used to run, now run locally.
#   scripts/werk/check.sh
source "$(dirname "$0")/lib.sh"
cd "$repo"
# The web app reads its types from the core's build.
pnpm -F @aiostreams/core build
pnpm -F @aiostreams/web lint
pnpm -F @aiostreams/web typecheck
pnpm -F @aiostreams/web test
PAGE_ICONS=true pnpm -F @aiostreams/web build:standalone
if grep -rEl 'oklch\(|color-mix\(' packages/web/dist-standalone/static/css; then
  echo "oklch() or color-mix() left in the CSS" >&2
  exit 1
fi
echo "All checks passed."
