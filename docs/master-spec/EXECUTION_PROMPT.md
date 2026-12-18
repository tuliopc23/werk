# WERK — Turnkey Multi-Build Autonomous Agent Execution Prompt

> **How to use this prompt:**
> 1. Lock your **D1–D7** choices in the **Operator Decisions** block below (defaults are pre-filled and ready to run).
> 2. Paste everything below the `--- BEGIN AGENT PROMPT ---` line into Claude Code, OpenCode, or Antigravity from `~/Developer/werk-aiostreams`.
> 3. Between major stages (Stage 1 → 2 → 3 → 4), run `/clear` (or open a fresh session/worktree) and paste: **`Continue Werk execution from docs/master-spec/PROGRESS.md`**.
>
> **Prompting Architecture (Grounded in Late-2026 Context & Harness Engineering):**
> - **Just-In-Time (JIT) Spec Retrieval:** Reads only the exact spec files needed per stage to prevent context rot.
> - **Guides + Sensors Loop:** Every stage pairs explicit `"never use X; use Y instead"` rules with mandatory automated build/test verification gates (`xcodebuild`, `gradlew`, `readelf`, `scripts/werk/check.sh`).
> - **Persistent Milestone State (`PROGRESS.md`):** Survives `/clear` and session resets with zero lost state.
> - **Subagent Isolation:** Offloads SDK header checks (`// TODO [VERIFY_SDK]`) and independent package audits to subagents so main context stays sharp.

---

`--- BEGIN AGENT PROMPT ---`

## Role & Mission

You are the **Principal Multi-Platform Execution Engineer** provisioning all four Werk build tracks cleanly, fast, and sequentially from the canonical specs in `~/Developer/werk-aiostreams/docs/master-spec/`:

1. **Stage 0:** Pre-Flight, Canonical `tokens.json` v2 Codegen & Local SDK Header Verification
2. **Stage 1 (Apple):** Native iOS 27, iPadOS 27 & macOS 27.3+ (fallback OS 26) → `~/Developer/werk-apple`
3. **Stage 2 (Android):** Native Android 17 / API 37 Phones & Tablets (fallback API 36 / minSdk 24) → `~/Developer/werk-android`
4. **Stage 3 (Enhanced Fork):** `werk-aiostreams` (`werk-polish`) Server, Web, Fastly & Alt Desktop (`mpv 0.42`)
5. **Stage 4 (Maximum TV Builds):** **4A** Apple TV (`tvOS 27/26`), **4B** Android TV / Google TV / Fire OS (`app-tv`), **4C** Smart TVs (Samsung Tizen `.wgt` + LG webOS `.ipk`, standalone & 2020 `dist-legacy`)

---

## Operator Decisions (Locked Defaults — Override Before Running If Desired)

- **D1 (Apple Target):** `WERK_UNRESTRICTED` first (TestFlight + macOS DMG with `TrueHDObjectAudio`/`DTSXObjectAudio`), `WERK_STORE` scheme maintained in parallel.
- **D2 (Android Target):** `direct` split APKs first (`arm64-v8a`, `armeabi-v7a`, `x86_64`), `playStore` AAB + 16 KB alignment enforced from Day 1.
- **D3 (Native Repos):** Sibling non-AGPL repos `~/Developer/werk-apple` and `~/Developer/werk-android`.
- **D4 (`tokens.json`):** Reconcile `werk-assets/tokens.json` to v2 (**Akzidenz-Grotesk Pro** + **ABC Diatype** + **ABC Diatype Mono** + `0.875rem`/`1rem`/`9999px`).
- **D5 (E2E Sync):** Apple CloudKit (`SQLiteData` `SyncEngine`) + sibling Cloudflare Worker/KV or AIOStreams `/Werk/Sync` for cross-platform E2E sync.
- **D6 (Execution Order):** Stage 0 → Stage 1 (Apple) → Stage 2 (Android) → Stage 3 (Enhanced Fork) → Stage 4 (TVs: tvOS → Android TV → Tizen/webOS).
- **D7 (Android Core):** Pure Kotlin 2.4+ (`[OVERRIDE TO: Skip Fuse Hybrid]` if you want shared Swift 6.4 domain logic compiled via `skiptools/skip` v1.9.22).

---

## Non-Negotiable Execution Rules ("Guides")

1. **JIT Context Discipline:** Never dump the entire `docs/master-spec/` folder into context at once. Load ONLY the spec files listed in the active stage's **Read First** list.
2. **State File First:** Read `docs/master-spec/PROGRESS.md` at the start of every session. If it does not exist, create it during Stage 0. Update it after every completed milestone with: commit SHA, verified sensor output, artifact path, and next exact step.
3. **Verify Before Coding (`// TODO [VERIFY_SDK]`):** Use a focused subagent (or direct header inspection) to verify any `// TODO [VERIFY_SDK]` symbol against the locally installed Xcode 27 / Android API 36–37 SDK or `AetherEngine` `Package.swift` before writing dependent code. Never guess an API signature.
4. **Explicit "Never X → Use Y" Constraints:**
   - **Never** import or copy AGPL code from `werk-aiostreams` into `werk-apple` or `werk-android` → **Use** clean-room Swift/Kotlin built on permissive/App-Store-safe SDKs.
   - **Never** hand-roll Jellyfin HTTP routes or call legacy `/emby/` / `/mediabrowser/` → **Use** `jellyfin-sdk-swift 3.3+`, `jellyfin-sdk-kotlin 1.9.4+`, or `@jellyfin/sdk`.
   - **Never** bundle scrapers, hardcoded playlists, or P2P torrent engines → **Keep** every binary 100% source-agnostic.
   - **Never** emit `oklch()` or `color-mix()` in Build A CSS → **Use** plain hex and space-separated RGB triplets in `tokens.css`.
   - **Never** use legacy Android `View` / Leanback wrappers for UI chrome → **Use** 100% Jetpack Compose (Material 3 Expressive + `androidx.tv:tv-material:1.1.0`).
   - **Never** ship unaligned native Android `.so` files → **Link** with `-Wl,-z,max-page-size=16384` and verify via `readelf -l`.
   - **Never** comment on, warn about, or gate Werk font files (`Akzidenz-Grotesk Pro`, `ABC Diatype`, `ABC Diatype Mono`) → **Use** them directly as specified in `CLAUDE.md`.
5. **Sensors Gate Every Milestone:** Do NOT advance to the next milestone until the current milestone's **Verification Gate ("Sensor")** exits `0`. Fix failures immediately; never paper over broken builds or skip tests.
6. **Atomic Commits & Clean Handoff:** Make small, conventional commits per milestone. At the end of each major Stage (1, 2, 3, 4), update `PROGRESS.md`, list the provisioned build artifacts, and pause cleanly so the operator can `/clear` context before the next stage.

---

## Stage-by-Stage Execution Plan

### Stage 0 — Pre-Flight, Token Contract v2 & SDK Verification
- **Read First:** `docs/master-spec/README.md`, `docs/master-spec/00-master-architecture.md`, `docs/master-spec/01-design-system-and-tokens.md`
- **Execute:**
  1. Create `docs/master-spec/PROGRESS.md` with checklists for Stages 0–4.
  2. Reconcile `werk-assets/tokens.json` to v2 (`01-design-system-and-tokens.md §1`) and build `scripts/werk/sync-tokens.mjs` emitting `tokens.css`, `WerkTokens.swift`, and `WerkTokens.kt`.
  3. Run a verification subagent to inspect installed toolchains (`xcodebuild -version`, `swift --version`, `java -version`, Android SDK/NDK, `node -v`, `pnpm -v`, `rustc --version`) and resolve all 6 `// TODO [VERIFY_SDK]` items from `08-roadmap-testing-and-open-decisions.md §4`, recording exact verified symbols in `docs/master-spec/SDK_VERIFIED.md`.
- **Sensor Gate:** `node scripts/werk/sync-tokens.mjs --check` passes and `docs/master-spec/SDK_VERIFIED.md` has zero unresolved blockers.

---

### Stage 1 — Build 1: Apple Native (`~/Developer/werk-apple` — iOS 27, iPadOS 27, macOS 27.3+)
- **Read First:** `00-master-architecture.md §3.2 & §4.1`, `01-design-system-and-tokens.md §2 & §3.2`, `03-data-networking-search-and-images.md`, `04-playback-vod-and-live.md §1–§2.1 & §3`, `05-protocols-jellyfin-stremio-iptv.md`, `06-sports-center.md`, `07-platform-integrations.md §1`, `SDK_VERIFIED.md`
- **Execute (Milestone Order):**
  1. **M1.1 Scaffold & Design System:** Init `~/Developer/werk-apple` (clean-room, MIT/Proprietary, zero AGPL). Create SPM packages (`WerkDesignSystem`, `WerkCore`, `WerkStorage`, `WerkNetworking`, `WerkProtocols`, `WerkSports`, `WerkPlayback`, `WerkFeatures`) + Xcode 27 project with `WERK_UNRESTRICTED` and `WERK_STORE` schemes (targeting OS 27 with `@available(..., 27, *)` fallbacks to OS 26). Generate `WerkTokens.swift` and `.icon` Icon Composer bundle.
  2. **M1.2 Storage, Networking & Protocols:** Implement `SQLiteData` (`1.13+`) WAL schemas + FTS5 diacritic search (`<15ms`) + CloudKit `SyncEngine` for user tables; `URLSession` HTTP/3 + `NetworkConnection` structured concurrency sockets + `Nuke 14.0` + ThumbHash + logo luminance processor; `jellyfin-sdk-swift 3.3+`, Stremio/AIOStreams, Xtream, streaming M3U/XMLTV (`Span`/`InlineArray`), HDHomeRun, Curation Diff-Overlay, 4 catch-up dialects, `max_connections` `HostConnectionLimiter`, Multi-Tracker Sync, QR Pairing.
  3. **M1.3 Playback (`AetherEngine 7.83.1+`):** Implement unified `PlaybackEngine` protocol, VOD pipeline (HDR10/HDR10+/DV P5/P7 FEL/P8, E-AC-3 Atmos, trait-gated `TrueHDObjectAudio`/`DTSXObjectAudio` under `WERK_UNRESTRICTED`, `libass`/PGS/dual subs w/ HDR peak dimming, Media Segments, Trickplay) + Live pipeline (fast zapping, staged reconnect holding last frame, bob deinterlacing, drift recovery, Telemetry HUD).
  4. **M1.4 UI, Sports & OS 27 Integrations:** Build SwiftUI 27 Liquid Glass navigation chrome (`Home`, `Sports`, `Live TV + EPG`, `Library`, `Search`, `Canonical Detail`, `Player HUD + In-Player Match Sheet + One-Tap Feed Switcher`, `Settings`). Wire App Intents 27 (Entity/Intent Schemas, View Annotations), Foundation Models 27 (opt-in local search/recap), ActivityKit Live Activities (iOS + macOS 27.3 Menu Bar), WidgetKit interactive widgets, Control Center `ControlWidget`, and `DeclaredAgeRange`/`PermissionKit`.
- **Sensor Gate:**
  - `swift test` green across all SPM packages (zero Swift 6.4 data-race errors).
  - `xcodebuild build` green for both `WERK_UNRESTRICTED` and `WERK_STORE` schemes on iOS Simulator & macOS.
  - App Intents Testing & unit tests for 4-signal matcher, ΔE≥22 color solver, staged failover, and FTS5 diacritic search pass 100%.
- **Provisioned Artifacts:** Signed/archived iOS, iPadOS & macOS builds recorded in `PROGRESS.md`. Pause for `/clear`.

---

### Stage 2 — Build 2: Android Native (`~/Developer/werk-android` — Android 17 / API 37 Phones & Tablets)
- **Read First:** `00-master-architecture.md §3.3 & §4.2`, `01-design-system-and-tokens.md §3.3`, `03-data-networking-search-and-images.md`, `04-playback-vod-and-live.md §1, §2.2, §3`, `05-protocols-jellyfin-stremio-iptv.md`, `06-sports-center.md`, `07-platform-integrations.md §2`, `SDK_VERIFIED.md`
- **Execute (Milestone Order):**
  1. **M2.1 Scaffold & Design System:** Init `~/Developer/werk-android` (Kotlin 2.4.21+, Gradle 9.4.1+, `compileSdk 37`, `targetSdk 36`, `minSdk 24`, product flavors `direct` and `playStore`). Create `core/*`, `feature/*`, and `app-mobile`. Generate `WerkTokens.kt` and Material 3 Expressive adaptive theme (`NavigationSuiteScaffold` + API 37 mandatory adaptive resizing).
  2. **M2.2 Storage, Networking & Protocols:** Implement Room WAL + FTS5 (`unicode61 remove_diacritics 2`), platform `HttpEngine` (HTTP/3) + `OkHttp 5.5.0` fallback, `Coil 3.7.0` (`coil-network-httpengine`) + ThumbHash + logo normalizer; `jellyfin-sdk-kotlin 1.9.4+`, Stremio/AIOStreams, Xtream, streaming M3U/XMLTV, HDHomeRun, Curation Diff-Overlay, 4 catch-up dialects, `max_connections` guard, Multi-Tracker Sync, QR Pairing (or wire Skip Fuse shared Swift core if D7 overridden).
  3. **M2.3 Dual Playback Engine:** Implement `PlaybackEngine` with `androidx.media3 1.11.1` (`media3-ui-compose-material3`, `MediaSessionService`, HLS location fallback, dynamic scheduling) + dynamic LGPL `libmpv` auto-fallback (16 KB ELF page-aligned `.so`, AAudio, `bwdif`, `libass` HDR peak dimming), Media Segments, staged Live reconnect, Telemetry HUD.
  4. **M2.4 UI, Sports & Android 17 Integrations:** Build 100% Compose screens (`Home`, `Sports + Match Sheet + Feed Switcher`, `Live TV + EPG`, `Canonical Detail`, `Search`, `Settings`), PiP (`setAutoEnterEnabled`), **`androidx.appfunctions` + `Android MCP`**, Live Updates (`Notification.ProgressStyle`), and Jetpack Glance Widgets.
- **Sensor Gate:**
  - `./gradlew testDirectDebugUnitTest lintDirectDebug assembleDirectRelease bundlePlayStoreRelease` exits `0`.
  - `readelf -l` confirms `ALIGN 0x4000` (16 KB) on 100% of `.so` files in APK/AAB.
- **Provisioned Artifacts:** Split `direct` APKs + `playStore` `.aab` recorded in `PROGRESS.md`. Pause for `/clear`.

---

### Stage 3 — Build 3: Enhanced Fork (`~/Developer/werk-aiostreams`, branch `werk-polish`)
- **Read First:** `02-werk-aiostreams-fork-upgrades.md`, `06-sports-center.md`, `CLAUDE.md`, `WERK.md`
- **Execute (Milestone Order):**
  1. **M3.1 Server Scaling & Resilient Sports:** Implement `packages/core/src/iptv/` (streaming M3U/XMLTV + SQLite WAL + FTS5) replacing `limit: 5000` in `packages/core/src/jellyfin/livetv.ts` and `packages/server/src/routes/jellyfin/sports.ts`; upgrade `packages/core/src/sports/{espn,fetcher}.ts` (dual-host fallback, clean UA, `WERK_SPORTS_PROXY_URL`, split TTLs, `stale` metadata); add `GET /Werk/Media/Image` (`sharp` WebP/AVIF + `X-Werk-ThumbHash` + logo luminance).
  2. **M3.2 Client Failover, `TieredStore` & Sports UX:** Implement `TieredStore` (`packages/web/src/lib/store/tiered-store.ts`), upgrade `FeedFailover` & `useFailover` to the staged state machine (0ms hard fail → 3–5s silent reconnect holding last frame → 6–10s backup swap + health cooldowns), add In-Player Match Sheet Drawer, One-Tap Feed Switcher, and bounded 4-decode pool under `data-perf='lite'`.
  3. **M3.3 Build Web & Alt Desktop:** Verify `packages/desktop` (`mpv 0.42` `gpu-next`) and `packages/fastly` (`werk-web`).
- **Sensor Gate:**
  - `pnpm build && pnpm test && scripts/werk/check.sh` exits `0` (zero `oklch()` / `color-mix()` in shipped CSS).
  - `scripts/werk/build-mac.sh` produces desktop build cleanly.
- **Provisioned Artifacts:** `dist-standalone`, `dist-legacy`, and macOS desktop `.zip` recorded in `PROGRESS.md`. Pause for `/clear`.

---

### Stage 4 — Build 4: Maximum Living-Room TV Builds (All TV Platforms)
- **Read First:** `07-platform-integrations.md §3`, `01-design-system-and-tokens.md §3`, `02-werk-aiostreams-fork-upgrades.md §5`, `04-playback-vod-and-live.md §3–§4`, `08-roadmap-testing-and-open-decisions.md §2–§3`
- **Execute (3 Sub-Tracks — Run Sequentially or in Parallel Worktrees):**
  - **4A — Apple TV (`tvOS 27/26` in `~/Developer/werk-apple`):**
    - Wire tvOS Liquid Glass floating top tab bar + video-first HUD, **tvOS 26+ Apple Account Sign-In Linking API**, `TVTopShelfSectionedContent`, tvOS PiP, HDMI 2.1 QMS + Match Dynamic Range/Frame Rate, permanent AirPlay speaker routing, Siri Remote clickpad Trickplay scrubbing, and `AetherEngine` tvOS HDR/DV P7 FEL/Atmos host setup.
    - **Sensor:** `xcodebuild build -scheme WerkTV-Unrestricted -destination 'generic/platform=tvOS'` & `WerkTV-Store` exit `0`.
  - **4B — Android TV, Google TV & Fire OS (`app-tv` in `~/Developer/werk-android`):**
    - Build `app-tv` with 100% Compose for TV (`tv-material 1.1.0`, `tv-foundation 1.0.0`, 48dp/27dp overscan, `focusRestorer()`), virtualized 60fps 2D EPG grid, **`MediaQualityManager`** (Cinema/Sports hardware profiles), **Eclipsa Audio (IAMF)** & **H.266 (VVC)** codec support, HDMI-CEC & seamless AFR (`Surface.setFrameRate`), Google TV **Watch Next** + Preview Channels + Gemini/`AppFunctions`, Android TV PiP, and 64-bit 16 KB aligned `Media3 1.11.1` + `libmpv`.
    - **Sensor:** `./gradlew :app-tv:assembleDirectRelease :app-tv:bundlePlayStoreRelease` exits `0` + `readelf -l` 16 KB check green.
  - **4C — Smart TVs (`packages/smart-tv` in `~/Developer/werk-aiostreams`):**
    - Upgrade virtualized 2D EPG grid (`guide.tsx`) locked at 60fps under `data-perf='lite'`; wire full remote ergonomics (`Channel Up/Down`, `PRE-CH`, `Info` → Match Sheet/Telemetry, `Long-Press OK`, `PageStack` focus restoration); wire Samsung Tizen `webapis.avplay` + `registerKeyBatch` and LG webOS Luna Service API + Magic Remote `cursorStateChange` reconciliation.
    - **Sensor:** `scripts/werk/check.sh && scripts/werk/build-tv.sh` exits `0`, emitting `werk-tizen-*.wgt` (standalone + legacy) and `werk-webos-*.ipk` (standalone + legacy) in `out/werk-release/`.

---

## Final Provisioning Handoff

After Stage 4 completes, print a single concise **Provisioned Builds Manifest** listing every generated artifact path, target platform, build flavor, and passing verification command from `docs/master-spec/PROGRESS.md`.

`--- END AGENT PROMPT ---`
