#!/usr/bin/env bash
# Puts the web app live on Fastly (the werk-web Compute service), from this
# machine. Runs the checks first, then asks before it publishes.
#   fastly auth login         # once
#   scripts/werk/deploy-web.sh            # the app's files
#   scripts/werk/deploy-web.sh --service  # also packages/fastly/src, when it changed
source "$(dirname "$0")/lib.sh"
need fastly
cd "$repo"
"$repo/scripts/werk/check.sh"
read -r -p "Publish $(git rev-parse --short HEAD) on $(git branch --show-current) to Fastly? [y/N] " answer
[ "$answer" = y ] || { echo "Not deployed."; exit 0; }
cd packages/fastly
npm ci --workspaces=false
FASTLY_API_TOKEN=$(fastly auth token)
export FASTLY_API_TOKEN
npm run fastly:publish
if [ "${1:-}" = --service ]; then npm run fastly:deploy; fi
