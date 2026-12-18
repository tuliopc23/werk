# PROGRESS

Resume with: `Continue Werk execution from docs/master-spec/PROGRESS.md`

## Stage 0 — Pre-flight (done)
- [x] tokens.json v2 (`werk-assets/tokens.json`)
- [x] `scripts/werk/sync-tokens.mjs` emits `werk-assets/generated/WerkTokens.{swift,kt}`; `--check` verifies tokens.css hex values, no oklch/color-mix, generated files fresh. Sensor: `node scripts/werk/sync-tokens.mjs --check` exit 0.
- [x] SDK_VERIFIED.md, 6/6 resolved.
- Next step: Stage 1, M1.1 (scaffold `~/Developer/werk-apple`). Repo is on `main` (werk-polish merged), not a `werk-polish` branch.

## Stage 1 — Apple (iOS/iPadOS/macOS 27) [in progress]
- [x] M1.1 scaffold (~/Developer/werk-apple @ c69ca8c): 8 SPM packages, XcodeGen project.yml (run `xcodegen generate`), schemes WERK_UNRESTRICTED / WERK_STORE, WerkTokens.swift, Werk.icon. Sensor: swift test green in all 8 packages; xcodebuild build exit 0 for both schemes on iOS Simulator and macOS.
- [x] M1.2 storage/networking/protocols (werk-apple @ 944fbf9). 8 packages' `swift test` green (WerkCore 8, Protocols 13, Storage 5 incl. 100k-row FTS5 <15ms, Networking 6). xcodebuild exit 0 for both schemes on iOS Simulator + macOS; xcodebuild needs `-skipMacroValidation -skipPackagePluginValidation` (third-party macros).
  - Deviations/gaps: Nuke pinned `14.0.0-rc.1` (no stable 14 tag exists); no FTS5 trigram/typo table yet; xz XMLTV not supported (gzip is); CloudKit SyncEngine wired but untested (needs signed build with iCloud entitlement); NetworkConnection sockets, QR pairing relay client, Multi-Tracker HTTP adapters (only protocol + offline queue) and ThumbHash pixel-exactness vs reference are still open.
- [~] M1.3 playback (werk-apple, partial: engine + core done; VOD/Live UI pending).
  - Done: `PlaybackEngine` contract (`PlaybackContract.swift`); `AetherPlaybackEngine` adapter over AetherEngine 7.83.1 (`AetherPlaybackEngine.swift`, the only file importing AetherEngine): load/transport, audio/subtitle track pick with main-over-commentary and forced subs, audio delay clamped ±500 ms (25 ms steps, per-route store), subtitle delay ±50 ms, deinterlace (`auto`→frame, `bob`→field, live reload on change), audio shaping (dialogue lift, night-mode compressor, loudness target), telemetry snapshot; `StagedFailover`, `JitterBuffer`, `DriftPolicy` (tested, not yet wired to the engine).
  - Sensor: `swift test` in WerkPlayback green, 13 tests (11 core + 2 adapter). `xcodebuild` exit 0 for WERK_UNRESTRICTED and WERK_STORE on macOS and iOS Simulator (iPhone 17) with `-skipMacroValidation -skipPackagePluginValidation`. The app target now depends on WerkPlayback so the engine compiles into the app.
  - Gaps (open, M1.3): TrueHD/DTS:X traits not wired (XcodeGen can't set SPM traits per scheme; needs a trait-enabling WerkPlayback product, WERK_UNRESTRICTED only); StagedFailover not connected to engine state (needs stall watchdog on `isBuffering` and a mapping from `PlaybackErrorKind` to `StreamFailure`); backup URL rotation not wired; `DeinterlaceMode.off` has no AetherEngine equivalent (maps to auto); subtitle delay reaches software-PiP and host overlays only, not native AVPlayer renditions; only one sidecar subtitle loads (AetherEngine takes one at a time); telemetry lacks displayRefreshHz, bufferAheadMs, droppedFrames, ttffMs; Media Segments and Trickplay UI not built; libass/PGS HDR dimming not verified; no device or stream test yet.
  - Next: M1.4 (UI, sports, OS 27 integrations) needs the operator's go-ahead before starting.
  - [ ] M1.4 UI/sports/OS27 integrations
- Note: deployment target OS 26 (Xcode 27.3 SDK); regenerate WerkTokens.swift with sync-tokens.mjs then copy.
## Stage 2 — Android phone/tablet [ ]
## Stage 3 — Enhanced fork [ ]
## Stage 4 — TVs (4A tvOS, 4B Android TV/Fire OS, 4C Tizen/webOS) [ ]
