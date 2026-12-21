# Werk Native Samsung Tizen 5.5+ Port — Phased Execution Roadmap

This roadmap sequences delivery from **Gate 0 (Scaffolding & Q60 Hardware Smoke Test)** through **Production Release**, retiring every ARMv7 / Linux `4.1.10` / GLES2 / `Tizen.Multimedia.Player` risk before building full UI screens, and explicitly marking **parallel subagent execution lanes** to maximize velocity.

---

## Dependency Graph Overview

```text
[Gate 0: Workspace, Tooling & Token Generator]
       │
       ▼
[Gate 1: Q60T Linux 4.1.10 Hardware Smoke-Test .tpk]  ◄── HARD HARDWARE GATE
       │
       ├──────────────────────────┬──────────────────────────┐
       ▼ (Parallel Lane A)        ▼ (Parallel Lane B)        ▼ (Parallel Lane C)
[Gate 2A: werk-storage]    [Gate 2B: werk-core Auth/  [Gate 2C: werk-core Sports/
 SQLite+FTS5+moka+zstd      Jellyfin/Settings/Pair]    LiveTV/EPG/Playback/Subs]
       └──────────────────────────┴──────────────────────────┘
                                  │
                                  ▼
              [Gate 3: Shared Primitives + Preview Shell]
                                  │
       ┌──────────────────────────┼──────────────────────────┐
       ▼ (Parallel Lane A)        ▼ (Parallel Lane B)        ▼ (Parallel Lane C)
[Gate 4A: Onboarding,      [Gate 4B: Sports Hub,       [Gate 4C: Live TV/EPG,
 Home, Discover, Detail]    Comp/Match/Team, Calendar] Search, Player, Settings]
       └──────────────────────────┴──────────────────────────┘
                                  │
                                  ▼
           [Gate 5: Slint MCP Visual & D-Pad Golden QA]
                                  │
                                  ▼
       [Gate 6: Full Tizen Host Wiring, Soak Test & Release]
```

---

## Gate 0: Workspace Scaffolding, Toolchain & Token Automation
**Goal:** Establish the clean Cargo workspace, `justfile`, token pipeline, and cross-compile guardrails with zero application logic yet.
**Parallelism:** Sequential (1 setup pass).

- [ ] Create `apps/tizen-native/` workspace (`Cargo.toml` with workspace dependency pins, `.cargo/config.toml`, `rustfmt.toml`, `clippy.toml`, `justfile`).
- [ ] Implement `scripts/sync-tokens.mjs` reading `packages/web/src/styles/werk/tokens.css` → generating `crates/werk-ui/ui/tokens.slint`.
- [ ] Implement `scripts/lint-slint-tokens.mjs` (bans raw `#hex` and hardcoded spacing/font literals in `.slint` screen files) and `scripts/check-glibc.sh` (`readelf -V` check `<= GLIBC_2.24`).
- [ ] Convert/stage Werk fonts (`packages/web/src/styles/werk/fonts-premium/`), Phosphor Bold icons, brand SVGs (`werk-mark`, `werk-wordmark`), `blank.srt`, and 48kHz PCM WAV SFX (`werk-chime.wav`, `focus.wav`, `confirm.wav`, `back.wav`).
- [ ] Install Slint AI skill (`slint-ui/ai-plugins`) and verify macOS toolchain (`armv7-unknown-linux-gnueabi`, `zig`, `cargo-zigbuild`, `cbindgen`, `cargo-nextest`, `slint-lsp`, `dotnet` 8).
- **Exit Criteria:** `just sync-tokens && just lint` passes cleanly on empty crate skeletons.

---

## Gate 1: Q60T (`NikeL`, Linux 4.1.10) Hardware Smoke-Test `.tpk`
**Goal:** Retire 100% of platform/ABI/UEP/GLES2/TLS/SQLite/AVPlay/remote-key risk on the real Samsung Q60T **before** building full features.
**Parallelism:** Sequential (critical-path hardware verification).

- [ ] Implement minimal `crates/werk-tizen-ffi`: Slint `Platform` + `WindowAdapter` + `FemtoVGRenderer` over `OpenGLInterface`, `1x1` / `< 320x240` first-frame surface guard, startup frame-time probe, `cbindgen` C ABI (`werk_tizen.h`), 2-thread `tokio` (`epoll`) runtime.
- [ ] Implement minimal `tizen-host/` (`.NET 8` / `tizen40`, `appid: club.werk.tizen`): `TVGLApplication` EGL surface + lowered `ElmSharp.Window("video") { Alpha = true }` + `memfd_create` (syscall 385) loader with in-memory ELF fallback for `libwerk_tizen.so` + foreground-window media-key grab (`GLKey.KeyPressedName` logging) + `TvPlayer.cs` + `Loopback.cs` + `SfxBridge.cs` + `RemoteInput.cs` + `Inspection.cs` (port 8124).
- [ ] Build a 1-screen smoke test in `werk-ui` using the **branded motion loading screen as the first-paint gate**, then revealing: Akzidenz/Diatype typography, rounded signal-orange pill, live remote keycode echo, DNS/HTTPS status, SQLite FTS5 + `zstd` status, frame-time tier telemetry, and a transparent `VideoHole` playing a test HLS/MP4 stream.
- [ ] Run `just build-tizen && just package-tpk && just deploy-tv <Q60-IP>`.
- **Hard Hardware Exit Criteria (Verified Live on Q60T):**
  1. `readelf -V` reports zero `GLIBC_>2.24` symbols; `memfd_create` (or in-memory ELF fallback) boots cleanly under a Public certificate on kernel `4.1.10`.
  2. Branded loading screen + `1x1` surface guard produces zero black-screen or unstyled first-paint glitches across 5 consecutive cold launches.
  3. `reqwest` (`rustls` + `ring` + `webpki-roots` + DNS cache) completes an HTTPS GET to `https://moderately-enough-quail.edgecompute.app` and `/System/Info/Public`.
  4. Bundled SQLite 3.55 + FTS5 + `zstd` read/write round-trip succeeds in `DirectoryInfo.Data`.
  5. `FemtoVG` GLES2 renders 1080p Werk UI at steady 60fps; startup frame-time probe accurately calibrates `Full` vs. `Light` visual effects tier.
  6. `Tizen.Multimedia.Player` plays real video behind the transparent Slint OSD; Play/Pause toggles once with **zero** Samsung "Not Available" toast; `WavPlayer` chime/SFX shows clean latency and zero audio-focus conflict with `TvPlayer`.

---

## Gate 2: Core Engine & Storage Parity (Parallelizable Across 3 Subagents)
**Goal:** Achieve 100% domain, networking, storage, and playback logic parity in pure Rust with full offline test coverage.

### Lane 2A (`werk-storage`) — Independent Subagent
- [ ] Implement bundled SQLite 3.55 + WAL + `rusqlite_migration` (`001_init.sql` schema: `servers`, `kv_settings`, `cache_entries`, `search_fts`, `search_history`).
- [ ] Implement serialized write actor + `r2d2_sqlite` read pool.
- [ ] Implement `moka` L1 RAM cache (`48 MiB` byte-weighted on Tizen) + `zstd` L2 disk cache with exact 6 categories (`home`, `titles`, `history`, `search`, `artwork`, `account`), scope invalidation, `6h` touch throttling, and LRU pruning to `90%`.
- [ ] Implement image pipeline: `zune-jpeg` + `image` + `fast_image_resize` strict card/backdrop/crest downscaling + `resvg` SVG crest rasterizer with L2 PNG caching.
- [ ] Write unit tests for SQLite/FTS5/zstd round-trips, LRU eviction math, and image resize dimensions.

### Lane 2B (`werk-core`: Auth, Jellyfin Client, Settings, Pairing, Party) — Independent Subagent
- [ ] Implement `JellyfinClient` (`reqwest` + `rustls`/`ring` + in-memory DNS cache/retry + `reqwest-retry` + `governor`) covering all 40+ verified endpoints (`/System/Info/Public`, `/Users/*`, `/AIOStreams/*`, `/QuickConnect/*`, `/UserViews`, `/Items*`, `/Shows/*`, `/UserItems/*`, `/Playlists/*`, `/Genres`, `/Search/Hints`, `/Sessions/*`, `/MediaSegments/*`, `/Playback/BitrateTest`, `/DisplayPreferences/aiostreams-web`).
- [ ] Implement `SessionManager` (token persistence, multi-profile `SharedPicker`, PIN sign-in, 30m idle re-ask, 401 auto sign-out).
- [ ] Implement 3-tier `SettingsStore` (`synced`, `device`, `local` with `everyone` inheritance, `d:<key>` defaults, `~` sentinel, 500ms debounced push to `/DisplayPreferences/aiostreams-web`, and owner multi-profile layer editing).
- [ ] Implement wire-compatible **QR Pairing** (`PBKDF2-HMAC-SHA256` 600k + `AES-256-GCM`, Crockford Base32 10-char code, `werk-pair` relay polling, `PairSettings` import) and **Watch Party** (`100k` PBKDF2 + `AES-256-GCM` relay).
- [ ] Write `wiremock` integration tests + cross-compatibility crypto test vectors matching `packages/web/src/lib/pairing/client.test.ts`.

### Lane 2C (`werk-core`: Sports Hub, Live TV/EPG, Playback, Failover, Subtitles) — Independent Subagent
- [ ] Implement **Sports Hub** (`Werk/Sports/*` server routes + automatic direct ESPN fallback `site.api.espn.com` / `site.web.api.espn.com`, all 30 competitions / 11 defaults, standings, teams, match summary/events/stats/lineups/bouts, lead match selector, spoiler mode).
- [ ] Implement **4-Signal Sports-to-IPTV Matcher** (exact port of `packages/core/src/sports/matcher.ts` + `nucleo-matcher` fuzzy assist + regional broadcasters table).
- [ ] Implement **Live TV & EPG** (`/LiveTv/Channels`, `/LiveTv/Programs`, `/LiveTv/GuideInfo`, `channelKey()` feed merging, favourites-first lineup, previous-channel history, live reminders).
- [ ] Implement **Playback Controller**, **Q60T Stream Ranker** (HEVC/H.264/HDR10/EAC3 boost; DV P7/TrueHD/DTS/AV1 penalty), **Failover State Machine** (`stallWatch`, reopen-once, next-version failover, `failover.{parallel,stagger,grace}`), **Sleep Timer** (with fade + Undo), **Why Won't It Play** 4-check diagnostics (`diagnose.ts`), and **`rsubs-lib` Subtitle Cue Engine**.
- [ ] Write `wiremock` + deterministic unit test suites for Sports matching, Live TV feed merging, failover chains, Q60 stream ranking, and SRT/VTT/ASS cue synchronization.

- **Gate 2 Validation:** Single unified `just verify` across all 3 lanes once merged.

---

## Gate 3: Werk Shared UI Primitives & 1080p Desktop Preview Shell
**Goal:** Build the complete Braun/Rams/Swiss component library and macOS 1920×1080 preview harness with Slint MCP before parallelizing screens.
**Parallelism:** Sequential (shared UI foundation).

- [ ] Build all 8 primitives in `crates/werk-ui/ui/primitives/` (`WerkCard`, `WerkRow`, `WerkPillButton`/`WerkFilterChip`, `WerkSheet`, `WerkEmptyState`, `WerkNav`, `WerkProgress`/`WerkSkeleton`, `WerkTagPill`/`WerkDotMatrix`) strictly consuming `WerkTokens` (verified by `lint-slint-tokens.mjs`).
- [ ] Implement 10-foot D-pad spatial focus helpers, horizontal rail centering (`ensure-visible`), and Warm Carbon Dark / Warm Paper Light runtime theme switching.
- [ ] Implement `crates/werk-desktop-preview` (1920×1080 `winit` + `FemtoVG`, keyboard-to-Samsung-remote mapping, mock `TvPlayer` with simulated playhead/tracks/errors, `--features mcp,live-preview`).
- **Exit Criteria:** `just verify` passes; Slint MCP boots `werk-desktop-preview` in headless mode and captures a clean component gallery screenshot.

---

## Gate 4: Full Screen Parity (Parallelizable Across 3 Subagents)
**Goal:** Implement 100% of screens, modals, and overlays in `crates/werk-ui` wired to `werk-core` view-models.

### Lane 4A: Onboarding, Home, Discover, Detail & People — Independent Subagent
- [ ] `splash.slint` (branded motion loading screen as first-paint boot gate: `surface_valid && hydration_ready`, startup frame-time probe, once/day full choreography + compact same-day hold, skip once hydrated)
- [ ] `servers.slint`, `pair.slint` (live QR matrix + confirmation), `sign_in.slint` (password + Quick Connect), `user_picker.slint` (PIN pad)
- [ ] `home.slint` (hero modes, Continue Watching, Next Up, Live Now, Arrange Home modal)
- [ ] `discover.slint` (library switcher, kind/genre/sort filters, random pick)
- [ ] `item_detail.slint` (smart Play button + focus preload, Seasons/Episodes, spoiler blur, Similar, Collections, Trailers) & `person.slint`
- [ ] `favourites.slint` (with Playlists sheet) & `history.slint` (with Sessions & Export)

### Lane 4B: Full Sports Hub & Calendar — Independent Subagent
- [ ] `sports_hub.slint` (date strip, Lead Match hero, Followed teams, Pinned leagues, Spoiler Mode toggle, League Picker modal)
- [ ] `sports_competition.slint` (month fixtures, standings with zone colors, teams grid)
- [ ] `sports_match.slint` (live score header, key events timeline, stats comparison bars, tactical pitch lineups, MMA/F1 bouts, Watch Feeds sheet)
- [ ] `sports_team.slint` (follow toggle, mini-standings, upcoming/results)
- [ ] `calendar.slint` (Month grid + Agenda list views)

### Lane 4C: Live TV/EPG, Search, Full Player/OSD & Settings — Independent Subagent
- [ ] `live_tv.slint` (Channels "On Now" grid, full horizontal Time-Grid EPG, channel detail modal, channel number keypad, reminders, Now overlay)
- [ ] `search.slint` (instant FTS5 + `nucleo-matcher` + live server results, history, combine toggle)
- [ ] `player.slint` (transparent `VideoHole`, Braun OSD, Diatype Mono timecodes, Trickplay scrub strip, Chapters, Segment Skip prompt, Next Episode countdown, `version_picker.slint`, Audio/Sub track pickers, **`SubtitleOverlay.slint`**, Subtitle Sync, Sleep Timer + Undo, Pause Screen watermark, Mini-Player ROI, Why Won't It Play dialog, Stats HUD, Watch Party overlay)
- [ ] `settings.slint` (wide 2-column grouped sidebar, Settings Search, `Settings for` profile selector, all Watching / Browsing / Look & Feel / App panels including `Visual effects` Auto/Full/Light tier, Cache breakdown, TV Diagnostics, About & Self-Update)

- **Gate 4 Validation:** Single unified `just verify` once all 3 lanes merge.

---

## Gate 5: Slint MCP Visual & D-Pad Navigation QA
**Goal:** Verify pixel-level Braun/Rams visual fidelity and 100% D-pad reachability before Q60 soak testing.
**Parallelism:** Automated headless MCP test runner.

- [ ] Run headless Slint MCP (`SLINT_BACKEND=headless SLINT_MCP_PORT=8080`) against mock `wiremock` backend fixtures.
- [ ] Capture all 10 **Golden Frames** (Dark + Light where applicable) from `SPEC.md §2.6` and inspect against canonical `packages/web` design rules (`DESIGN.md`, `WERK_UI_RULES.md`).
- [ ] Execute synthetic D-pad navigation scripts verifying zero focus traps, clean `Back` stack unwinding, smooth rail scrolling, and complete reachability of every button/setting/player control.
- [ ] Fix any layout, truncation, diacritic (PT-BR/ES/FR/EN), or focus-ring defects in one batch, then re-run `just verify`.

---

## Gate 6: Full Tizen Host Wiring, Q60T Soak Testing & Production Release
**Goal:** End-to-end verification on real Samsung Q60T hardware, memory/thermal stability, and automated release packaging.
**Parallelism:** Hardware QA on Q60T.

- [ ] Complete `tizen-host/SelfUpdater.cs` (GitHub release manifest check for `tizen-native`, SHA-256 verification of downloaded `libwerk_tizen.so`, atomic swap on next launch with rollback to bundled `.so` if `step.txt` detects boot crash).
- [ ] Wire `tizen-host/Keyboard.cs` (native IME for Search, Sign-In, Server URL) and `RemoteInput.cs` (all Samsung color/media/channel/prev-channel/guide keys).
- [ ] **Q60T Hardware QA & Soak Test (monitored live via `sdb forward tcp:8124 tcp:8124`):**
  1. 10× cold-boot cycle → branded motion loading screen + chime with zero `1x1`/black-screen first-paint flashes → QR Phone Pairing from real phone → Home loads in `< 2s` from L2 cache on repeat launch.
  2. Rapid 10-minute D-pad rail scrolling soak test across Home, Discover, Sports Hub, and 500-channel Live TV EPG: verify `VmRSS` stays bounded (`< 180 MiB`), `moka` texture cache stays `<= 48 MiB`, zero OOM kills, steady 60fps.
  3. Playback soak test: 4K HDR10 HEVC VOD with custom Slint SRT/ASS subtitles, seek coalescing, audio track switch, sleep timer fade + Undo, mini-player ROI, and forced dead-stream failover on both VOD and Sports Live TV.
  4. Verify `WavPlayer` UI SFX latency and audio-focus behavior during play/pause/stop transitions; tune or gate if any Q60 glitch appears.
  5. Test SHA-256 `.so` self-update + crash-recovery fallback (`step.txt`).
- [ ] Tag and publish initial `werk-tizen-native-v0.1.0.tpk` into `out/werk-release/` and document sideloading via `apps2samsung-cli` in `WERK.md`.
