#!/usr/bin/env bash
# Puts the landing site live on Fastly (the werk-site Compute service), from this machine.
# Builds with the real domain, runs the SEO checks, then asks before it publishes.
#   fastly auth login                                   # once
#   SITE_URL=https://your-domain scripts/werk/deploy-site.sh            # the site's files
#   SITE_URL=https://your-domain scripts/werk/deploy-site.sh --service  # also fastly/src, when it changed
source "$(dirname "$0")/lib.sh"
need fastly
cd "$repo"

SITE_URL="${SITE_URL:-}"
case "$SITE_URL" in
  ""|*werk.example*) echo "Set SITE_URL to the real address of the site (for example SITE_URL=https://werk.club). Not deployed." >&2; exit 1 ;;
  https://*) ;;
  *) echo "SITE_URL must start with https://. Not deployed." >&2; exit 1 ;;
esac
export SITE_URL

site="$repo/packages/landing"
pnpm -F @aiostreams/landing exec astro check
pnpm -F @aiostreams/landing build
node "$site/scripts/check-seo.mjs" --strict
(cd "$site/fastly" && npm test --silent)

read -r -p "Publish $(git rev-parse --short HEAD) on $(git branch --show-current) to $SITE_URL on Fastly? [y/N] " answer
[ "$answer" = y ] || { echo "Not deployed."; exit 0; }

cd "$site/fastly"
npm ci --workspaces=false
FASTLY_API_TOKEN=$(fastly auth token)
export FASTLY_API_TOKEN
npm run fastly:publish
if [ "${1:-}" = --service ]; then npm run fastly:deploy; fi
