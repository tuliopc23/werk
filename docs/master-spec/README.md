# WERK — Master Multi-Platform Engineering Specification

> **Purpose:** Single source of truth for building, upgrading, and shipping all three Werk client builds (**Build A: `werk-aiostreams` Fork**, **Build B: Werk Apple Native**, **Build C: Werk Android & TV Native**) from one canonical Design Token Contract and strict protocol/SDK contracts.
> **Target Audience:** Autonomous coding agents and platform engineers executing module-by-module without context degradation.
> **Baseline Audit Date:** 2026-12-17 | **Audited Repo:** `tuliopc23/werk-aiostreams` (branch `werk-polish`)

---

## 1. Stage 1 Ground-Truth Audit & Live Research Summary

Before authoring these specifications, the live repository (`werk-polish`) and upstream ecosystems were audited directly:

### Live Repository Findings (`tuliopc23/werk-aiostreams`)
- **Workspace & Existing Targets:** `pnpm` monorepo (Node `>=24`, pnpm `>=11`) with `packages/core`, `packages/server`, `packages/web` (React `19.3.1`, Rsbuild `2.3.10`, TanStack Router `1.171.0`, TanStack Query `5.108.7`, `@aiostreams/webgpu-player ^0.5.3`, `@aiostreams/jassub ^0.1.3`, `hls.js ^1.7.5`), `packages/ui`, `packages/frontend`, `packages/desktop` (Rust Cargo workspace `v0.32.1`, `AGPL-3.0-only`, `tao 0.37` + `wry 0.57` + `mpv v0.42.0-dev` + `libdovi 3.4.0` + `libplacebo v7.387.0` + `MoltenVK 1.4.1`), `packages/android` (Gradle `9.4.1`, Kotlin `2.4.21`, `compileSdk 37`, `targetSdk 36`, `minSdk 24`, `androidx.media3 1.11.1`, `okhttp 5.5.0`, dual `mpv` + Media3 ExoPlayer + Rust `werk_upscaler`), `packages/smart-tv` (`v0.22.2`, webOS `.ipk` + Tizen `.wgt` via `dist-standalone` & `dist-legacy`), and `packages/fastly` (`werk-web`).
- **Token Drift Discovered:** `DESIGN.md`, `WERK_UI_RULES.md`, and `packages/web/src/styles/werk/tokens.css` define **Akzidenz-Grotesk Pro** (700/800), **ABC Diatype** (400/500/700), **ABC Diatype Mono** (timecodes only), warm carbon `#141413` / paper `#f2f0ea` / signal `#e64415`, and warm rounded radii (`0.875rem` / `1rem` / `9999px`). `werk-assets/tokens.json` is stale (still lists `Familjen Grotesk` / `Host Grotesk` / `Fragment Mono` and `2px`/`4px` radii) and MUST be reconciled to match `tokens.css` + `DESIGN.md`.
- **Failover Bottlenecks:** Fixed `STALL_MS = 15_000` appears in `packages/web/src/features/live-tv/failover.ts:9` (`FeedFailover`) and `packages/web/src/lib/playback/stall-watch.ts:2` (`useFailover` in `packages/web/src/lib/playback/failover.ts`). Neither separates instant HTTP `403`/`404`/`5xx`/EOF errors from transient 3–5s silent reconnects, nor persists stream health scores (`packages/web/src/lib/storage.ts` is plain `localStorage` only; no `TieredStore` exists yet).
- **Live TV / EPG Scaling Bottlenecks:** `listChannels(engine, scope, { startIndex: 0, limit: 5000 })` is hardcoded in both `packages/server/src/routes/jellyfin/sports.ts:130` and `packages/core/src/jellyfin/livetv.ts:320,337`. Channel lineups and placements live in in-memory `Cache` instances (`livetv.ts:175-186`) capped by `MAX_PAGES = 40`.
- **Custom `/Werk/*` Server Surface:** 8 routes live in `packages/server/src/routes/jellyfin/sports.ts` (`/Werk/Sports/Catalog`, `/Hub`, `/Competitions/:sport/:league/{Matches,Standings,Teams}`, `/Teams/:sport/:league/:teamId`, `/Matches/:sport/:league/:eventId`, `/Matches/:sport/:league/:eventId/Streams`). No `/Werk/Media/Image` transcoding/ThumbHash proxy exists yet; `packages/server/src/routes/jellyfin/images.ts` currently only rewrites TMDB/TVDB/Metahub URLs and issues `302` redirects or raw `relay()` pipes.
- **ESPN Sports Adapter:** `packages/core/src/sports/espn.ts` hardcodes `site.api.espn.com` and `site.web.api.espn.com` with no host fallback; `packages/server/src/routes/jellyfin/sports.ts:18-24` uses raw `fetch()` with no custom UA or proxy; `packages/core/src/sports/fetcher.ts` returns stale cache on error without surfacing a `stale` flag to the UI.
- **License Boundary:** Root `werk-aiostreams` (`LICENSE` + `packages/desktop/Cargo.toml`) is **AGPL-3.0-only**. Native Apple and Android/TV builds MUST be clean-room in separate non-AGPL repositories/targets to keep App Store, TestFlight, and commercial distribution 100% AGPL-free.

### Verified Upstream Stack (December 2026)
- **Apple Native (Targeting OS 27 with fallback to OS 26):** Xcode 27, Swift 6.4 (`async` in `defer`, `Span`, `InlineArray`), SwiftUI 27 (Liquid Glass, `.reorderable()`, `.swipeActionsContainer()`, `ReadableDocument`/`WritableDocument`), **Foundation Models 27** (on-device + pluggable `LanguageModel` + Dynamic Profiles + Evaluations), **App Intents 27** (Entity/Intent Schemas → Spotlight semantic index, **View Annotations API**, App Intents Testing), **`NetworkConnection`** structured concurrency networking, **tvOS 26/27** (Liquid Glass player, Apple Account Sign-In Linking, Top Shelf, PiP, QMS), `superuser404notfound/AetherEngine` (`7.83.1+`, LGPL-3.0 w/ App Store Exception, traits `TrueHDObjectAudio` & `DTSXObjectAudio`), `pointfreeco/sqlite-data` (`1.13.0+`, MIT), `kean/Nuke` (`14.0.0`, MIT), `jellyfin/jellyfin-sdk-swift` (`3.3.0`, MIT), `mpv 0.42.0`.
- **Android & TV Native (Targeting Android 17 / API 37 with fallback to API 36 / minSdk 24):** Kotlin `2.4.21+`, Gradle `9.4.1+`, Compose-first (Material 3 Expressive + Compose 1.11/1.12 adaptive primitives), **`AppFunctions` (`androidx.appfunctions`) + `Android MCP`**, platform **`HttpEngine`** (Cronet HTTP/3), **Android TV 16/17** (`MediaQualityManager`, **Eclipsa Audio / IAMF**, **H.266 VVC**, HDMI-CEC reliability, QMS/AFR, 64-bit ARM64), `androidx.media3 1.11.1`, `androidx.tv:tv-material 1.1.0` & `androidx.tv:tv-foundation 1.0.0`, `coil-kt/coil 3.7.0` (`coil-network-httpengine`), `jellyfin/jellyfin-sdk-kotlin 1.9.4+`, `libmpv` (16 KB ELF page-aligned `.so`, LGPL-2.1+ dynamic linking).
- **Cross-Platform Evaluation:** `skiptools/skip` (`1.9.22`, Apache 2.0) evaluated — `SkipUI` rejected for Android TV/Player chrome, while **Skip Fuse** (Swift Android SDK) is documented as an optional shared-core accelerator (**Open Decision D7**).

---

## 2. Specification Index & Reading Order

Execute specs in strict topological order. Do not skip foundational contracts (`00`, `01`, `03`, `05`) before implementing UI or playback modules.

| File | Scope | Primary Consumers |
| :--- | :--- | :--- |
| [`EXECUTION_PROMPT.md`](./EXECUTION_PROMPT.md) | **Turnkey Agent Execution Prompt** — copy-paste orchestrator provisioning all builds in order: Stage 0 → Apple → Android → Enhanced Fork → Maximum TVs (tvOS, Android TV, Tizen/webOS) | Autonomous Coding Agents (Start Here to Build) |
| [`00-master-architecture.md`](./00-master-architecture.md) | System topology, Fork vs. Clean-Room & license audit, SPM/Gradle/Workspace module graphs, `WERK_UNRESTRICTED` vs `WERK_STORE` build traits, compliance checklist | All Agents (Read First) |
| [`01-design-system-and-tokens.md`](./01-design-system-and-tokens.md) | Canonical `tokens.json` v2 schema, typography & color reconciliation, 3×3 dot-matrix SVG & Icon Composer `.icon`, Apple Liquid Glass, Android Material 3 + TV, `data-nav-*` & TV remote ergonomics | UI / Design Systems Agents |
| [`02-werk-aiostreams-fork-upgrades.md`](./02-werk-aiostreams-fork-upgrades.md) | Code-grounded P0/P1 upgrade plan for `werk-polish` (exact file targets, line references, staged failover, streaming M3U/XMLTV SQLite store, resilient ESPN adapter, universal image proxy, virtualized EPG, `data-perf='lite'`) | Build A (`werk-aiostreams`) Agent |
| [`03-data-networking-search-and-images.md`](./03-data-networking-search-and-images.md) | `SQLiteData` (`@Table`) & Room/SQLite schemas, FTS5 diacritic-folded federated search, Canonical Cross-ID Graph, HTTP/3 networking, `Nuke 14` / Coil 3 / Media Image Proxy + ThumbHash + logo normalization, QR pairing & E2E sync | All Builds (Data/Core Agents) |
| [`04-playback-vod-and-live.md`](./04-playback-vod-and-live.md) | Shared `PlaybackEngine` contract, Apple `AetherEngine` trait routing + macOS `mpv 0.42`, Android `Media3` + `libmpv` auto-fallback, AFR/QMS/HDR/DV/Atmos, `libass`/PGS/dual subs, Media Segments, Live fast-zapping & staged reconnect, Telemetry HUD, Multiview budgets | Playback Agents (A, B, C) |
| [`05-protocols-jellyfin-stremio-iptv.md`](./05-protocols-jellyfin-stremio-iptv.md) | Strict OpenAPI/protocol contracts: Jellyfin 10.11+, Stremio/AIOStreams, Xtream, M3U/M3U8, XMLTV, HDHomeRun/Dispatcharr, multi-provider unification + `max_connections` guards, curation diff-overlay, 4 catch-up dialects, Multi-Tracker Sync | Protocol / Ingestion Agents |
| [`06-sports-center.md`](./06-sports-center.md) | Canonical Sports Center spec, resilient ESPN adapter, 4-signal matcher, WCAG/ΔE≥22 club colors, In-Player Match Sheet drawer, One-Tap Feed Switcher, Spoiler Mode contract | Sports Agents (A, B, C) |
| [`07-platform-integrations.md`](./07-platform-integrations.md) | Apple OS 26/27 (App Intents/Siri AI, View Annotations, Foundation Models, ActivityKit iOS + macOS 27.3 Menu Bar, Widgets, Top Shelf), Android/TV (Google TV channels, PiP, Live Updates), Phase 2 Companion DVR daemon | Native Platform Agents (B, C) |
| [`08-roadmap-testing-and-open-decisions.md`](./08-roadmap-testing-and-open-decisions.md) | Phased MVP (Phase 1) vs Phase 2 cut lines across Builds A, B, C; Instruments/Perfetto/Tizen profiling targets; HDR/FEL/1080i/failover test matrix; **Open Decisions** sign-off table & `VERIFY_SDK` register | Lead Architect / Operator |

---

## 3. Non-Negotiable Agent Execution Rules

1. **Zero Ad-Hoc Code:** Use official OpenAPI-generated SDKs (`jellyfin-sdk-swift`, `jellyfin-sdk-kotlin`, `@jellyfin/sdk`), vetted playback engines (`AetherEngine`, `Media3`, `libmpv`), and standard XML/M3U streaming parsers. Never hand-roll HTTP/XML/M3U hacks or guess DTOs.
2. **Upstream Rebase Discipline (Build A):** Keep Werk visual overrides in `packages/web/src/styles/werk/` (`html [data-ui='...']`) and minimize TSX edits in `packages/web` so `git merge upstream/main` stays clean.
3. **100% Source-Agnostic Binaries:** Zero bundled scrapers, zero hardcoded playlists, zero embedded torrent engines in store binaries.
4. **Legacy 2020 TV Gate (Build A):** Every Build A PR MUST pass `scripts/werk/check.sh` (zero `oklch()` / `color-mix()` in CSS, both `dist-standalone` and `dist-legacy` green).
5. **16 KB Page Alignment Gate (Build C):** Every native `.so` (`libmpv`, `ffmpeg`, `libass`, `werk_upscaler`) MUST be linked with `-Wl,-z,max-page-size=16384` and verified via `readelf -l` before APK/AAB packaging.
6. **SDK Verification Markers:** Before compiling any block marked `// TODO [VERIFY_SDK]`, inspect the installed Xcode 27 / Android API 36–37 SDK headers or upstream `Package.swift` and replace the marker with the verified symbol.
