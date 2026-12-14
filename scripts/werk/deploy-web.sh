#!/usr/bin/env bash
# Puts the web app live on Cloudflare (the werk-web Worker), from this machine.
# Runs the checks first, then asks before it deploys.
#   wrangler login            # once
#   scripts/werk/deploy-web.sh
source "$(dirname "$0")/lib.sh"
cd "$repo"
"$repo/scripts/werk/check.sh"
read -r -p "Deploy $(git rev-parse --short HEAD) on $(git branch --show-current) to Cloudflare? [y/N] " answer
[ "$answer" = y ] || { echo "Not deployed."; exit 0; }
pnpm dlx wrangler@4 deploy -c wrangler.werk.jsonc
