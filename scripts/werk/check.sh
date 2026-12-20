#!/usr/bin/env bash
# The checks the web app must pass before any build is shipped:
# lint, typecheck, tests, both builds, and no oklch()/color-mix() in the CSS
# (2020 TVs can't parse them). What CI used to run, now run locally.
#   scripts/werk/check.sh
source "$(dirname "$0")/lib.sh"
cd "$repo"
pnpm -F @aiostreams/web lint
pnpm -F @aiostreams/web typecheck
pnpm -F @aiostreams/web test
pnpm -F @aiostreams/web build:legacy
PAGE_ICONS=true pnpm -F @aiostreams/web build:standalone
for dir in packages/web/dist-standalone packages/web/dist-legacy; do
  if grep -rEl 'oklch\(|color-mix\(' "$dir/static/css"; then
    echo "oklch() or color-mix() left in $dir's CSS" >&2
    exit 1
  fi
done
node scripts/werk/guard-legacy.mjs
echo "All checks passed."
