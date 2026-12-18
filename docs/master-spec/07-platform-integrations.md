# 07 — Native Platform Integrations, Maximum TV Builds & Companion DVR

> **Goal:** Push **Build B (Apple iOS/iPadOS/macOS/tvOS 27 with fallback to 26)**, **Build C (Android 17 / API 37 & Android TV 16/17 with fallback to API 36 / minSdk 24)**, and **Build A Smart TVs (Samsung Tizen, LG webOS, Fire TV)** to the absolute bleeding edge of late-2026 platform capabilities.

---

## 1. Build B — Apple OS 27 (Fallback to OS 26) Native Integrations (`WerkApple`)

**Deployment Policy:** Build with **Xcode 27 / Swift 6.4** targeting **iOS 27, iPadOS 27, macOS 27.3+, tvOS 27** as primary HIG & API targets, with `@available(iOS 27, macOS 27, tvOS 27, *)` feature gates falling back cleanly to **OS 26** minimum deployment.

### 1.1 SwiftUI 27+ & Swift 6.4 Modernization
- **Liquid Glass (OS 26/27):** Apply native Liquid Glass refraction to floating tab bars, sidebars, toolbars, and video-first player HUD overlays (keeping video unobstructed during seek, sleep timer, audio shaping, and Match Sheet interactions). Keep poster grids and EPG cells on solid Braun Matte Carbon (`#141413`) / Surface (`#1b1b19`) for maximum contrast and 120Hz ProMotion performance.
- **New OS 27 SwiftUI APIs (gated `@available(..., 27, *)`):**
  - `.reorderable()` on custom Home rows, Favourite Channels, and Multi-Provider failover priority lists.
  - `.swipeActionsContainer()` on channel lists, Watchlist rows, and downloads outside standard `List`.
  - `ReadableDocument` / `WritableDocument` (replacing deprecated `ReferenceFileDocument`) for exporting/importing Werk E2E sync backups and M3U/curation overlays.
  - `UIScene.extendStateRestoration()` / `completeStateRestoration()` to preserve active player position and EPG scroll state across iPhone Mirroring and background suspension.
- **Swift 6.4 Language Features:** `async`/`await` inside `defer` (clean deterministic release of IPTV `ConnectionLeaseManager` sockets), `Span` & `InlineArray` for zero-copy M3U/XMLTV/ThumbHash byte parsing, and strict concurrency (`Zero data-race errors`).
- **App Store 2026 Compliance:** Integrate `DeclaredAgeRange` & `PermissionKit` for Kids Mode / PIN-locked groups.

### 1.2 Siri AI, App Intents 27 & Spotlight Semantic Indexing (`WerkIntents`)
- **Entity Schemas → Spotlight Semantic Index:** Register `WerkTitleEntity`, `WerkChannelEntity`, `WerkMatchEntity`, and `WerkTeamEntity` with OS 27 Entity Schemas so Spotlight and Siri index Werk's local library, live channels, and followed sports fixtures with direct app attribution.
- **Intent Schemas (Zero Hardcoded Phrases):** Adopt official App Intents schemas so Siri understands natural-language requests across languages/dialects (*"Play Arsenal on Werk"*, *"Resume Severance"*, *"Switch to SporTV 4K"*, *"What's the Arsenal score in Werk?"* — strictly respecting Spoiler Mode).
- **View Annotations API (OS 27):** Annotate active SwiftUI Player, Detail, and Match Sheet views with their bound entities so users can speak conversationally about what is onscreen (*"Switch to a 4K backup feed for this match"*, *"Add this team to favorites"*, *"Who directed this movie?"*).
- **App Intents Testing Framework (OS 27):** Validate every Siri/Spotlight pathway in CI through real system intent pathways without flaky UI automation.
- `// TODO [VERIFY_SDK]: Verify exact OS 27 View Annotations modifier names and @AssistantIntent / Entity Schema macro signatures in Xcode 27 AppIntents SDK headers.`

### 1.3 Foundation Models Framework 27 (On-Device + Pluggable LLM + PCC)
- **Strict Opt-In & Privacy-First:** Gate with `#if canImport(FoundationModels)` and degrade gracefully on unsupported hardware.
- **Pluggable `LanguageModel` Protocol (OS 27):** Default to Apple's on-device Foundation Model; allow optional user-configured cloud providers (Claude, Gemini, or any `LanguageModel`-conforming adapter) or Apple Private Cloud Compute (free quota under App Store Small Business Program <2M first-time downloads).
- **Dynamic Profiles & Multimodal Tools:**
  - Natural-language local library query compiler (*"90s Brazilian films under 2 hours in my library"* → structured SQLite FTS5 query).
  - Spoiler-free previous-episode recap generator from local metadata.
  - Multimodal Vision OCR/barcode tool for scanning TV pairing codes or physical Blu-ray barcodes directly into the library.
- **Evaluations Framework (OS 27):** Add automated prompt evaluation suites testing query-compiler accuracy and zero-spoiler compliance before release.
- `// TODO [VERIFY_SDK]: Confirm FoundationModels availability on tvOS 27 and exact Dynamic Profiles / LanguageModel protocol signatures in Xcode 27 SDK headers.`

### 1.4 Widgets, Control Center & ActivityKit Live Activities
- **ActivityKit Live Activities (iOS Lock Screen, Dynamic Island & macOS 26/27 Menu Bar):**
  - Live Match Tracker (team crests, match clock, score — masked as `ARS v MCI · Live` when Spoiler Mode is ON) + deep-link to live stream or Match Sheet.
  - Surfaces on macOS Menu Bar via iPhone Continuity AND native macOS 27.3 Menu Bar ActivityKit support.
  - `// TODO [VERIFY_SDK]: Verify native macOS 27.3 ActivityKit Menu Bar ActivityConfiguration modifiers in Xcode 27 macOS 27.3 SDK headers.`
- **WidgetKit Interactive Widgets (iOS, iPadOS, macOS):**
  - *Up Next / Continue Watching* (1-tap resume), *Matchday Live* (followed teams + Spoiler lock toggle), *Quick Tune* (top 4 favourite live channels).
- **Control Center `ControlWidget` (iOS/iPadOS/macOS):** Instant toggles for **Spoiler Mode** and **Resume Last Channel**.

---

## 2. Build C — Android 17 (API 37, Fallback API 36 / minSdk 24) Native Integrations (`WerkAndroid`)

**Deployment Policy:** 100% **Compose-First** (per Google I/O 2026: legacy Views are in maintenance mode), `compileSdk = 37`, `targetSdk = 36` (ready for `37` opt-in), `minSdk = 24`, Kotlin `2.4.21+`, Gradle `9.4.1+`.

### 2.1 Material 3 Expressive & Mandatory Adaptive-First Large Screens
- **Material 3 Expressive (`androidx.compose.material3`):** Richer motion springs, expressive typography scale mapped from `tokens.json` v2 (Akzidenz + Diatype + Signal Orange `#e64415`), and Compose 1.11/1.12 adaptive primitives (`FlexBox`, `Grid`, `MediaQuery`, `Styles`).
- **API 37 Mandatory Adaptive-First Standard:** Full orientation and dynamic resizing support across phones, foldables, tablets, Desktop Windowing, and **Android 17 App Bubbles / Bubble Bar** via `NavigationSuiteScaffold` + `WindowSizeClass` (zero portrait-locked activities).
- **API 37 Performance:** Leverage Android 17's lock-free `MessageQueue` for jank-free 120Hz EPG scrolling and faster cold start; enforce 16 KB ELF page alignment on all native `.so` libraries (`libmpv`, `ffmpeg`, `libass`).

### 2.2 Gemini AI Integration: `AppFunctions` & `Android MCP` (API 36/37)
- **`androidx.appfunctions` (Android 16+ / 17):** Expose typed Werk functions directly to Gemini and system AI agents:
  - `playMedia(query, canonicalId?)`
  - `tuneLiveChannel(channelNameOrNumber)`
  - `getLiveMatchStatus(teamName)` (honors Spoiler Mode)
  - `toggleSpoilerMode(enabled)`
- **`Android MCP` (Android 17 / API 37):** Register Werk's read-only library/EPG/sports query surface via Android 17's native Model Context Protocol bridge so on-device Gemini agents can search the user's local FTS5 catalog and launch streams safely.
- `// TODO [VERIFY_SDK]: Verify final androidx.appfunctions stable annotation signatures (@AppFunction, AppFunctionName) and Android 17 Android MCP manifest declarations against API 37 SDK.`

### 2.3 Live Updates, Glance Widgets & PiP
- **Android 16/17 Live Updates (Promoted Ongoing Notifications):** Publish live followed sports matches using `Notification.ProgressStyle` + `setRequestPromotedOngoing(true)` so live match clocks/scores appear in the status bar chip and lock screen (respecting Spoiler Mode).
  - `// TODO [VERIFY_SDK]: Verify Notification.ProgressStyle and setRequestPromotedOngoing() behavior across API 36/37 OEM targets.`
- **Jetpack Glance Widgets (`androidx.glance:glance-appwidget`):** Native Braun-styled Compose widgets for *Continue Watching*, *Today's Sports Fixtures*, and *Favourite Channels*.
- **Seamless PiP & MediaSession:** `PictureInPictureParams` with `setAutoEnterEnabled(true)` (API 31+), `setSourceRectHint`, custom `RemoteAction` controls (Play/Pause, Switch Feed, ±10s), backed by `Media3 1.11.1` `MediaSessionService` (extending `LifecycleService`).

---

## 3. Maximum TV Builds Specification (tvOS, Android TV & Smart TVs)

TV is Werk's flagship living-room battleground. Every TV target is engineered to push hardware video, audio, and 10-foot ergonomics to its ceiling:

### 3.1 Apple TV — tvOS 26/27 Maximum Spec (Build B)
- **Liquid Glass Video-First Chrome:** Translucent floating top tab bar and Liquid Glass playback HUD keeping 4K HDR video completely centered while adjusting sleep timer, audio shaping, In-Player Match Sheet, or Feed Switcher.
- **Zero-Friction Auth:** Adopt **tvOS 26+ Apple Account Sign-In Linking API** (binds Werk session to the Apple TV user profile so switching household profiles or setting up a new Apple TV signs in automatically) alongside QR Phone-to-TV Pairing.
- **Reference Display & Audio Pipeline (`AetherEngine 7.83.1+`):**
  - Automatic HDMI **Match Dynamic Range** (HDR10, HDR10+, HLG, DV P5/P7 FEL/P8, AV1 P10) & **Match Frame Rate** with **HDMI 2.1 QMS** awareness (zero black-screen flicker on QMS TVs).
  - E-AC-3 Atmos passthrough to eARC receivers, AirPods Spatial Audio, and **permanent AirPlay speaker routing** (tvOS 26+); `WERK_UNRESTRICTED` enables lossless TrueHD Atmos (`TrueHDObjectAudio`) & DTS:X (`DTSXObjectAudio`) APAC spatial audio.
- **10-Foot Living-Room Polish:**
  - `TVTopShelfSectionedContent` (Row 1: Live Matches & Continue Watching, Row 2: Favourite Live Channels).
  - Native **tvOS Picture-in-Picture** (watch a live match in corner PiP while browsing EPG or Sports standings) + **Multiview** (2-up, 1+2, 2×2 on Apple TV 4K).
  - **Siri Remote Clickpad:** Circular/swipe precision scrubbing with live Trickplay/BIF thumbnails, `Play/Pause` long-press → Quick Audio/Subtitles, `Back` → exact focus restoration.

### 3.2 Android TV 16/17 & Google TV Maximum Spec (Build C)
- **100% Compose for TV (`androidx.tv:tv-material:1.1.0`, `androidx.tv:tv-foundation:1.0.0`):** Zero Leanback, zero `AndroidView` UI chrome; 48dp/27dp overscan safe margins, `focusRestorer()` on every rail and virtualized 2D EPG grid, crisp `2.dp` focus rings.
- **Android 16/17 for TV Hardware Media APIs:**
  - **`MediaQualityManager` (Android 16 for TV):** Query and signal hardware picture quality profiles (Cinema / Filmmaker Mode for VOD, Sports / Low-Latency deinterlaced profile for Live Sports) on certified Android TV 16+ hardware.
  - **Platform Eclipsa Audio (IAMF) & H.266 (VVC):** Support Android 16/17's native Eclipsa Audio spatial codec and H.266 VVC hardware decoding alongside Dolby Atmos E-AC-3 JOC, TrueHD/DTS:X passthrough, and **64-bit ARM64** (`arm64-v8a`, 16 KB page-aligned) native binaries.
  - **HDMI 2.1 QMS, Seamless AFR & HDMI-CEC:** Use `Surface.setFrameRate(fps, FRAME_RATE_COMPATIBILITY_FIXED_SOURCE, CHANGE_FRAME_RATE_ONLY_IF_SEAMLESS)` (API 31+, with optional non-seamless toggle) and leverage Android 16 TV's improved HDMI-CEC reliability for AVR volume/power sync.
- **Dual Native Playback Engine:** `Media3 1.11.1` (`media3-ui-compose-material3`, `experimentalSetDynamicSchedulingEnabled(true)`, HLS location fallback) + automatic **16 KB aligned LGPL `libmpv`** fallback for complex ASS anime and exotic MKV streams (with AAudio low-latency output and `bwdif` 1080i→50p/59.94p sports deinterlacing).
- **Google TV Discovery & AI:**
  - **Watch Next (`androidx.tvprovider:1.1.0`)** + optional **Preview Channels** (Werk Live Sports & Favourite Channels).
  - **TV Input Framework (TIF) (Phase 2):** Optional tuner registration so Werk IPTV channels appear directly inside Google TV's native Live tab.
  - **Gemini on Google TV / `AppFunctions`:** Voice search and direct playback control via Android 16/17 `AppFunctions` + Global Search `ContentProvider` backed by local FTS5.
  - **Android TV PiP & Multiview:** Corner PiP while browsing EPG; 2-up / 2×2 Multiview on 4GB+ devices (NVIDIA Shield, high-end Google TVs).

### 3.3 Other Smart TV Builds Maximum Spec (Build A — `packages/smart-tv`)
- **Samsung Tizen (`werk-tizen-*.wgt`, 2020 `dist-legacy` through Tizen 8/9):**
  - Native **`webapis.avplay`** hardware pipeline for 4K HDR10+, HEVC, and raw MPEG-TS IPTV (bypassing browser MSE codec/memory ceilings) with automatic fallback to `hls.js` / HTML5 `<video>`.
  - Register full remote key batch via `tizen.tvinputdevice.registerKeyBatch(['ChannelUp', 'ChannelDown', 'MediaPlayPause', 'MediaFastForward', 'MediaRewind', 'Info', 'ColorF0Red', 'ColorF1Green', 'ColorF2Yellow', 'ColorF3Blue'])` — mapping `Info` → Match Sheet/Telemetry HUD, `Red` → Spoiler Mode toggle, `Green` → Feed Switcher.
  - Enforce `data-perf='lite'`, bounded 4-decode image pool, and zero `oklch()`/`color-mix()` (`scripts/werk/check.sh`).
- **LG webOS (`werk-webos-*.ipk`, webOS 5 through webOS 25/26):**
  - Query hardware HDR/Dolby Vision/UHD capabilities via **Luna Service API** (`webOS.service.request('luna://com.webos.service.config/getConfigs', ...)`).
  - **Magic Remote Hybrid Reconciliation:** Detect `cursorStateChange` events so D-pad navigation locks focus rings cleanly without phantom hover steals from an idle Magic Remote pointer, while pointer movement smoothly activates hover targets.
  - Enforce `dist-legacy` compatibility for 2020 LG OLED/NanoCell sets and `dist-standalone` for modern webOS.
- **Amazon Fire TV:**
  - **Fire OS (Android-based Fire TV Stick 4K Max / Cube):** First-class support via **Build C (`direct` APK)** with automatic sideload/update support.
  - **Vega OS (Linux-based newer Fire TV devices):** Served via **Build A** standalone web/PWA runtime (zero native rewrite until Amazon opens full third-party Vega native media SDKs).

---

## 4. Phase 2 — Optional Companion DVR & Remux Daemon (`werk-dvr`)

Lightweight self-hosted **Go or Rust** single-binary daemon (Docker / macOS / Linux / NAS) speaking an OpenAPI 3.1 REST + SSE contract to Builds A, B, and C:
- **Scheduled & Overtime-Aware Sports Recordings:** EPG-triggered recording with pre/post padding (`-2m / +10m`, auto-extended when `/Werk/Sports` reports live overtime/extra time).
- **Zero-Reencode Remuxing (`ffmpeg -c copy`):** MPEG-TS / HLS → seekable fragmented MP4 / MKV with near-zero CPU usage.
- **Watch-In-Progress:** Growing HLS playlists allow chase-play from kickoff while recording.
- **Comskip EDL Markers:** Emits standard Jellyfin Media Segment JSON (`Commercial` / `Halftime`) for 1-tap skip.
- **Shared Connection Lease Coordination:** Coordinates provider `max_connections` across live clients and active DVR tuners.
