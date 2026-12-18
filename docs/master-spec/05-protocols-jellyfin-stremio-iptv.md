# 05 — Protocols: Jellyfin 10.11+, Stremio/AIOStreams, IPTV/EPG & Multi-Tracker Sync

> **Goal:** Enforce **Rule 1 (Zero Ad-Hoc Code)** across every external protocol integration. Every client talks to official OpenAPI/protocol contracts with strict connection-limit guards, persistent curation diff-overlays, and post-Trakt multi-tracker sync.

---

## 1. Jellyfin 10.11+ Protocol Contract

- **SDK Mandate:**
  - **Build B (Apple):** `jellyfin/jellyfin-sdk-swift` (`3.3.0+`, MIT) — generated from official Jellyfin 10.11/12.0 OpenAPI 3.0 spec. Includes built-in `QuickConnect`, `ServerDiscovery` (UDP broadcast), `WebSocket`, and typed `Paths`.
  - **Build C (Android/TV):** `jellyfin/jellyfin-sdk-kotlin` (`1.9.4+`, MIT) — official typed Kotlin SDK for Android/JVM.
  - **Build A (Web):** `@jellyfin/sdk` (`^1.0.2`, already in `packages/web/package.json`).
- **Strict 10.11+ Compatibility Rules:**
  - **ZERO legacy routes:** Never call `/emby/*` or `/mediabrowser/*` (removed in Jellyfin 10.11+).
  - **Auth Header:** Standard `Authorization: MediaBrowser Client="Werk", Device="<model>", DeviceId="<uuid>", Version="<semver>", Token="<access_token>"`.
  - **Supported Feature Endpoints:**
    - Discovery & Auth: `/System/Info/Public`, `/Users/AuthenticateByName`, `/QuickConnect/Initiate` & `/QuickConnect/Connect`.
    - Library & Continue Watching: `/Users/{userId}/Views`, `/Users/{userId}/Items`, `/Users/{userId}/Items/Resume`, `/Shows/NextUp`.
    - Playback & Reporting: `/Items/{itemId}/PlaybackInfo`, `/Sessions/Playing`, `/Sessions/Playing/Progress`, `/Sessions/Playing/Stopped`.
    - Media Segments: `GET /MediaSegments/{itemId}` (official Jellyfin 10.10+/10.11+ segment API for Intro/Outro/Recap/Preview).
    - Trickplay: `/Videos/{itemId}/Trickplay/{width}/{index}.jpg`.
    - Live TV: `/LiveTv/Channels`, `/LiveTv/Programs`, `/LiveTv/GuideInfo`, `/LiveTv/Recordings`.
    - Werk Server Extensions (auto-detected via `/Werk/Sports/Catalog` 200 probe): `/Werk/Sports/*` and `/Werk/Media/Image`.

---

## 2. Stremio / AIOStreams Addon Protocol Contract

- **Strict Spec:** Official Stremio Addon Protocol over HTTPS JSON:
  - `GET /manifest.json` — parses `id`, `version`, `name`, `resources`, `types`, `catalogs` (with `extra` definitions: `search`, `genre`, `skip`, `calendarVideosIds`), `idPrefixes`, `behaviorHints`.
  - `GET /catalog/{type}/{id}[/{extra}].json` — paginated catalog browsing & search.
  - `GET /meta/{type}/{id}.json` — canonical metadata, episodes (`videos[]`), `behaviorHints.catchupDays`, `imdb_id` / `tmdb_id`.
  - `GET /stream/{type}/{id}.json` — stream list supporting `url`, `externalUrl`, `behaviorHints.notWebReady`, `behaviorHints.proxyHeaders.request`, `behaviorHints.bingeGroup`, `behaviorHints.videoHash`, `behaviorHints.videoSize`.
  - `GET /subtitles/{type}/{id}[/{extra}].json` — external subtitle tracks.
- **AIOStreams Optimization Alignment:**
  - Honor `bingeGroup` for seamless next-episode stream auto-selection.
  - Pass `proxyHeaders.request` verbatim to `AetherEngine` / `Media3` / `libmpv` HTTP headers.
  - Support **Smart Auto-Play Best Match**: rank returned streams by user quality profile (4K DV/HDR10+ → 4K HDR → 1080p, cached/instant first, preferred audio language, bitrate ceiling) and auto-launch while keeping all alternate streams 1 tap away in the In-Player Stream Switcher.
  - **Source-Agnostic Rule:** Clients never bundle addon URLs or P2P torrent engines; users paste their own AIOStreams or Stremio `manifest.json` URL (or transfer it via QR Phone-to-TV Pairing).

---

## 3. IPTV, Live TV & EPG Ingestion Contracts

### 3.1 Supported Protocols (Phase 1 MVP)
1. **Xtream Codes Player API (`player_api.php`):**
   - Authenticate: `?username={u}&password={p}` → capture `user_info.max_connections`, `exp_date`, `active_cons`, `allowed_output_formats`.
   - Categories & Streams: `get_live_categories`, `get_live_streams`, `get_vod_categories`, `get_vod_streams`, `get_series_categories`, `get_series`, `get_series_info`.
   - Short/Full EPG: `get_short_epg`, `xmltv.php?username={u}&password={p}`.
2. **M3U / M3U8 (RFC 8216 + Extended IPTV Tags):**
   - Streaming line-by-line parser (constant RAM) extracting `#EXTINF` attributes: `tvg-id`, `tvg-name`, `tvg-logo`, `tvg-chno`, `group-title`, `catchup`, `catchup-days`, `catchup-source`, `timeshift`.
   - Parse `#EXTGRP`, `#KODIPROP` (e.g., `inputstream.adaptive.license_type`, `license_key`), and `#EXTVLCOPT` (`http-user-agent`, `http-referrer`) into per-channel playback headers.
3. **XMLTV (Official XMLTV DTD):**
   - Streaming SAX parser supporting `.xml`, `.xml.gz` (gzip), and `.xml.xz` (LZMA/XZ) directly from network stream without loading the full file into memory.
   - Configurable retention window: `daysBack` (0–14 days, aligned with catch-up) and `daysForward` (1–7 days).
   - Per-source and per-channel timezone / DST offset shift (`-12h` to `+12h` in 15-minute increments).
4. **HDHomeRun / Dispatcharr / Threadfin:**
   - Auto-discover via UDP/mDNS or explicit host URL; fetch `/discover.json` (tuner count → `max_connections`) and `/lineup.json` (`GuideNumber`, `GuideName`, `URL`, `HD`).
5. **Stalker / Ministra Portal:** Optional **Phase 2** module (only if requested; strictly isolated behind `IPTVSourceAdapter`).

### 3.2 Multi-Provider Logical Channel Unification & `max_connections` Guard
- **Unification:** Channels from multiple providers with matching normalized name + region (using shared `readChannel()` / `normalize()` rules from `packages/core/src/sports/matcher.ts`) merge into a single **Logical Channel** with a ranked failover stack ordered by:
  1. User pinned priority / favourite
  2. Stream health score (`ewma_ttff_ms`, zero cooldown)
  3. Resolution & framerate rank (`4K/50fps` > `FHD/50fps` > `FHD` > `HD` > `SD`)
- **Strict `max_connections` Guard:**
  - `ConnectionLeaseManager` tracks active leases per `source_id` across Main Player, Preview/PiP, Multiview tiles, and Background Recording.
  - Before opening a new stream on `source_id`, if `activeLeases >= max_connections`:
    - For single-player channel zap: tear down old stream socket and await release confirmation (`<= 300ms`) before opening the new URL.
    - For Multiview / PiP: automatically fall back to a backup feed from a different provider with available capacity, or show a clear toast (`Provider connection limit (1/1) reached`).

### 3.3 Persistent Curation Diff-Overlay
- User customizations (hide group, hide channel, rename channel, renumber channel, regex title cleanup rules, custom logo URL, PIN-locked adult/custom groups, manual EPG override) are stored in `curation_overlay` keyed by stable `(source_id, provider_channel_id)` or `(source_id, tvg_id)` — **never** mutated directly on ingested rows.
- Playlist refreshes overwrite `channels` via content-hash diffing while `curation_overlay` re-applies cleanly on read, guaranteeing user curation is never wiped.

### 3.4 3-Tier EPG Matching Engine
1. **Tier 1 (Exact):** `channel.tvg_id == epg_channel.id` (case-insensitive).
2. **Tier 2 (Fuzzy + Region):** Shared `normalize()` + `readChannel()` strips regional prefixes (`UK|`, `BR:`, `US -`) and quality tags (`4K`, `FHD`, `HEVC`, `50fps`), matching against XMLTV `display-name` within the same region/language bucket.
3. **Tier 3 (Sticky User Override):** User picks any EPG channel manually in Channel Context Sheet → saved in `curation_overlay.epg_override_tvg_id`.

### 3.5 Catch-Up Archive Dialects (All 4 Supported)
All catch-up requests clamp `[start, end]` strictly to `[now - catchup_days * 86400, now]`:
1. **`xc` (Xtream Codes):** `{scheme}://{host}/timeshift/{user}/{pass}/{duration_min}/{YYYY-MM-DD:HH-mm}/{stream_id}.{ext}`
2. **`flussonic` / `fs`:** `{base_path}/archive-{utc_start}-{duration_sec}.m3u8` (or `index-{utc_start}-{duration_sec}.m3u8`)
3. **`shift`:** Appends `?utc={utc_start}&lutc={utc_now}` to live URL.
4. **`append`:** Appends `catchup-source` template with `{start}`, `{end}`, `{duration}`, `{Y}`, `{m}`, `{d}`, `{H}`, `{M}`, `{S}`, `{utc}`, `{lutc}` placeholders expanded.

---

## 4. Post-Trakt Multi-Tracker Sync

All trackers operate through a unified `TrackerAdapter` protocol driven by the **Canonical Cross-ID Graph** (`imdb_id`, `tmdb_id`, `tvdb_id`, `anilist_id`, `mal_id`):

| Tracker | Auth | Capabilities | Sync Direction |
| :--- | :--- | :--- | :--- |
| **Simkl** | OAuth 2.0 Device Flow (TV-friendly) | Movies, Shows, Anime watch history, Continue Watching, Watchlist, live scrobble | Two-way |
| **Refract** | OAuth / API Token | Modern post-Trakt history, ratings, custom lists, scrobbling | Two-way |
| **MDBList** | API Key | Dynamic curated lists → Home rows, ratings badges, watchlist sync | Pull lists + Watchlist |
| **Trakt** | OAuth 2.0 Device Flow | Legacy history, Watchlist, Up Next, scrobble (`>=80%` marks watched) | Two-way |
| **AniList** | OAuth 2.0 / PKCE | Anime progress sync (episode count, status, score) via official GraphQL API | Two-way |
| **Jellyfin** | Server Token | Native playstate (`/Users/{id}/PlayedItems`, `/Sessions/Playing/Progress`) | Two-way |

- **Offline Queue:** All scrobble & watched mutations write to local `watch_state` first and enqueue into a persistent retry queue so flaky networks never lose watch history.
- **App-Wide Anti-Spoiler Mode:** Global & per-profile toggle (`profiles.spoiler_mode`) that blurs unwatched episode thumbnails, redacts episode synopses, and masks Sports scores until tapped/revealed.
