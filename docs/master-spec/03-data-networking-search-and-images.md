# 03 — Data Layer, Networking, Federated Search, Images & E2E Sync

> **Goal:** Define the canonical local database schemas (`SQLiteData` on Apple, Room/SQLite on Android, SQLite WAL on Server), `<15ms` diacritic-folded FTS5 federated search, Canonical Cross-ID Graph, HTTP/3 networking, image pipelines (`Nuke 14`, `Coil 3`, `/Werk/Media/Image`), and zero-knowledge QR Pairing + E2E Sync.

---

## 1. Local Database Architecture (WAL Mode Across All Platforms)

Every native client runs a single local SQLite database in **WAL mode** (`PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA temp_store = MEMORY;`):
- **Build B (Apple):** `pointfreeco/sqlite-data` (`1.13.0+`, MIT, built on GRDB) using `@Table` value types, `@FetchAll` / `@FetchOne` reactive SwiftUI queries, and `SyncEngine` for CloudKit sync of user-owned tables.
- **Build C (Android/TV):** `androidx.room` (Room 2.7+ / SQLite bundled driver) with Flow-backed DAOs and FTS5 virtual tables.
- **Build A (Server/Core):** `better-sqlite3` (`packages/core/src/iptv/iptv-store.ts`) + client-side `TieredStore` (RAM + IndexedDB).

### Core Relational Schema (Shared Logical Contract)

| Table | Synced via CloudKit / E2E? | Purpose & Key Columns |
| :--- | :--- | :--- |
| `sources` | **Yes (encrypted creds)** | Connected servers/playlists: `id`, `kind` (`jellyfin` \| `stremio` \| `xtream` \| `m3u` \| `hdhr`), `name`, `base_url`, `max_connections`, `priority`, `enabled`, `etag`, `last_sync_at` |
| `canonical_titles` | **No (rebuilt locally)** | Unified VOD entity: `canonical_id` (PK), `media_type` (`movie` \| `series`), `title`, `original_title`, `year`, `imdb_id`, `tmdb_id`, `tvdb_id`, `anilist_id`, `mal_id`, `poster_url`, `backdrop_url`, `thumbhash`, `runtime_ms` |
| `title_sources` | **No** | Maps a `canonical_id` to 1..N upstream source items (`source_id`, `external_id`, `quality_rank`, `stream_meta_json`) |
| `channels` | **No** | Live channels (40k+ scale): `id` (PK), `source_id`, `provider_channel_id`, `tvg_id`, `raw_name`, `clean_name`, `normalized_name`, `group_name`, `channel_number`, `logo_url`, `logo_backing`, `catchup_type`, `catchup_days`, `catchup_source`, `is_sporty`, `content_hash` |
| `logical_channels` | **Yes** | Unified channel grouping across providers: `logical_id`, `display_name`, `channel_number`, `ranked_channel_ids_json`, `is_favourite` |
| `curation_overlay` | **Yes** | Persistent user edits surviving playlist refreshes: `target_key` (`channel:<hash>` \| `group:<name>`), `hidden`, `custom_name`, `custom_number`, `custom_logo_url`, `pin_locked`, `epg_override_tvg_id`, `epg_offset_minutes` |
| `epg_programmes` | **No** | Rolling EPG window: `id`, `tvg_id`, `start_utc_ms`, `end_utc_ms`, `title`, `subtitle`, `overview`, `category`, `icon_url`, `season`, `episode`, `catchup_available` — indexed on `(tvg_id, start_utc_ms, end_utc_ms)` |
| `watch_state` | **Yes** | Unified resume & watched state: `canonical_id`, `season`, `episode`, `position_ms`, `duration_ms`, `completed`, `updated_at`, `synced_trackers_json` |
| `stream_health` | **No (device-local)** | Per-stream failover telemetry: `stream_key`, `ewma_ttff_ms`, `stall_count_24h`, `hard_fail_count_24h`, `cooldown_until_ms`, `last_success_at` |
| `profiles` | **Yes** | Multi-profile state: `id`, `name`, `avatar_color`, `pin_hash`, `is_kids`, `spoiler_mode`, `preferred_audio_langs`, `preferred_sub_langs` |

### Apple `SQLiteData` Example (`WerkStorage`)
```swift
import SQLiteData

@Table("logical_channels")
public struct LogicalChannel: Identifiable, Sendable, Equatable {
    public let id: String
    public var displayName: String
    public var channelNumber: String?
    public var rankedChannelIDsJSON: String
    public var isFavourite: Bool = false
}
```
- **Sync Boundary:** Only lightweight user-state tables (`sources`, `logical_channels`, `curation_overlay`, `watch_state`, `profiles`, `sports_preferences`, `custom_home_rows`) register with `SQLiteData` `SyncEngine` (CloudKit) or cross-platform E2E sync. High-volume ingested catalogs (`channels`, `epg_programmes`, `canonical_titles`) stay strictly local to avoid CloudKit quota exhaustion.

---

## 2. Canonical Cross-ID Graph

Every VOD item, anime series, or sports event resolves into a **Canonical Cross-ID Graph** (`canonical_id`):
- **Priority Anchor:** `imdb_id` (`tt...`) → `tmdb_id` (`tmdb:movie:123` / `tmdb:tv:456`) → `tvdb_id` → `anilist_id` / `mal_id` → `espn_id` (`sport/league/eventId`).
- **Resolution Sources:**
  1. Embedded `ProviderIds` from Jellyfin (`Imdb`, `Tmdb`, `Tvdb`) and Stremio/AIOMetadata (`imdb_id`, `tmdb_id`).
  2. Offline-cached anime ID mapping table (`Fribb/anime-lists` JSON imported periodically) mapping `anilist_id ↔ mal_id ↔ tvdb_id ↔ imdb_id` for zero-latency AniSkip + AniList + Jellyfin bridging.
- **Capabilities Unlocked:**
  - Collapses duplicate VOD entries from Jellyfin + AIOStreams/Stremio + Xtream VOD into **one Canonical Title Page** with ranked source chips.
  - Feeds `imdb_id` / `mal_id` directly to Media Segments (IntroDB, TheIntroDB, AniSkip) and Multi-Tracker Sync (Simkl, Refract, MDBList, Trakt, AniList).

---

## 3. Instant Federated Search (`<15ms` Local FTS5 + Parallel Remote)

### Local FTS5 Index (All Platforms)
Create virtual FTS5 tables (`search_index_fts`) with **diacritic folding** for PT-BR, ES, and FR accents (e.g., searching `"Sao Paulo"` matches `"São Paulo"`, `"acao"` matches `"Ação"`):
```sql
CREATE VIRTUAL TABLE search_index_fts USING fts5(
  entity_type,      -- 'movie' | 'series' | 'channel' | 'programme' | 'person' | 'team'
  entity_id UNINDEXED,
  title,
  alt_titles,
  subtitle,
  tokenize = 'unicode61 remove_diacritics 2'
);
```
- **Typo Tolerance:** Secondary `trigram` FTS5 table (or prefix `*` + Levenshtein re-rank over top 50 candidates) ensures 1–2 character typos resolve in `<15ms` on 100k+ indexed rows.
- **Instant Local Pass (`0ms` debounce):** Keystroke immediately queries `search_index_fts` and renders local Movies, Series, Live Channels, Current EPG Programmes, and Followed Teams.
- **Debounced Remote Fan-Out (`250ms` debounce):** In parallel, fans out abortable requests to TMDB / AIOMetadata, connected Jellyfin `/Items?SearchTerm=...`, and Stremio catalog addons supporting `search` extra. Results deduplicate into the live list via the Canonical Cross-ID Graph without shifting focus.

---

## 4. Networking Layer (OS 27 Structured Concurrency, Android `HttpEngine` & Connection Hygiene)

- **Build B (Apple — OS 27 with fallback to OS 26):**
  - **HTTP/3 REST & Streaming:** `URLSession` with `assumesHTTP3Capable = true`, `waitsForConnectivity = true`, shared `URLCache`, and `URLSession.bytes(for:)` (`AsyncBytes`) feeding Swift 6.4 `Span`/`InlineArray` zero-copy M3U/XMLTV parsers.
  - **Structured Concurrency Sockets (`NetworkConnection` — `Network` framework, OS 26/27):** Replace legacy callback-based `NWConnection` with Swift structured concurrency `NetworkConnection(to: endpoint) { WebSocket { TLS() } }` for Jellyfin `SessionSocket`, SyncPlay rooms, HDHomeRun UDP/mDNS LAN discovery, and fast IPTV TCP/TLS pre-connect probing.
  - **Connection Hygiene:** Per-provider `HostConnectionLimiter` actor enforcing `max_connections` (with Swift 6.4 `async` cleanup in `defer` guaranteeing zero leaked IPTV slots).
- **Build C (Android 17 / API 37 with fallback to API 36 / minSdk 24):**
  - **Native Platform HTTP/3 (`android.net.http.HttpEngine`):** Use Android's built-in Cronet-backed `HttpEngine` on Android 14+ (S SDK Extension 7+, including `coil-network-httpengine` in **Coil 3.7.0**) for native HTTP/3 QUIC, 0-RTT connection reuse, and lower APK size.
  - **Fallback Transport (`OkHttp 5.5.0+`):** Transparent fallback on older API 24–33 devices or custom proxy configurations, sharing one `HostConnectionLimiter` semaphore per IPTV source and structured coroutine cancellation.
- **Security (All Platforms):** TLS 1.2+ enforced for API/sync endpoints; opt-in cleartext HTTP allowed **strictly** for LAN Jellyfin/HDHomeRun/IPTV streams (scoped via Android `network_security_config.xml` and Apple `NSAllowsLocalNetworking`).

---

## 5. Image Pipelines, ThumbHash & IPTV Logo Normalization

| Surface | Pipeline | Memory & Disk Budgets | Placeholders & Logo Rules |
| :--- | :--- | :--- | :--- |
| **Build A (Web/TV)** | `/Werk/Media/Image` (Sharp WebP/AVIF) + `CachedImage` | `data-perf='lite'`: max 4 concurrent decodes, LRU cap 32 MB | `X-Werk-ThumbHash` inline canvas decode; dark-logo backing plate or Diatype 700 3-letter monogram |
| **Build B (Apple)** | **`Nuke 14.0.0`** (`Nuke` + `NukeUI` `LazyImage` / `ImageLoader`) | RAM: 15% physical (cap 128 MB tvOS / 256 MB macOS); Disk `DataCache`: 500 MB; `NUKE_DIAGNOSTICS_LOG=1` in Debug | Downsample to exact view pixel size via `ImageProcessors.Resize`; ThumbHash decoded synchronously on main-safe fast path; custom `WerkLogoLuminanceProcessor` |
| **Build C (Android/TV)** | **`Coil 3.7.0`** (`coil-compose`, `coil-network-okhttp`, `coil-svg`) | RAM: 15% heap (cap 64 MB low-RAM Android TV); Disk: 250 MB; `Precision.INEXACT` on scrolling grids | Exact target `Size` downsampling; ThumbHash `Painter`; custom `WerkLogoLuminanceTransformation` |

**IPTV Logo Normalization Contract (Shared Across All 3 Builds):**
1. Inspect alpha-weighted relative luminance $L$ of decoded logo bitmap.
2. On Dark Canvas (`#141413`): if $L < 0.18$, render logo inside a subtle Braun Chalk (`#f2f0ea`, 92% opacity) `8px`-padded rounded badge so dark logos stay crisp.
3. On Light Canvas (`#f2f0ea`): if $L > 0.82$, render inside a Matte Carbon (`#141413`) badge.
4. On load failure/timeout (`3s`): render a deterministic **ABC Diatype 700 3-letter monogram** (e.g., `ESP`, `SKY`, `SPV`) on `#242422` surface with `#34332f` hairline border.

---

## 6. Zero-Knowledge QR Phone-to-TV Pairing & Cross-Platform E2E Sync

Reuses and standardizes the audited `packages/web/src/lib/pairing/` + Cloudflare Durable Object `werk-pair` relay (`wrangler.pair.jsonc`):

1. **QR Phone-to-TV Pairing Flow (Identical across Web, Tizen/webOS, Apple TV, Android TV):**
   - TV generates a random 10-character Crockford Base32 pairing code `C` and opens a short-lived slot on `werk-pair` relay (5-minute TTL, single-read burn-after-delivery).
   - TV displays QR code (`https://<webUrl>/#/pair?code=C`) + large `ABC Diatype Mono` code.
   - User scans with phone (or opens Werk iOS/Android app → Pair Device), verifies the exact code matches the TV, and selects which credentials/sources/settings to transfer.
   - Phone derives a 256-bit key via **PBKDF2-HMAC-SHA256** (or HKDF) from `C` + random salt, encrypts the JSON payload with **AES-256-GCM**, and POSTs ciphertext to `werk-pair`.
   - TV polls, decrypts locally, prompts **"Sign in as `<NAME>` on `<HOST>`?"** (`Confirm` / `Not me`), and saves credentials into Keychain (Apple) / EncryptedSharedPreferences-Keystore (Android). The relay never sees plaintext codes, tokens, or URLs.
2. **Cross-Platform E2E Sync Blob:**
   - **Apple-to-Apple:** Automatic via `SQLiteData` `SyncEngine` (private iCloud CloudKit database).
   - **Cross-Platform (Apple ↔ Android ↔ Web/TV):** Optional user-enabled **Werk Encrypted Sync**: serializes synced tables (`sources`, `logical_channels`, `curation_overlay`, `watch_state`, `profiles`, `sports_preferences`) into a deterministic CRDT/last-write-wins JSON snapshot, compresses with `zstd`/`gzip`, encrypts client-side with a user Recovery Key (AES-256-GCM), and stores the opaque blob on the user's own AIOStreams/Werk sync endpoint or Cloudflare KV slot.
