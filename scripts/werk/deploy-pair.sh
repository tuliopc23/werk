#!/usr/bin/env bash
# Puts the phone-setup relay live on Cloudflare (the werk-pair Worker with its
# Durable Object), from this machine. Runs the pairing tests, then asks first.
#   wrangler login              # once
#   scripts/werk/deploy-pair.sh
# Put the address it prints in werk.json as "pairRelay", then build and deploy
# the web app so the screens and phones use it.
source "$(dirname "$0")/lib.sh"
cd "$repo/packages/web"
node_modules/.bin/tsx --test src/lib/pairing/*.test.ts
cd "$repo"
read -r -p "Deploy the werk-pair relay from $(git rev-parse --short HEAD) to Cloudflare? [y/N] " answer
[ "$answer" = y ] || { echo "Not deployed."; exit 0; }
pnpm dlx wrangler@4 deploy -c wrangler.pair.jsonc
