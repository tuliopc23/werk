# 02 — `werk-aiostreams` (`werk-polish`) Fork Upgrade Plan

> **Goal:** Provide a concrete, file-and-line-grounded P0/P1 upgrade plan for **Build A (`tuliopc23/werk-aiostreams`, branch `werk-polish`)** so Web, LG webOS, Samsung Tizen (including 2020 `dist-legacy`), and Alt Desktop achieve production resilience without breaking clean upstream AIOStreams merges.

---

## 1. Upgrade 1 (P0): Staged Failover State Machine + Per-Stream Health Scoring

### Current Audited State
- `packages/web/src/features/live-tv/failover.ts:9`: `export const STALL_MS = 15_000;` — `FeedFailover` uses a single flat 15s timer before rotating feeds (`play()` → `fail()` → `nextFeed()`).
- `packages/web/src/lib/playback/stall-watch.ts:2-11`: `STALL_MS = 15_000`, `START_MS = 30_000`, `UNMEASURED_STALL_MS = 45_000`, `MAX_STALL_MS = 90_000`.
- `packages/web/src/lib/playback/failover.ts:103-173`: `useFailover()` treats all stalls identically, waits 15s even on hard HTTP `403`/`404`/`5xx`, and does not hold the last decoded video frame during silent reconnect.
- `packages/web/src/lib/storage.ts`: Plain `localStorage` only; no tiered store or persisted stream health telemetry.

### Target Specification
1. **Introduce `TieredStore` (`packages/web/src/lib/store/tiered-store.ts`):**
   - **L1 (RAM `Map`):** Synchronous reads for hot state (stream health scores, active lineup, EPG window).
   - **L2 (IndexedDB `werk-tiered-v1`):** Asynchronous persistence for larger datasets (stream health history, EPG cache, recent channels, curation overlay) with automatic fallback to L1-only on restricted Smart TV WebViews where IDB quota fails.
   - **L3 (`localStorage`):** Small synchronous boot preferences (`werk-theme`, `lastGroup`, `lastView`).
2. **Staged Failover State Machine (`packages/web/src/features/live-tv/failover.ts` & `packages/web/src/lib/playback/failover.ts`):**
   - **Stage 0 — Instant Failover (`0 ms`):** Triggered immediately on terminal HTTP status (`401`, `403`, `404`, `410`, `429`, `500–599`), manifest parse error, codec unsupported, or unexpected EOF. Skips reconnect and rotates immediately to the next ranked backup in `feedGroup(id)` / `nextVersions()`.
   - **Stage 1 — Silent In-Place Reconnect (`3,000 ms` live / `5,000 ms` VOD):** On buffer underrun/stall where `loadedMs()` stops advancing, initiate an in-place reconnect **while holding the last decoded video frame** (no black flash, subtle amber `#d99b26` corner dot).
   - **Stage 2 — Automatic Backup Rotation (`6,000 ms` live / `10,000 ms` VOD total stall):** If Stage 1 does not resume frames within the window, rotate automatically via `setLineup()` / `feedGroup(id)` to the next healthy backup stream, showing a non-intrusive toast (`Switched to backup feed: <name>`).
   - **Stage 3 — Terminal Plain-Language Diagnostics:** If all backups exhaust, present actionable diagnostic reason (e.g., *"Provider connection limit reached (HTTP 403)"*, *"Stream offline (HTTP 404)"*, *"Network timeout"*) + Retry / Switch Feed buttons.
3. **Per-Stream Health Scoring in `TieredStore`:**
   - Record rolling EWMA per `channelId|sourceId`: `ttffMs`, `stallCount24h`, `hardFailCount24h`, `lastSuccessAt`, `cooldownUntil`.
   - Streams with a hard fail enter a 5-minute soft cooldown (demoted below healthy backups in `arrangeLineup()` and `matchChannels()` ordering).
   - Update unit tests in `packages/web/src/features/live-tv/failover.test.ts` and `packages/web/src/lib/playback/stall-watch.test.ts`.

---

## 2. Upgrade 2 (P0): Streaming M3U/XMLTV Ingestion & SQLite WAL Channel Store

### Current Audited State
- `packages/server/src/routes/jellyfin/sports.ts:130`: `listChannels(engine, scope, { startIndex: 0, limit: 5000 })` loads up to 5,000 channels per request.
- `packages/core/src/jellyfin/livetv.ts:320,337`: `SEARCHED = 5_000` forces full linear scan on every channel search; `lineups` (`2_000` cap) and `placements` (`200_000` cap) live in process RAM (`Cache.getInstance(..., 'memory')`) with `MAX_PAGES = 40`.
- Large IPTV playlists (40,000+ live channels, 100,000+ VOD items, 200 MB `.xml.gz` EPGs) cause heap spikes, truncated lineups, and slow Sports matching.

### Target Specification
1. **New Module `packages/core/src/iptv/`:**
   - `m3u-stream-parser.ts`: Streaming line-by-line M3U/M3U8 parser (`ReadableStream` / `readline`) supporting `#EXTINF`, `#EXTGRP`, `#KODIPROP`, `#EXTVLCOPT`, and `catchup*` attributes with constant O(1) memory overhead.
   - `xmltv-stream-parser.ts`: Streaming SAX parser (`sax` / `saxes`) piped through `zlib.createGunzip()` / XZ stream decoder, emitting `<channel>` and `<programme>` records in batches of 1,000 directly into SQLite transactions.
   - `iptv-store.ts`: SQLite (`better-sqlite3`, `PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;`) tables: `iptv_channels`, `iptv_programmes`, `iptv_ingest_hashes`, and `iptv_channels_fts` (FTS5 with `unicode61 remove_diacritics 2`).
   - **Content-Hash Delta Ingestion:** Compute SHA-256 per channel/programme batch; skip unchanged rows on refresh so 40k+ channels and 100k+ VOD items update in `<2s` with `<64 MB` peak RSS.
2. **Refactor `packages/core/src/jellyfin/livetv.ts` & `packages/server/src/routes/jellyfin/sports.ts`:**
   - Replace `limit: 5000` and in-memory `lineups`/`placements` with indexed SQLite queries (`LIMIT/OFFSET`, FTS5 `MATCH` for `searchChannels()`, indexed `sporty = 1` flag + time-window SQL query for `/Werk/Sports/Matches/.../Streams`).
   - Preserve exact Jellyfin DTO output (`buildChannelItem`, `buildProgramItem`) so all existing clients remain 100% compatible.

---

## 3. Upgrade 3 (P0): Resilient Sports Adapter

### Current Audited State
- `packages/core/src/sports/espn.ts:34-35`: Hardcodes `SITE = 'https://site.api.espn.com/apis/site/v2/sports'` and `WEB = 'https://site.web.api.espn.com/apis/v2/sports'` without fallback.
- `packages/server/src/routes/jellyfin/sports.ts:18-24`: Uses bare `fetch(url, { signal: AbortSignal.timeout(8000) })` with no custom UA and no proxy support.
- `packages/core/src/sports/fetcher.ts`: In-memory 300-entry map returns cached value on error but does not propagate `stale: true` or `fetchedAt` metadata.

### Target Specification
1. **Automatic Host Fallback (`packages/core/src/sports/espn.ts` & `fetcher.ts`):**
   - On `403`, `429`, `5xx`, or timeout from `site.api.espn.com`, automatically retry equivalent path against `site.web.api.espn.com` (and vice versa) with exponential jitter backoff (`300ms`, `900ms`).
2. **Clean Non-Browser Headers & Optional Outbound Proxy:**
   - Send clean non-browser `User-Agent: WerkSports/1.0 (+https://werk.club)` and `Accept: application/json` (no spoofed Chrome headers).
   - Support optional `WERK_SPORTS_PROXY_URL` env var (validated in `packages/core/src/config/schema/`) using Node `undici` `ProxyAgent` per provider.
3. **Split Cache TTLs + Stale-While-Error Envelope:**
   - Live scores / match events: `20s` TTL (max stale `10m`).
   - Match lineups / boxscore: `60s` TTL (max stale `30m`).
   - Standings / teams / catalog: `900s`–`86,400s` TTL (max stale `24h`).
   - Return `X-Werk-Cache-Status: HIT | MISS | STALE` header and optional `stale?: boolean` + `updatedAt?: string` fields on `/Werk/Sports/Hub` and `/Werk/Sports/Matches/...` responses so `packages/web/src/features/sports/` displays a subtle amber `Updated 4m ago` badge when upstream ESPN is degraded.

---

## 4. Upgrade 4 (P1): Universal Media Image Proxy + ThumbHash + Logo Normalization

### Current Audited State
- `packages/server/src/routes/jellyfin/images.ts`: Only rewrites widths for TMDB/TVDB/Metahub/AIOMetadata and redirects (`302`) or raw-pipes (`relay()`). Arbitrary IPTV channel logos (often 2000×2000 PNGs, dark-on-dark transparent logos, or broken HTTP links) are sent raw to TVs, causing OOM crashes on Tizen/webOS.

### Target Specification
1. **New Route `GET /Werk/Media/Image` (`packages/server/src/routes/jellyfin/media-image.ts`):**
   - Query params: `url` (HMAC-signed token using server secret to prevent open-proxy SSRF), `w` (clamped to canonical breakpoints: `96`, `185`, `342`, `500`, `780`, `1280`), `fmt` (`avif` | `webp` | `jpeg`, negotiated via `Accept` header, forcing `webp`/`jpeg` for `dist-legacy` TVs), `kind` (`poster` | `backdrop` | `logo` | `epg`).
   - Uses `sharp` (disk-backed LRU cache with ETag + `Cache-Control: public, max-age=604800, immutable`).
   - **ThumbHash Generation:** Returns `X-Werk-ThumbHash: <base64>` header (25-byte ThumbHash) and stores it alongside image metadata in SQLite so clients render instant blur placeholders with zero layout shift.
   - **IPTV Logo Luminance Normalization (`kind=logo`):** Samples alpha-weighted average luminance; if a transparent logo has `< 0.18` relative luminance (invisible on Matte Carbon `#141413`), sets `X-Werk-Logo-Backing: light` (or composites a subtle `#f2f0ea` pill backing plate on legacy TVs). If upstream fails or times out (`3s`), returns `404` so the client deterministically renders a **Diatype 700 3-letter Swiss monogram** tile.
2. **Client Bounded Decode Pool (`packages/web/src/components/cached-image.tsx`):**
   - Under `html[data-perf='lite']` / `constrained`, enforce max `4` concurrent image decodes (`img.decode()` queue) and revoke offscreen object URLs to keep Smart TV RAM flat.

---

## 5. Upgrade 5 (P1): Virtualized 2D EPG Grid & TV Remote Ergonomics

### Current Audited State
- `packages/web/src/app/live-tv/page.tsx` and `_components/guide.tsx` render the guide and list with `useRowSchedules()` batching, but large lineups and 10-foot remote workflows need locked 60fps windowing and richer player remote shortcuts.

### Target Specification
1. **Windowed 2D EPG Grid (`packages/web/src/app/live-tv/_components/guide.tsx`):**
   - Virtualize **both** rows (channels: viewport + 3 overscan rows) and columns (time slots: visible 3-hour window + 1-hour overscan) using absolute CSS transforms (`translate3d`) with zero layout thrash.
   - Lock 60fps scrolling on Tizen/webOS under `data-perf='lite'` by disabling smooth-scroll polyfills and hover repaints during rapid D-pad repeat.
2. **TV Remote & Keyboard Ergonomics (`packages/web/src/lib/input/` & `packages/web/src/features/player/`):**
   - Wire `Channel Up/Down` (`live.prevChannel` / `live.nextChannel`) directly inside fullscreen player via `useLineup()`.
   - Wire `Last Channel` (`Shift+L` / remote `PRE-CH`) to instant 1-tap toggle between current and prior channel.
   - Wire `Info` key (`I` / remote `INFO`) inside fullscreen player to open the **In-Player Match Sheet Drawer** (if active channel is part of a sports match group) or **Now/Next + Telemetry HUD**.
   - Wire `Long-Press OK` (`>= 450ms`) on any channel/card to open the contextual action sheet.
   - Persist `PageStack` focus selector + scroll offset per route so `Back` from Player or Detail restores exact cursor position.

---

## 6. Verification Gate for Build A
Every Build A change MUST pass:
```sh
pnpm build
pnpm test
scripts/werk/check.sh
```
Confirming: TypeScript clean, ESLint clean, Vitest + `tsx --test` green, `dist-standalone` and `dist-legacy` built, and zero `oklch()` / `color-mix()` in shipped CSS.
