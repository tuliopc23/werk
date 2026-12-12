# Werk on Fastly

Serves `packages/web/dist-standalone` from a Fastly Compute service (KV store `werk-static`).
Not part of the pnpm workspace.

```bash
pnpm -F @aiostreams/web build:standalone
cd packages/fastly && npm ci --workspaces=false
FASTLY_API_TOKEN=$(fastly auth token) npm run fastly:publish   # upload files
npm run fastly:deploy                                          # only if src/ changed
```
