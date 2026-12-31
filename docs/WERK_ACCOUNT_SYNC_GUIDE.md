# Werk Account, Vault Sync & Handoff Relay Guide (Web, Desktop, Android & Tizen)

This guide covers wiring the optional **Werk Account / Sync Plane**, **Connection Vault**, **zero-paste QR pairing**, and **`UserHandoffHub` WebSocket relay** into:

- **Part A:** `packages/web` (Web, Desktop, Android WebView, Smart TV)
- **Part B:** `apps/tizen-native` (Rust + Slint + `rusqlite`)

For Apple native (`werk-apple`), see `werk-apple/docs/WERK_ACCOUNT_SYNC_GUIDE.md`.

---

## 1. Shared Control Plane & Invariants

- **Guest Mode stays zero-touch:** Existing `werk-pair-2` E2EE guest pairing and local server storage remain completely untouched. When `getWerkSyncSession()` is `null` (or Tizen has no stored token), **zero** requests are sent to `werk-api`.
- **Single OpenAPI 3.1 contract:** Source of truth is `werk-landing/packages/contract/openapi.json` (13 paths, normalized `type: [T, "null"]`, `additionalProperties: true`, sanitized `operationId`s, explicit `401`/`403`/`404`/`409`/`429` responses).
- **Live endpoints:**
  - API Base: `https://werk-api.late-hat-98f3.workers.dev` (custom domain target: `https://api.werk.club`)
  - Account & Pairing Portal: `https://account.werk.club` (`/pair?c=XXXXX-XXXXX`)
  - Live Contract: `GET /openapi.json`
  - Health: `GET /v1/health`

---

## 2. Part A — `packages/web` (Web, Desktop, Android WebView, Smart TV)

### Already-Wired Files

| File | Purpose |
| --- | --- |
| `packages/web/src/lib/sync/openapi.json` | Copy of normalized OpenAPI 3.1 contract |
| `packages/web/src/lib/sync/client.ts` | Typed client (`werkSyncFetch`, `fetchBootstrap`, `pushVaultSync`, `fetchHandoffTicket`, `listHandoffDevices`, `dispatchHandoffCommand`) with automatic one-shot `401` → `POST /v1/auth/refresh` rotation and `null` session in Guest Mode |
| `packages/web/src/lib/pairing/account-pairing.ts` | Sibling to `werk-pair-2` guest relay (`startAccountPairing`, `pollAccountPairing`) |
| `packages/web/src/lib/sync/handoff-bridge.ts` | `connectHandoffHub()` + `mapHandoffCommand()` routing inbound `UserHandoffHub` WSS commands into existing `sendRemote(...)` |
| `packages/web/src/lib/sync/client.test.ts` | Unit tests covering Guest Mode and `401` token refresh retry |

### Step 1 — Pairing UI (Alongside `werk-pair-2`)

Keep the existing guest pairing screen untouched and add an optional **"Link Werk Account"** action:

```ts
import {
  pollAccountPairing,
  startAccountPairing,
} from '@/lib/pairing/account-pairing';

const started = await startAccountPairing({
  deviceName: 'Living Room TV',
  platform: 'android_tv', // or 'web' | 'windows' | 'linux' | 'android'
});
// Display `started.code` and a QR code for `started.verifyUrl`.

const poll = await pollAccountPairing({
  code: started.code,
  profile: 'tv', // use 'full' on desktop/phone/web
});
if (poll.status === 'approved') {
  // Session & vaultCursor are already persisted by `pollAccountPairing`.
  // Hydrate `poll.bootstrap.items` into local servers/settings.
}
```

### Step 2 — Connection Vault & Settings Sync

Wire `fetchBootstrap` / `pushVaultSync` into:
- `packages/web/src/lib/jellyfin/servers.ts` & `credentials.ts`:
  - On bootstrap/sync, project `entityType === 'source'` records (with `deletedAt === null`) into local server entries (`aiostreams-web-servers` / `jellyfin_credentials`).
  - When a user adds, edits, or removes a source **while signed in**, push a mutation via `pushVaultSync(session.vaultCursor, [{ entityType: 'source', entityId, baseRevision, op: 'upsert' | 'delete', payload, updatedAt }])` and persist the returned `newCursor`.
  - If `conflicts.length > 0`, adopt `conflict.serverItem` (or show a conflict banner) instead of overwriting.
- `packages/web/src/lib/settings/store.ts`:
  - Optionally sync non-device-local preferences as `entityType: 'pref'`.
- **Resilience:** On `5xx` or network failure, keep local server entries and `vaultCursor` untouched.

### Step 3 — `UserHandoffHub` WSS & Remote Control

1. **Inbound commands (receiver):** Call `connectHandoffHub()` once a Werk Account session is active (e.g. in the root authenticated layout):
   ```ts
   import { connectHandoffHub } from '@/lib/sync/handoff-bridge';

   const conn = await connectHandoffHub();
   // On playback state changes:
   conn?.sendHeartbeat(nowPlayingTitle); // omit arg to preserve server title; pass null to clear
   // On unmount / sign-out:
   conn?.close();
   ```
   Because `handoff-bridge.ts` calls `sendRemote(...)` from `src/lib/remote/commands.ts`, all existing `useRemoteHandler` cold-start buffering works automatically.
2. **Outbound commands (controller):** Extend `useRemoteControl()` in `packages/web/src/lib/remote/control.ts` when `getWerkSyncSession()` is non-null:
   - List targets via `listHandoffDevices()` (`GET /v1/handoff/devices`).
   - Dispatch `PlayNow`, `QueueNext`, `RemoteTransport`, or `PullHere` via `dispatchHandoffCommand(...)` with a unique `commandId` and monotonic `epoch`.
   - Surface `fallback: 'queued_for_open'` gracefully when a TV is closed/offline.

### Keeping `packages/web` Contract Up to Date

```sh
cp ../werk-landing/packages/contract/openapi.json packages/web/src/lib/sync/openapi.json
cd packages/web && pnpm exec tsx --test src/lib/sync/client.test.ts "src/lib/pairing/*.test.ts"
```

---

## 3. Part B — `apps/tizen-native` (Rust + Slint + `rusqlite`)

### Already-Wired Files

| File | Purpose |
| --- | --- |
| `apps/tizen-native/api/sync-openapi.json` | Copy of normalized OpenAPI 3.1 contract |
| `apps/tizen-native/api/sync-rust.ts` | Rust codegen handling `type: "integer"`, OpenAPI 3.1 `type: [T, "null"]` → `Option<T>`, and all 13 Werk Sync routes |
| `apps/tizen-native/crates/werk-api/src/sync_generated.rs` | Generated **28 Rust types and 13 typed calls** |
| `apps/tizen-native/crates/werk-api/src/lib.rs` | Exposed under `pub mod sync` (`werk_api::sync::*`) |

### Regenerating the Rust Client

```sh
cp ../../werk-landing/packages/contract/openapi.json apps/tizen-native/api/sync-openapi.json
cd apps/tizen-native && npx tsx api/sync-rust.ts && cargo test -p werk-api
```

### Step 1 — Persist Session & Cursor in `rusqlite`

Store these keys in the existing `kv_settings` table (never crash or wipe local data on `5xx`/offline):

- `werk.sync.access_token`
- `werk.sync.refresh_token`
- `werk.sync.device_id`
- `werk.sync.vault_cursor` (integer string, default `"0"`)
- `werk.sync.api_url` (default `"https://werk-api.late-hat-98f3.workers.dev"`)

On any HTTP `401` from an authenticated route, call `werk_api::sync::refresh_token(&AuthRefreshRequest { refresh_token })`, persist the rotated pair atomically, and retry the request once. If refresh also returns `401`, clear the session keys and return to Guest Mode.

### Step 2 — TV QR Pairing Flow

1. Call `werk_api::sync::start_pairing(&StartPairingRequest { mode: "account_link".into(), device_name, platform: "tizen".into() })`.
2. Render `code` and a QR code for `verify_url` in the Slint pairing screen.
3. Poll `werk_api::sync::poll_pairing(&code)` every 3 seconds until `status == "approved"`.
4. Save `device_id`, `access_token`, and `refresh_token` in `kv_settings`.
5. Call `werk_api::sync::get_bootstrap(&GetBootstrapQuery { profile: Some("tv".into()) })` — the `"tv"` profile excludes heavy `collection` items to keep TV hydration fast.

### Step 3 — `UserHandoffHub` WSS in `remote.rs`

In `crates/werk-app/src/remote.rs` (and shared message types in `crates/werk-core/src/remote.rs`):

1. When paired (`werk.sync.access_token` is present), call `werk_api::sync::create_ticket()`.
2. Connect WebSocket to the returned single-use `ws_url`. Always call `create_ticket()` again before every reconnect (tickets expire in 60s and carry a single-use `jti`).
3. Send `{ "type": "heartbeat", "nowPlayingTitle": ... }` every 25–30 seconds.
4. Parse inbound `{ "type": "command", "command": { "_tag": ... } }` frames and route:
   - `PlayNow`: start playback at `media.positionMs` with `media.sourceId` / `media.itemId`.
   - `QueueNext`: enqueue onto the playback queue.
   - `RemoteTransport`: handle `play`, `pause`, `seek`, `volume`, `subtitles`, `audio`, `back`.

---

## 4. Verification Checklist

```sh
# Web sync & guest pairing unit tests
cd packages/web && pnpm exec tsx --test src/lib/sync/client.test.ts "src/lib/pairing/*.test.ts"

# Tizen native Rust API contract & tests
cd apps/tizen-native && cargo test -p werk-api
```

**Manual E2E matrix:**
1. Guest Mode on Web and Tizen: verify zero requests hit `werk-api` and `werk-pair-2` guest pairing still succeeds.
2. Link TV via `https://account.werk.club/pair?c=...` → verify `profile=tv` bootstrap populates sources without wiping local state.
3. Edit a source on `account.werk.club` → confirm `vault_cursor` advances on Web and Tizen.
4. Dispatch `PlayNow` from Phone/Web to Tizen and Apple TV (both live and offline → `queued_for_open` flushed on reconnect).
5. Revoke a device in `account.werk.club` → confirm WebSocket closes (`4001`) and refresh returns `401`.
