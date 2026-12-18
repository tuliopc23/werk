# 04 — Playback Engineering (VOD vs. Live/IPTV Separation)

> **Goal:** Specify a strict separation between **VOD Playback** (cinema fidelity: HDR/DV/Atmos/ASS/segments) and **Live/IPTV Playback** (sub-second zapping, bob deinterlacing, staged reconnect holding last frame, drift recovery, Multiview) behind one unified `PlaybackEngine` contract per native platform.

---

## 1. Shared `PlaybackEngine` Contract (Swift & Kotlin)

Both Build B (`WerkPlayback`) and Build C (`core/playback`) expose a single protocol/interface consumed by the Player UI so engine swaps (`AetherEngine` ↔ `mpv 0.42`, `Media3` ↔ `libmpv`) require zero UI changes:

```
PlaybackEngine
├── mode: .vod | .live(dvrWindowSeconds: Double?)
├── load(request: PlaybackRequest) async throws
│   ├── url: URL, headers: [String: String], backupURLs: [URL]
│   ├── startPositionMs: Int64, externalSubtitles: [SubtitleTrack]
│   ├── preferredAudioLangs: [String]  // default ["pt-BR", "pt", "en"]
│   └── preferredSubLangs: [String]
├── play() / pause() / seek(toMs:) / setRate(_:)
├── selectAudioTrack(id:) / selectSubtitleTrack(id:) / selectSecondarySubtitleTrack(id:)
├── setAudioDelayMs(_:) / setSubtitleDelayMs(_:)
├── setDeinterlaceMode(.auto | .bob | .off)
├── setAudioShaping(dialogueLift: Bool, nightMode: Bool, loudnessTargetLUFS: Double?)
├── stateStream: AsyncStream<PlaybackState> / StateFlow<PlaybackState>
└── telemetrySnapshot() -> PlaybackTelemetry
    (codec, container, resolution, fps, displayRefreshHz, hdrMode, audioCodec,
     audioChannels, bitrateKbps, bufferAheadMs, droppedFrames, ttffMs, engineName)
```

---

## 2. VOD Playback Architecture (Cinema Reference Fidelity)

### 2.1 Build B — Apple Native (`AetherEngine 7.83.1+` + Optional macOS `mpv 0.42`)
- **Primary Engine (`AetherEngine`):**
  - SPM: `.package(url: "https://github.com/superuser404notfound/AetherEngine", from: "7.83.1")`
  - Architecture: FFmpeg demux → VideoToolbox HW decode (with `dav1d`/`libavcodec` fallback) → `AVSampleBufferDisplayLayer` + `AVPlayer` HLS bridge for native HDR/DV/Atmos signaling.
  - **Lifecycle Rule:** Instantiate **one** `try AetherEngine()` instance per player session and present via `AetherPlayerSurface(engine:)`.
  - **HDR & Dolby Vision:** HDR10, HDR10+, HLG, Dolby Vision Profiles 5, 7 (FEL curve fold), 8, 20 (3D), and AV1 Profile 10. On tvOS, enable `matchContentEnabled = true` and follow AetherEngine's tvOS host setup so Apple TV switches HDMI output dynamically (HDR + Frame Rate + HDMI 2.1 QMS when supported).
  - **Audio Routing & Build Trait Matrix:**
    - `WERK_STORE`: Default traits. E-AC-3 Atmos passthrough untouched to HDMI eARC receivers & AirPods Spatial Audio; TrueHD/DTS-HD decoded to multichannel LPCM 7.1.
    - `WERK_UNRESTRICTED`: Enable SPM package traits `TrueHDObjectAudio` and `DTSXObjectAudio` for lossless height-channel spatial presentation via Apple APAC.
    - `// TODO [VERIFY_SDK]: Confirm exact SPM trait declaration syntax for TrueHDObjectAudio and DTSXObjectAudio in AetherEngine 7.83.1+ Package.swift before locking WerkApple Package.swift.`
  - **Audio Shaping & Upscaling:** Expose AetherEngine's opt-in `dialogueLift`, `nightMode`, EBU R128 loudness target, BT.2390 tone-mapping (for SDR displays), and automatic upscaling (SD MetalFX / 720p Lanczos / line-art anime scaler).
  - **Subtitles:** Embedded ASS (`libass`), PGS, DVB, DVD, teletext, closed captions, and external SRT/ASS/VTT — surviving PiP and AirPlay.
- **Optional macOS Power Engine (Phase 2, `WERK_UNRESTRICTED` only):**
  - Dynamically linked LGPL `libmpv 0.42.0` + `libplacebo` + `MoltenVK` inside a `CAMetalLayer` host view for users who want `gpu-next` custom shaders (Anime4K), `ewa_lanczossharp`, DV P7 FEL, and `mpv.conf` overrides.

### 2.2 Build C — Android & Android TV (`Media3 1.11.1` + Dynamic LGPL `libmpv` Fallback)
- **Primary Engine (`androidx.media3:media3-exoplayer:1.11.1`):**
  - Default for standard MP4/MKV/HLS/DASH VOD, HDR10/HDR10+/Dolby Vision (via Android `MediaCodec` + Display HDR capabilities), Dolby Atmos E-AC-3 JOC passthrough (`AudioTrack` IEC 61937 / direct offload), `experimentalSetDynamicSchedulingEnabled(true)`, and `MediaSessionService` (extending `LifecycleService`).
  - UI built with `media3-ui-compose` + `media3-ui-compose-material3`.
- **Automatic `libmpv` Fallback (Zero User Friction):**
  - Dynamically linked LGPL `libmpv.so` + `libass.so` + `libplacebo.so` compiled with `-Wl,-z,max-page-size=16384` (16 KB ELF alignment mandatory for Android 15+/API 36+).
  - Automatically selected when: (a) stream contains complex styled ASS/SSA anime subtitles (`libass` fidelity), (b) ExoPlayer raises `ERROR_CODE_DECODING_FAILED` / unsupported codec (e.g., Hi10P H.264, exotic MKV mux), or (c) user enables "Prefer MPV Engine" in Settings.
  - Uses mpv 0.42's **AAudio** backend (JNI-free low-latency audio) and `vo_gpu_next` with HDR subtitle peak dimming.
- **Auto Frame Rate (AFR) on Android TV:**
  - Use `Surface.setFrameRate(fps, FRAME_RATE_COMPATIBILITY_FIXED_SOURCE, CHANGE_FRAME_RATE_ONLY_IF_SEAMLESS)` on API 31+ (with user-opt-in `CHANGE_FRAME_RATE_ALWAYS` for non-QMS displays) and `Display.Mode` switching on API 24–30.

### 2.3 Shared VOD Features (All Builds)
- **Smart Track Selection Rules:** Auto-select audio matching user profile priority (`pt-BR` → `pt` → `en` → original language); auto-enable forced subtitles when audio ≠ primary language; remember per-series track overrides.
- **Audio Delay Offset:** Per-output-route persisted offset (`-500ms` to `+500ms` in `25ms` steps) keyed by Bluetooth device / HDMI sink ID.
- **Subtitles:**
  - On-device `libass` / PGS / VobSub rendering with **HDR OLED luminance dimming** (caps subtitle white peak to `~150–200 nits` in HDR/DV so white captions never blind viewers).
  - Live `±50ms` sync offset control.
  - **Dual Subtitles:** Simultaneous primary (bottom) + secondary (top, muted `#c8c4bb`) subtitle tracks for language learning.
  - **In-Player Subtitle Search:** Queries OpenSubtitles REST API, SubDL API, and connected Stremio subtitle addons using `imdb_id` + file hash/size.
- **Unified Media Segments (Skip Intro / Recap / Credits / Preview):**
  - Merge segment timestamps from: (1) Official Jellyfin `GET /MediaSegments/{itemId}`, (2) **IntroDB**, (3) **TheIntroDB**, and (4) **AniSkip** (keyed via `mal_id` from Canonical Cross-ID Graph).
  - Display a single Braun pill button (`Skip intro` / `Next episode`) with optional auto-skip per segment type.
- **Trickplay / BIF Scrubbing & T-30s Pre-Warm:**
  - Support Jellyfin Trickplay sprite sheets and `.bif` files for instant scrub thumbnails.
  - At `T-30s` before credits/end of episode, pre-resolve and warm the next episode's top stream URL (aligning with AIOStreams `Pre-cache Next Episode`).
- **SyncPlay / Watch Party:** Compatible with Jellyfin SyncPlay endpoints (`packages/server/src/routes/jellyfin/syncplay.ts`) + AES-GCM encrypted room sync.

---

## 3. Live TV / IPTV Playback Architecture (Broadcast Grade)

Live playback uses a dedicated pipeline tuned for zapping speed, interlaced broadcast sports, and unreliable IPTV edges:

1. **Sub-Second Fast Zapping:**
   - Pre-resolve HTTP `301`/`302` redirects and perform DNS + TLS pre-connect when a user highlights a channel in the EPG/list for `>= 250ms` (strictly respecting `max_connections` — HEAD/TCP pre-connect only, never opening a duplicate stream slot).
   - **2-Stage Adaptive Jitter Buffer:** Start playback at minimal `0.6s–1.0s` buffer for instant TTFF, then smoothly expand to `2.5s–4.0s` over the first 15 seconds if network jitter exceeds threshold.
   - `AetherEngine` live flags: `isLive = true`, `probesize` & `maxAnalyzeDuration` tuned down for MPEG-TS/HLS fast lock, `liveBlockingReload = true` for LL-HLS.
2. **Staged Reconnect & Failover State Machine (Unified Across Builds A, B, C):**
   - **Stage 0 (`0 ms` — Terminal Error):** HTTP `401`/`403`/`404`/`410`/`429`/`5xx`, invalid playlist, or hard EOF → immediately rotate to next ranked backup in the logical channel / sports match stack.
   - **Stage 1 (`3 s` stall — Silent In-Place Reconnect):** Hold the **last decoded video frame** on screen (zero black screen flash), pulse a tiny amber `#d99b26` status dot, and reconnect with exponential jitter.
   - **Stage 2 (`6 s` total stall — Backup Rotation):** Automatically switch to the next healthy backup stream (excluding streams on 5-minute cooldown in `stream_health`) and display a subtle toast.
   - **Stage 3 (All Backups Exhausted):** Show **Plain-Language Error Diagnostics** (mapping raw FFmpeg/ExoPlayer/HTTP codes to human causes: *"Provider max connections reached (403)"*, *"Channel stream offline (404)"*, *"DNS/ISP block suspected"*, *"Unsupported audio/video codec"*).
3. **Broadcast Sports Fidelity:**
   - **Hardware Bob Deinterlacing:** Automatic field-rate doubling (`1080i25 → 50p`, `1080i29.97 → 59.94p`) via `AetherEngine` `deinterlaceMode = .auto` / Media3 / `mpv` `bwdif` so live football motion is razor-sharp.
   - **Live-Edge Drift Recovery:** If player falls `> 4s` behind live edge after a brief hiccup, silently accelerate playback at `1.03x` with pitch correction until back at target latency.
   - **Audio & Captions:** Multi-audio live commentary switching, DVB/Teletext subtitle pages (`teletextPage`), and Background Audio-Only / PiP mode.
4. **Timeshift & Instant Replay:**
   - Local rolling ring buffer (configurable 15m–60m on Apple/Android/Desktop; `AetherEngine` `dvrWindowSeconds`) powering Pause Live TV, `-10s` / `-30s` instant goal replay, and Jump to Live.

---

## 4. Multiview (2-Up, 1+2, 2×2 & PiP) & Memory Budgets

| Layout | Target Platforms | Audio Focus Rule | Provider Connection Guard |
| :--- | :--- | :--- | :--- |
| **PiP (1+1)** | iOS, iPadOS, tvOS, macOS, Android, Android TV | Main canvas active; single tap swaps audio + video | Requires `active_streams + 1 <= source.max_connections` |
| **2-Up (Side-by-Side)** | iPadOS, tvOS, macOS, Android Tablet/TV, Desktop | Active tile framed with `2px` **Signal Orange `#e64415`** border; single tap/OK shifts audio focus instantly | Blocks adding a stream from a provider already at `max_connections`; offers alternate provider backup automatically |
| **1+2 & 2×2 Quad** | Apple TV 4K (tvOS 26/27), macOS, iPad Pro, NVIDIA Shield / Android TV (4GB+ RAM), Desktop | Same Signal Orange audio focus; muted tiles decode video-only (audio pipeline suspended to save CPU/DSP) | Hard cap: max 2 tiles on `<3GB` RAM devices; max 4 tiles on `>=4GB` RAM devices; auto-selects lower-bitrate HLS variant for muted sub-tiles when available |

---

## 5. Telemetry HUD ("Stats for Nerds")
Toggled via `I` / `Info` / Player Menu; renders as a compact, semi-transparent Braun Matte Carbon card using `ABC Diatype Mono` (`tabular-nums`):
- **Engine:** `AetherEngine 7.83` / `Media3 1.11` / `mpv 0.42`
- **Video:** Codec, Profile/Level, Resolution, Source FPS vs. Display Hz, Color Space (`DV P7 FEL` / `HDR10+` / `SDR`), Deinterlace state
- **Audio:** Codec, Layout (`E-AC-3 JOC 5.1.2 Atmos` / `TrueHD APAC`), Output Route, Sync Offset (`ms`)
- **Network & Health:** Bitrate, Buffer Ahead (`s`), TTFF (`ms`), Dropped Frames, Active Failover Slot (`1 / 4`), Provider Connection Slots (`1 / 2`)
