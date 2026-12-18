# 08 — Phased Roadmap, Profiling Targets, Test Matrix & Open Decisions

> **Goal:** Lock crisp **Phase 1 (MVP)** vs. **Phase 2** cut lines across all three builds, define measurable profiling and playback verification gates, inventory all `// TODO [VERIFY_SDK]` items, and present the **Open Decisions** table for operator sign-off before Phase 1 execution begins.

---

## 1. Phased Delivery Cut Lines (All 3 Builds)

### Phase 1 (MVP — Production-Grade, Zero Half-Baked Compromises)

| Build | Phase 1 Scope (Must-Ship) |
| :--- | :--- |
| **Build A: `werk-aiostreams` (`werk-polish`)** | • Reconcile `werk-assets/tokens.json` v2 + `sync-tokens.mjs`<br>• Staged Failover State Machine (0ms hard fail → 3–5s silent reconnect holding last frame → 6–10s backup rotation) + `TieredStore` stream health<br>• Streaming M3U/XMLTV parser + SQLite WAL store (eliminating `limit: 5000` in `sports.ts` & `livetv.ts`)<br>• Resilient ESPN adapter (dual-host fallback, clean UA, optional proxy, split TTLs, `stale` badge)<br>• Universal `/Werk/Media/Image` proxy (Sharp WebP/AVIF, ThumbHash, IPTV logo luminance + 3-letter monogram)<br>• Virtualized 2D EPG Grid (60fps Tizen/webOS `data-perf='lite'`) + TV Remote Ergonomics + In-Player Match Sheet Drawer + One-Tap Feed Switcher |
| **Build B: Werk Apple Native (`WerkApple`)** | • Clean-room Swift 6.4 / Xcode 27 workspace targeting **iOS 26/27, iPadOS 26/27, tvOS 26/27, macOS 27.3+**<br>• `WerkDesignSystem` (Braun tokens + Liquid Glass nav chrome + Icon Composer `.icon`)<br>• `WerkStorage` (`SQLiteData` + FTS5 diacritic search + CloudKit `SyncEngine` for user tables)<br>• `WerkProtocols` (`jellyfin-sdk-swift 3.3+`, Stremio/AIOStreams, Xtream, streaming M3U/XMLTV, HDHomeRun, Curation Diff-Overlay, 4 catch-up dialects, `max_connections` guard)<br>• `WerkPlayback` (`AetherEngine 7.83+` VOD + Live pipelines, `WERK_UNRESTRICTED` traits `TrueHDObjectAudio`/`DTSXObjectAudio` vs `WERK_STORE`, AFR/HDR/DV/Atmos, `libass`/PGS/dual subs, Media Segments, staged reconnect, Telemetry HUD)<br>• `WerkSports` (Hub, 4-signal matcher, ΔE≥22 colors, In-Player Match Sheet, One-Tap Feed Switcher, Spoiler Mode)<br>• QR Phone-to-TV Pairing, Canonical Title Pages + Smart Auto-Play, Multi-Tracker Sync (Simkl, Refract, MDBList, Trakt, AniList), ActivityKit Live Activities, Widgets, tvOS Top Shelf |
| **Build C: Werk Android & TV Native (`WerkAndroid`)** | • Clean-room Kotlin 2.4+ / Gradle 9.4+ (`targetSdk 36`, `compileSdk 37`) with `app-mobile` (Material 3) & `app-tv` (Compose for TV `1.1.0`)<br>• `core/database` (Room SQLite WAL + FTS5 diacritic search), `Coil 3.7.0` + ThumbHash + logo normalizer<br>• `core/protocols` (`jellyfin-sdk-kotlin 1.9.4+`, Stremio/AIOStreams, Xtream, streaming M3U/XMLTV, HDHomeRun, Curation Diff-Overlay, 4 catch-up dialects, `max_connections` guard)<br>• `core/playback` (`Media3 1.11.1` + 16 KB ELF page-aligned dynamic LGPL `libmpv` auto-fallback, AFR, HDR/DV/Atmos, `libass`/PGS/dual subs, Media Segments, staged reconnect, Telemetry HUD)<br>• Full Sports Center (Hub, 4-signal matcher, Match Sheet, One-Tap Feed Switcher, Spoiler Mode)<br>• QR Pairing, Canonical Title Pages + Smart Auto-Play, Multi-Tracker Sync, Android TV Watch Next / Preview Channels, PiP, Live Updates |

### Phase 2 (Post-MVP Expansion)
- **Apple visionOS** spatial cinema target (`WerkApple`).
- **macOS `mpv 0.42` Power Engine** (`WERK_UNRESTRICTED` opt-in engine with `gpu-next` custom shaders).
- **Multiview (2-Up, 1+2, 2×2 Quad)** across tvOS, iPadOS, macOS, Android TV/Tablets, Desktop (PiP ships in Phase 1).
- **Offline Downloads** (iOS, iPadOS, macOS, Android mobile/tablet) with background URLSession / WorkManager.
- **Companion DVR & Remux Daemon (`werk-dvr`)** (scheduled recordings, chase-play, Comskip EDL).
- **Lean-Back Virtual Channels** (auto-generated 24/7 channels from user's own VOD library), **Stalker/Ministra** IPTV adapter, **SyncPlay / Watch Party** native UI, **Foundation Models** natural-language local search, **Google Cast** sender.

---

## 2. Profiling & Performance Targets

| Platform & Tool | Metric | Hard Pass Target |
| :--- | :--- | :--- |
| **Build A — Tizen / webOS (2020 Legacy TV)** | EPG 2D grid scroll / D-pad hold | Locked `60 fps` (0 dropped frames under `data-perf='lite'`); peak WebView RAM `< 180 MB` |
| **Build A — Server (`packages/core`)** | Ingest 40,000 M3U channels + 100 MB `.xml.gz` EPG | Delta refresh `< 2.5 s`, peak RSS `< 96 MB` |
| **Build B — Apple (Xcode Instruments: Time Profiler, Allocations, Core Animation)** | Cold launch to interactive Home; FTS5 search on 100k rows; 4K60 DV playback | Cold launch `< 800 ms`; FTS5 query `< 15 ms`; 0 dropped frames on Apple TV 4K / iPhone Pro; idle image RAM `< 128 MB` (tvOS) |
| **Build C — Android / TV (Perfetto / Macrobenchmark)** | Cold launch; Compose TV 2D EPG scroll; 16 KB `.so` verification | Cold launch `< 900 ms`; jank `< 1%` on Chromecast w/ Google TV & Shield; `readelf -l` confirms `ALIGN 0x4000` on 100% of `.so` binaries |

---

## 3. Playback & Protocol Verification Matrix

Every build must pass this automated + hardware QA matrix before release:

| Test Case | Input / Scenario | Expected Result |
| :--- | :--- | :--- |
| **HDR / DV Fidelity** | 4K MKV Dolby Vision Profile 7 FEL + HDR10+ + HLG + AV1 10-bit | Apple TV switches HDMI mode accurately; macOS/SDR displays tone-map cleanly via BT.2390 / `libplacebo`; zero green/purple tint |
| **Object Audio** | E-AC-3 Atmos 5.1.2 + Blu-ray TrueHD Atmos + DTS:X | E-AC-3 Atmos passthrough on all builds; TrueHD/DTS:X height channels active on `WERK_UNRESTRICTED`, clean LPCM 7.1 on `WERK_STORE` |
| **Complex Subtitles** | Stylized anime ASS (`libass`), Blu-ray PGS, DVB broadcast subs, Dual Subs | Crisp rendering, zero dropped frames, HDR peak dimmed to `<= 200 nits`, survives PiP/AirPlay on Apple |
| **Live 1080i Sports** | `1080i25` / `1080i29.97` MPEG-TS football stream | Hardware bob deinterlacing outputs smooth `50p` / `59.94p` with zero combing artifacts |
| **Staged Failover** | Inject (a) HTTP `403`, (b) 4s packet freeze, (c) 8s blackhole | (a) `0 ms` instant backup swap; (b) silent reconnect holding last frame without black flash; (c) `6 s` backup swap + cooldown recorded |
| **Connection Guard** | Provider with `max_connections = 1` during rapid zapping & Multiview | Old socket torn down before new open; Multiview blocks 2nd slot on same provider and auto-picks backup provider |
| **Spoiler Mode** | Enabled during live match | Scores masked on Hub, Detail, Match Sheet, Live Activities, Widgets, Top Shelf, and Android Live Updates |
| **QR Pairing E2E** | Pair TV from phone over `werk-pair` relay | Relay sees ciphertext only; TV confirms `"Sign in as NAME on HOST?"`; credentials stored in Keychain / Keystore |

| **TV Hardware Media** | tvOS 27 Apple Account Link + QMS; Android TV 16 `MediaQualityManager` + Eclipsa Audio; Tizen `avplay`; webOS Luna + Magic Remote | Seamless profile sign-in, zero QMS black flash, hardware picture/audio profiles active, Magic Remote pointer never steals D-pad focus |
| **AI & Intents QA** | Apple App Intents Testing + Foundation Models Evaluations; Android `AppFunctions` + `Android MCP` | All voice/agent actions pass automated intent suites and strictly respect Spoiler Mode |

---

## 4. `// TODO [VERIFY_SDK]` Register

Coding agents MUST resolve these 6 marked SDK checks against live local toolchains before compiling the corresponding modules:
1. `01-design-system-and-tokens.md §3.2`: SwiftUI Liquid Glass modifier signatures (`.glassEffect(_:in:)`, `GlassEffectContainer`) in Xcode 27 / OS 26–27 SDK.
2. `04-playback-vod-and-live.md §2.1`: Exact SPM package trait syntax (`TrueHDObjectAudio`, `DTSXObjectAudio`) in `AetherEngine 7.83.1+` `Package.swift`.
3. `07-platform-integrations.md §1.2`: OS 27 View Annotations modifier names & `@AssistantIntent` / Entity Schema macros in Xcode 27 AppIntents SDK.
4. `07-platform-integrations.md §1.3`: `FoundationModels` availability on tvOS 27 and exact `LanguageModel` / Dynamic Profiles signatures in Xcode 27 SDK.
5. `07-platform-integrations.md §1.4`: Native macOS 27.3 ActivityKit Menu Bar `ActivityConfiguration` modifiers in Xcode 27 SDK.
6. `07-platform-integrations.md §2.2 & §2.3`: Final `androidx.appfunctions` (`@AppFunction`, `AppFunctionName`), Android 17 `Android MCP` manifest declarations, and `Notification.ProgressStyle` / `setRequestPromotedOngoing()` behavior on API 36/37.

---

## 5. Open Decisions Table (Operator Sign-Off Gate)

Please confirm or override these 7 decisions before launching Phase 1 implementation:

| # | Decision | Recommended Default | Alternatives / Trade-offs |
| :--- | :--- | :--- | :--- |
| **D1** | **Primary Apple Build Target** | **`WERK_UNRESTRICTED` first** (personal TestFlight + notarized macOS DMG with TrueHD/DTS:X traits), with `WERK_STORE` scheme maintained in parallel from Day 1 | `WERK_STORE` first (App Store review first, deferring `TrueHDObjectAudio`/`DTSXObjectAudio` traits) |
| **D2** | **Primary Android Build Target** | **`direct` APK first** (GitHub Release split APKs + Shield/Fire TV sideload), with `playStore` AAB flavor + 16 KB alignment enforced from Day 1 | `playStore` first (Play Console closed testing first, no self-updater) |
| **D3** | **Native Repo Location** | Two clean sibling repos outside AGPL `werk-aiostreams`: `~/Developer/werk-apple` and `~/Developer/werk-android`, consuming synced `tokens.json` v2 | Single non-AGPL monorepo `~/Developer/werk-native` containing `apple/` and `android/` (recommended if choosing Skip Fuse in **D7**) |
| **D4** | **Stale `werk-assets/tokens.json` Reconciliation** | Overwrite `werk-assets/tokens.json` to v2 (**Akzidenz-Grotesk Pro** + **ABC Diatype** + **ABC Diatype Mono** + `0.875rem`/`1rem`/`9999px` radii) matching `DESIGN.md` & `tokens.css` | Keep legacy `tokens.json` (contradicts `DESIGN.md` & live `werk-polish` CSS) |
| **D5** | **Cross-Platform E2E Sync Host** | Reuse existing Cloudflare Worker / KV infra (sibling to `werk-pair`) OR user's own AIOStreams `/Werk/Sync` endpoint | Apple CloudKit only in Phase 1 (deferring cross-platform Apple ↔ Android ↔ Web sync to Phase 2) |
| **D6** | **Phase 1 Execution Order** | **Track 1 (Week 1–2):** Build A P0 upgrades (`werk-polish`) + `tokens.json` v2 → **Track 2 (Parallel):** Build B (`werk-apple`) + Build C (`werk-android`) Phase 1 | Start Build B (Apple Native) immediately in parallel with Build A, deferring Build C until Build B reaches TestFlight |
| **D7** | **Android Architecture: Pure Kotlin vs. Skip Fuse Hybrid** | **Pure Kotlin 2.4+ for Build C** (zero cross-toolchain friction with Android 17 `AppFunctions`, `Android MCP`, `Room`, `Media3`, `Compose for TV`) | **Skip Fuse Hybrid** (`skiptools/skip` v1.9.22): share pure Swift 6.4 domain logic (`WerkCore`, `WerkProtocols`, `WerkSports`) natively on Android via Swift Android SDK, while still writing 100% native Kotlin Jetpack Compose / Compose for TV / Media3 UI (never `SkipUI` for TV/Player) |
