# 00 — Master Architecture, Fork vs. Clean-Room & Module Topology

> **Goal:** Define the exact multi-platform system topology, license-safe repository boundaries, build variants (`WERK_UNRESTRICTED` vs `WERK_STORE`, `DIRECT_APK` vs `PLAY_STORE`), and SPM/Gradle/Workspace module graphs so all three builds share identical domain semantics without half-baked wrappers or license conflicts.

---

## 1. System Topology (3 First-Class Client Builds + Shared Edge/Server)

```
                         ┌───────────────────────────────────────────────┐
                         │      Source-Agnostic Media & Data Plane       │
                         │  • Jellyfin 10.11+ Servers (Official OpenAPI) │
                         │  • AIOStreams / Stremio Addons (Manifest v3)  │
                         │  • IPTV (Xtream, M3U8, XMLTV, HDHomeRun)      │
                         │  • Sports (ESPN resilient proxy /Werk/Sports) │
                         │  • Trackers (Simkl, Refract, MDBList, Trakt,  │
                         │              AniList) & Segments (IntroDB,    │
                         │              TheIntroDB, AniSkip)             │
                         └──────────────────────┬────────────────────────┘
                                                │
                 ┌──────────────────────────────┼──────────────────────────────┐
                 ▼                              ▼                              ▼
  ┌─────────────────────────────┐ ┌──────────────────────────────┐ ┌──────────────────────────────┐
  │ BUILD A: werk-aiostreams    │ │ BUILD B: Werk Apple Native   │ │ BUILD C: Werk Android & TV   │
  │ (Enhanced Fork — AGPL-3.0)  │ │ (Clean-Room — Proprietary /  │ │ (Clean-Room — Proprietary /  │
  │ • Hosted Web (Fastly)       │ │  Commercial Safe)            │ │  Commercial Safe)            │
  │ • LG webOS (.ipk)           │ │ • iOS 26/27 & iPadOS 26/27   │ │ • Android Phones & Tablets   │
  │ • Samsung Tizen (.wgt)      │ │ • tvOS 26/27                 │ │ • Android TV / Google TV /   │
  │ • Alt Desktop (Rust+mpv)    │ │ • macOS 27.3+                │ │   NVIDIA Shield              │
  │ • Alt Android WebView       │ │ • visionOS 26/27 (Phase 2)   │ │ • Direct APK + Play Store    │
  └─────────────────────────────┘ └──────────────────────────────┘ └──────────────────────────────┘
                 │                              │                              │
                 └──────────────────────────────┴──────────────────────────────┘
                                                │
                          Shared Canonical Contracts (Repo-Synced)
                          • werk-assets/tokens.json (Design Token Contract v2)
                          • Werk Sports JSON Schema (/Werk/Sports/*)
                          • E2E Encrypted Sync & QR Pairing Protocol (AES-256-GCM)
                          • Canonical Cross-ID & Curation Diff-Overlay Schema
```

---

## 2. Fork vs. Clean-Room Decision Matrix & License Audit

### License Audit of Candidate Baselines & Core Dependencies

| Component / Baseline | License | Commercial / App Store / Play Store Safe? | Architectural Verdict |
| :--- | :--- | :--- | :--- |
| `tuliopc23/werk-aiostreams` (fork of `Viren070/AIOStreams`) | **AGPL-3.0-only** | **No** for closed-source distribution; **Yes** as open-source fork | **KEEP & UPGRADE (Build A).** Primary target for Tizen, webOS, Web, and Alt Desktop. Never import code from this repo into Build B or Build C. |
| `superuser404notfound/AetherEngine` (`7.83.1+`) | **LGPL-3.0 + App Store Exception** | **Yes** (dynamic XCFramework or App Store Exception compliance + LGPL notices) | **ADOPT (Build B Core Playback).** Eliminates years of FFmpeg/VideoToolbox/HDR/DV/Atmos/HLS-bridge engineering. |
| `pointfreeco/sqlite-data` (`1.13.0+`) + GRDB | **MIT** | **Yes** | **ADOPT (Build B Storage/FTS5/CloudKit).** |
| `kean/Nuke` (`14.0.0`) | **MIT** | **Yes** | **ADOPT (Build B Image Pipeline).** |
| `jellyfin/jellyfin-sdk-swift` (`3.3.0`) | **MIT** | **Yes** | **ADOPT (Build B Jellyfin OpenAPI Client).** |
| `mpv` (`0.42.0`) | **GPL-2.0+ / LGPL-2.1+** (build flag `--enable-lgpl`) | **Yes** if built with `--enable-lgpl` and dynamically linked (`libmpv.dylib` / `libmpv.so`) | **ADOPT** as LGPL-2.1+ dynamic library for macOS Power Engine (Build B Phase 2) and Android fallback engine (Build C). |
| `androidx.media3` (`1.11.1`), `androidx.tv` (`1.1.0`), `coil` (`3.7.0`), Room | **Apache-2.0** | **Yes** | **ADOPT (Build C Core).** |
| `jellyfin/jellyfin-sdk-kotlin` (`1.9.4+`) | **MIT** | **Yes** | **ADOPT (Build C Jellyfin OpenAPI Client).** |
| Existing OSS Jellyfin/IPTV clients (Swiftfin, Findroid, Wholphin) | **MPL-2.0 / GPL-3.0** | Swiftfin (MPL-2.0) / Findroid (GPL-3.0) carry rigid Jellyfin-only assumptions and UI debt | **REJECT FORKING.** None natively unify Stremio/AIOStreams + Xtream/M3U + Sports Center + Braun UI; retrofitting costs more than clean-room over `AetherEngine` / `Media3`. |
| **Skip (`skiptools/skip` v1.9.22 — Skip Fuse + SkipUI)** | **Apache-2.0** (free & OSS) | **Yes** | **EVALUATED — HYBRID OPTION ONLY.** `SkipUI` (SwiftUI → Compose transpiler) is **rejected for Android TV & Player UI** because it does not natively target `androidx.tv:tv-material:1.1.0`, `Media3` Compose, `libmpv` JNI, or Android 17 `AppFunctions`/`MediaQualityManager`. **However, `Skip Fuse` (native Swift SDK for Android) is a viable optional accelerator** to write pure non-UI domain logic (`WerkCore`, `WerkProtocols`, `WerkSports` 4-signal matcher, ΔE≥22 solver, E2E sync) **once in Swift 6.4** and call it from a 100% native Kotlin Jetpack Compose / Compose for TV UI. See **Open Decision D7**. |

### Final Decision Gate
1. **Build A (`werk-aiostreams`):** Keep and upgrade in `tuliopc23/werk-aiostreams` (`werk-polish` → `werk`). First-class Smart TV (Samsung Tizen, LG webOS, Vega OS web fallback), Web, and Alt Desktop target.
2. **Build B (`werk-apple`):** **Clean-room** native Swift 6.4 / SwiftUI 27 (fallback OS 26) workspace built on `AetherEngine` + `SQLiteData` + `Nuke 14` + `jellyfin-sdk-swift`. Zero WebViews, zero AGPL code.
3. **Build C (`werk-android`):** **Clean-room** native Kotlin 2.4+ / Jetpack Compose (Material 3 Expressive + Compose for TV `1.1.0`, targeting API 37 / Android 17 with fallback to API 36 / minSdk 24) built on `Media3 1.11.1` + dynamic 16 KB aligned LGPL `libmpv` + Room/SQLite FTS5 + `Coil 3.7.0` (`HttpEngine`) + `jellyfin-sdk-kotlin`. Optionally consumes shared Swift 6.4 domain modules via **Skip Fuse** if operator approves **D7**; otherwise 100% pure Kotlin. Replaces WebView-based `packages/android` as the flagship Android/TV experience.

---

## 3. Repository & Module Graphs

### 3.1 Build A: `tuliopc23/werk-aiostreams` (Existing Monorepo)
```
packages/
├── core/src/
│   ├── sports/          # ESPN resilient adapter, 4-signal matcher, catalog, service
│   ├── iptv/            # [NEW] Streaming M3U8/XMLTV parser + SQLite WAL store
│   ├── jellyfin/        # Live TV, DTOs, images, segments
│   └── db/              # better-sqlite3 / pg repositories
├── server/src/routes/jellyfin/
│   ├── sports.ts        # /Werk/Sports/* (8 routes + stale metadata)
│   └── media-image.ts   # [NEW] /Werk/Media/Image universal proxy + ThumbHash
├── web/src/
│   ├── lib/store/       # [NEW] TieredStore (Memory + IndexedDB + localStorage)
│   ├── lib/playback/    # Staged failover state machine (replacing STALL_MS=15_000)
│   ├── features/live-tv/# Virtualized 2D EPG, FeedFailover v2, remote ergonomics
│   ├── features/sports/ # Hub, Match Sheet drawer, One-Tap Feed Switcher, Spoiler Mode
│   └── styles/werk/     # Canonical CSS override layer (html [data-ui='...'])
├── desktop/             # Rust tao/wry + libmpv 0.42 gpu-next (macOS/Win/Linux)
├── smart-tv/            # LG webOS (.ipk) & Samsung Tizen (.wgt) packager
└── fastly/              # Fastly Compute hosting (werk-web)
```

### 3.2 Build B: `werk-apple` (Swift 6.4 Multi-Platform SPM + Xcode 27 Workspace)
```
WerkApple/
├── Werk.xcodeproj                 # App targets: iOS, iPadOS, tvOS, macOS, visionOS (Phase 2)
│                                  # Extensions: WerkWidgets, WerkLiveActivities, WerkTopShelf, WerkIntents
└── Packages/
    ├── WerkDesignSystem/          # Generated from tokens.json: colors, Akzidenz/Diatype, Liquid Glass modifiers, 3x3 Mark
    ├── WerkCore/                  # Domain models, Canonical Cross-ID Graph, Settings, E2E Crypto (CryptoKit AES-GCM)
    ├── WerkStorage/               # Point-Free SQLiteData (@Table), GRDB migrations, FTS5 search, CloudKit SyncEngine
    ├── WerkNetworking/            # URLSession HTTP/3, retry/proxy middleware, Nuke 14 pipeline + ThumbHash + logo normalizer
    ├── WerkProtocols/             # jellyfin-sdk-swift 3.3+, Stremio/AIOStreams client, Xtream, streaming M3U/XMLTV, HDHomeRun, Trackers
    ├── WerkSports/                # /Werk/Sports/* & direct resilient ESPN client, 4-signal matcher, ΔE≥22 color solver
    ├── WerkPlayback/              # PlaybackEngine protocol, AetherEngine 7.83+ adapter, staged Live reconnect, Media Segments, optional macOS mpv 0.42 bridge
    └── WerkFeatures/              # SwiftUI feature modules: Home, Detail, LiveTV+EPG, Multiview, Sports+MatchSheet, Search, PlayerHUD, Pairing, Settings
```

### 3.3 Build C: `werk-android` (Kotlin 2.4+ / Gradle 9.4+ Multi-Module Project)
```
WerkAndroid/
├── app-mobile/                    # Phone & Tablet entry (Material 3 adaptive NavigationSuiteScaffold, PiP, Live Updates)
├── app-tv/                        # Android TV / Google TV entry (androidx.tv:tv-material 1.1.0, TV Channels, D-pad focus)
├── core/
│   ├── designsystem/              # Generated from tokens.json: Material 3 + TV Material themes, Akzidenz/Diatype, 3x3 Mark
│   ├── model/                     # Domain models, Canonical Cross-ID Graph, Curation Diff-Overlay
│   ├── database/                  # Room + SQLite WAL + FTS5 (unicode61 remove_diacritics 2), migrations
│   ├── network/                   # OkHttp 5.5+ (HTTP/3 Cronet optional), Coil 3.7.0 + ThumbHash, E2E sync crypto
│   ├── protocols/                 # jellyfin-sdk-kotlin 1.9.4+, Stremio/AIOStreams, Xtream, streaming M3U/XMLTV, HDHomeRun, Trackers
│   ├── sports/                    # Resilient ESPN / /Werk/Sports/* client, 4-signal matcher, ΔE≥22 color solver
│   └── playback/                  # PlaybackEngine interface, Media3 1.11.1 ExoPlayer + dynamic LGPL libmpv (16 KB aligned .so) fallback, AFR, Segments
└── feature/
    ├── home/                      # Rule-based Home rows, Continue Watching, Release Calendar
    ├── detail/                    # Canonical Multi-Source Title Page, Smart Auto-Play
    ├── livetv/                    # Virtualized 2D EPG, channel zapping, Multiview, catch-up
    ├── sports/                    # Sports Hub, In-Player Match Sheet, One-Tap Feed Switcher
    ├── player/                    # Shared VOD/Live HUD, Dual Subtitles, Telemetry HUD, Diagnostics
    ├── search/                    # Instant local FTS5 + parallel remote federated search
    └── onboarding/                # QR Phone-to-TV pairing, Profiles, PIN lock, Settings
```

---

## 4. Build Variants, Compile-Time Traits & Store Compliance

### 4.1 Apple Build Variants (`WERK_UNRESTRICTED` vs `WERK_STORE`)

| Capability | `WERK_UNRESTRICTED` (Personal / TestFlight / Direct macOS DMG) | `WERK_STORE` (Apple App Store) |
| :--- | :--- | :--- |
| **Swift Compiler Flag** | `-DWERK_UNRESTRICTED` | `-DWERK_STORE` |
| **AetherEngine SPM Traits** | `TrueHDObjectAudio`, `DTSXObjectAudio` enabled | Default traits only (E-AC-3 Atmos passthrough; lossless TrueHD/DTS-HD decoded to LPCM 7.1) |
| **macOS `mpv 0.42` Power Engine** | Enabled (bundled LGPL `libmpv.dylib` + `libplacebo` + `MoltenVK`) | Disabled (App Sandbox / App Store uses `AetherEngine` only) |
| **External Addon / Source Setup** | Full Stremio/AIOStreams manifest URL, Jellyfin, Xtream, M3U, XMLTV, HDHomeRun | Identical source-agnostic BYO server/playlist flows (zero preconfigured scrapers or public playlists; App Store Guideline 5.2 compliant) |
| **Direct Torrent / P2P Engine** | **None** (100% source-agnostic HTTP/HLS/DASH/SMB player) | **None** |
| **Distribution** | TestFlight, Developer ID notarized DMG (macOS), AltStore PAL / Enterprise | App Store Connect (iOS, iPadOS, tvOS, macOS, visionOS) |

### 4.2 Android Build Variants (`direct` vs `playStore` Gradle Product Flavors)

| Capability | `direct` (GitHub Release APK / Sideload / Shield) | `playStore` (Google Play AAB) |
| :--- | :--- | :--- |
| **Packaging** | Split APKs (`arm64-v8a`, `armeabi-v7a`, `x86_64`) + `update.json` | Universal `.aab` (16 KB ELF page-aligned `.so` verified) |
| **Self-Updater** | Enabled (GitHub Release check + `REQUEST_INSTALL_PACKAGES`) | Stripped completely (Play Store policy) |
| **Playback Engines** | `Media3 1.11.1` + dynamic LGPL `libmpv` fallback | `Media3 1.11.1` + dynamic LGPL `libmpv` fallback (Play-safe, 16 KB aligned) |
| **Target SDK** | `targetSdk = 36`, `compileSdk = 37`, `minSdk = 24` | `targetSdk = 36`, `compileSdk = 37`, `minSdk = 24` |

### 4.3 Mandatory LGPL & Store Compliance Checklist
- [ ] **Zero AGPL Code in Native Clients:** Automated CI/script check verifies neither `WerkApple` nor `WerkAndroid` imports or copies files from `tuliopc23/werk-aiostreams`.
- [ ] **LGPL-3.0 / LGPL-2.1+ Attribution:** Settings → App → Open Source Licenses displays full license texts and upstream source links for `AetherEngine` (LGPL-3.0 + App Store Exception), `FFmpeg` (LGPL build, `--disable-gpl`), `libmpv` (LGPL build), `libass`, and `libplacebo`.
- [ ] **Dynamic Linking for LGPL Native Libs:** `libmpv.so` on Android and `libmpv.dylib` on macOS are dynamically linked; `AetherEngine` is linked as an XCFramework complying with its App Store Exception.
- [ ] **Zero Pre-Loaded Media:** Fresh install opens to an empty, source-agnostic onboarding screen (Connect Server / Add Playlist / Pair from Phone) with zero hardcoded URLs or copyright-infringing defaults.
- [ ] **No Private Apple APIs in `WERK_STORE`:** `otool` / App Store validation check ensures zero private framework symbols in `WERK_STORE` archives.
