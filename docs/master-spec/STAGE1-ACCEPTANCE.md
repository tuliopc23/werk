# Stage 1 — Apple (Build B) acceptance matrix

Tracking for the spec criteria of Stage 1 (werk-apple). Derived from `EXECUTION_PROMPT.md` (Stage 1), `08-roadmap-testing-and-open-decisions.md` §1 (Build B Phase 1), §2–§3 (Apple rows), `04`, `05`, `07` §1 and `00` §4.3.

Status: `[x]` met with evidence · `[~]` partly met (the gap is stated) · `[ ]` not met · `[!]` blocked (reason stated; needs hardware, an SDK symbol, or an operator decision).

Last reviewed: 2026-12-18 against werk-apple `59fde18`/`a25d1c6` and werk-aiostreams `59fde18e6`.

---

## A. Sensor gate (EXECUTION_PROMPT Stage 1)

- [x] A1 `swift test` green across the SPM packages (zero data-race errors). Evidence: this review, WerkCore 22, WerkDesignSystem 1, WerkNetworking 15, WerkProtocols 12, WerkStorage 34, WerkIngest 11, WerkSports 33, WerkPlayback 35, WerkFeatures 89.
- [x] A2 `xcodebuild` green for `WERK_UNRESTRICTED` and `WERK_STORE` on iOS Simulator and macOS, zero warnings. Evidence: `.logs/build-all.sh`, four logs.
- [~] A3 App Intents Testing and unit tests for the 4-signal matcher, the ΔE≥22 solver, staged failover and FTS5 diacritic search pass. Unit tests exist for all four (WerkSports, WerkPlayback/WerkFeatures, WerkStorage). Gap: the App Intents Testing framework is not run. It is in the Xcode platform folders (`Platforms/*/Library/Frameworks/AppIntentsTesting.framework`).

## B. Build B Phase 1 scope (08 §1)

- [~] B1 Workspace targets iOS 27 / iPadOS 27 / macOS 27.3 with OS 26 fallback. Gap: tvOS is not built.
- [~] B2 WerkDesignSystem: Braun tokens (generated), Icon Composer `.icon` (done), Liquid Glass nav chrome. Glass is used in the player transport only (`GlassEffectContainer`); tab and sidebar chrome is the system default.
- [~] B3 WerkStorage: SQLiteData, FTS5 diacritic search (done). Gap: CloudKit `SyncEngine` is wired but untested (needs a signed build with iCloud, which is out of scope now).
- [~] B4 WerkProtocols: Jellyfin, Stremio/AIOStreams, Xtream, M3U/XMLTV, HDHomeRun adapters (done). Curation overlay: hide via swipe (done); rename, renumber, regex cleanup, custom logo and manual EPG override are not built. The 4 catch-up dialects and the `max_connections` guard exist in core but are not used by the app (see E).
- [~] B5 WerkPlayback: AetherEngine VOD and Live, codec traits, Media Segments, Trickplay, staged reconnect (done). Gap: telemetry fields `displayRefreshHz`, `bufferAheadMs`, `droppedFrames`, `ttffMs` are not populated (see D5).
- [x] B6 WerkSports: Hub, 4-signal matcher, ΔE≥22 colours, In-Player Match Sheet, One-Tap Feed Switcher, Spoiler Mode (S4, S6). Gap: Top Shelf (see B12).
- [~] B7 QR phone-to-TV pairing. Crypto is done (`PairingCrypto` seal/open, tested in WerkCore). Gap: the relay client and the pairing UI are not built.
- [~] B8 Canonical Title Pages and Smart Auto-Play. Title pages are done (S3). Gap: auto-play with a countdown, and T-30 s pre-warm of the next episode (see D7).
- [ ] B9 Multi-Tracker Sync (Trakt, Simkl, MDBList, Refract, AniList). Gap: only the Trakt-style watched rule exists (`Trackers.swift`); no adapters, no OAuth, no queue flush.
- [~] B10 ActivityKit Live Activities. Done on iOS (lock screen and Dynamic Island). Spoiler masking applied. Gap: macOS menu bar, see C4.
- [x] B11 WidgetKit widgets: Up Next, Matchday, Quick Tune, On now (S6). Control widgets: Spoiler Mode, Resume (S6).
- [ ] B12 tvOS Top Shelf. Blocked by the missing tvOS target (B1).

## C. Milestone execute items (EXECUTION_PROMPT Stage 1)

- [x] C1 M1.1 scaffold: SPM packages, both schemes, `WerkTokens.swift`, `.icon`.
- [~] C2 M1.2 storage, networking, protocols:
  - [x] SQLiteData WAL schemas; FTS5 diacritic search; FTS5 100k rows under 15 ms (WerkStorage test).
  - [x] HTTP/3 (`assumesHTTP3Capable`), Nuke 14, ThumbHash encoder and decoder, logo luminance processor.
  - [ ] `NetworkConnection` structured-concurrency sockets (0 uses).
  - [ ] `Span` / `InlineArray` zero-copy M3U/XMLTV parsing (0 uses).
  - [~] `max_connections` guard: `ConnectionLeaseManager` is built and tested in WerkCore but not used by any playback code (E1).
  - [ ] Multi-Tracker Sync (B9); [~] QR pairing (B7).
- [~] C3 M1.3 playback:
  - [x] `PlaybackEngine` contract; VOD path with HDR, DV, Atmos options and trait gating; subtitles (dual, sidecar, delays); audio delay per route; sleep timer; Media Segments; Trickplay.
  - [x] Staged failover is connected: `PlayerModel` drives `StagedFailover` and the engine combines `isBuffering` (the earlier "not connected" gap is closed).
  - [~] Live pipeline: jitter buffer and drift recovery are built (`LivePolicy.swift`) and tested, but not used by playback (D2, D3). Fast-zap pre-resolve and pre-connect are not built (0 hits).
  - [!] HDR, DV, Atmos and 1080i output are not observed: no hardware here.
- [~] C4 M1.4 UI, Sports and OS 27:
  - [x] Tabs: Home, Sports, Live TV and EPG, Library, Search, Canonical Detail, Player HUD with Match Sheet and Feed Switcher, Settings.
  - [ ] View Annotations: `appEntityIdentifier` is in the SDK (AppIntents) and is not used by the app (0 uses). Spec 07 §1.2 needs it on Player, Detail and Match Sheet.
  - [ ] App Intents Testing (A3).
  - [~] Foundation Models opt-in local search and recap (S6). Gap: no Evaluations suite. The Evaluations API is not in the FoundationModels interface; its framework location is unverified.
  - [!] ActivityKit macOS 27.3 menu bar: the macOS ActivityKit interface has no menu-bar symbol, so this cannot be built as specified. Needs an operator decision (see Deviations).
  - [x] DeclaredAgeRange (suggestion only, Kids Mode).
  - [!] PermissionKit: not wired (see Deviations).

## D. Playback features (04, Phase 1 subset)

- [x] D1 Track selection rules, per-route audio delay, subtitle delay ±50 ms, sleep timer, Media Segments, Trickplay.
- [~] D2 Live 2-stage jitter buffer (0.8 s start, widened under jitter): policy built and tested, not applied to playback.
- [~] D3 Live-edge drift recovery (more than 4 s behind → 1.03×, until back under 2 s): policy built and tested, not applied to playback.
- [x] D4 Staged reconnect and failover (0 ms terminal → 3 s silent reconnect holding the last frame → 6 s backup rotation). Unit-tested. Injection against the fixture (403, 4 s freeze, 8 s blackhole) is not yet run.
- [~] D5 Telemetry HUD: the HUD exists. `ttffMs` can be measured in the adapter (load to first `.playing`). `displayRefreshHz` can be read from the screen. `bufferAheadMs` and `droppedFrames` are not exposed by AetherEngine 7.83.1 (code comment at `AetherPlaybackEngine.swift:241`).
- [ ] D6 Dual-subtitle rendering check and HDR subtitle peak dimming (`libass`/PGS): not verified on a stream.
- [ ] D7 Smart auto-play: next episode with a countdown and T-30 s pre-warm. `PlayableResolver.nextEpisode` exists; no countdown or pre-warm.
- [ ] D8 Picture-in-Picture on iOS and macOS. Not built. AetherEngine has no PiP API; the surface (`AetherPlayerSurface`) would need its display layer exposed. Feasibility to check.
- [ ] D9 Subtitle search (OpenSubtitles, SubDL, Stremio subtitle add-ons). Not built.

## E. Protocols (05)

- [~] E1 `max_connections` guard (05 §3.2): `ConnectionLeaseManager` (acquire, wait up to a timeout, `withLease`, release) is built and tested. Gap: not used by playback. Zapping must release the old socket and wait up to 300 ms before opening the new URL; a full source must show `Provider connection limit (n/n) reached`.
- [~] E2 Catch-up dialects (05 §3.5): `CatchUp.url` implements xc, flussonic, shift and append with clamping, and is tested. Gap: no UI (no "Watch from archive" on past programmes), and channels do not carry catch-up settings into playback.
- [~] E3 Curation diff-overlay (05 §3.3): table and hide-by-swipe done. Gap: rename, renumber, regex cleanup, custom logo, manual EPG override.
- [ ] E4 3-tier EPG matching (05 §3.4). Tier 1 (exact tvg-id) is the likely case. Fuzzy tiers and the manual override are not built.
- [ ] E5 Canonical cross-ID graph fields (`anilist_id`, `mal_id`, `tvdb_id`). Only IMDb and TMDB are stored.

## F. Apple OS 27 integrations (07 §1)

- [x] F1 Liquid Glass on the player transport; reorderable rows and favourites; `swipeActionsContainer` (S5, gated with fallbacks).
- [x] F2 Entity schemas: `WerkTitleEntity`, channel and match entities, team entity (27.3). Spotlight indexing (S6).
- [~] F3 Intent schemas: App Intents and App Shortcuts exist. Gap: View Annotations (C4).
- [ ] F4 `ReadableDocument` / `WritableDocument` (in the SDK) for E2E backups and curation exports. Not built.
- [~] F5 State restoration: `@SceneStorage` for route and position (S4). Gap: EPG scroll restoration.
- [x] F6 Widgets, control widgets and Live Activity (iOS) — see B10, B11.
- [!] F7 Siri AI tool intents: built behind `WERK_SIRI_AI` (unrestricted project only); `sirimetadataanalyzer` reports no findings. Not observed on device (developer preview).

## G. Performance and test targets (08 §2, §3 Apple rows)

- [x] G1 FTS5 query under 15 ms on 100k rows (WerkStorage test).
- [x] G2 Matcher warm under 30 ms in release on 100k channels (WerkSports test).
- [ ] G3 Cold launch under 800 ms: not measured. Plan: an `XCTApplicationLaunchMetric` UI test on iPhone 17 as a regression baseline. Device numbers need a device.
- [!] G4 0 dropped frames, idle image RAM under 128 MB (tvOS): needs a device and tvOS.
- [ ] G5 Staged-failover injection on the fixture (403, freeze, blackhole) with the expected stage timings.
- [ ] G6 Connection-guard check on the fixture (`max_connections = 1` during rapid zapping).
- [~] G7 Spoiler Mode end to end: unit-tested masking on every surface. Gap: no UI test that shows a masked score on Hub, Detail and Match Sheet.
- [x] G8 UI tests on iPhone 17 and iPad Pro 13": live TV, Jellyfin library and resume, search, Sports, Kids Mode (S7).
- [!] G9 Playback matrix rows (HDR/DV, object audio, complex subtitles, 1080i) need hardware and real streams.

## H. Compliance (00 §4.3), Apple scope

- [~] H1 Zero AGPL code in native clients: not verified by a script.
- [ ] H2 LGPL attribution: Settings → Open Source Licenses with the full texts and upstream links. Not built.
- [~] H3 Dynamic linking for LGPL libs: AetherEngine is a Swift package; linkage not checked.
- [x] H4 Zero pre-loaded media: onboarding is source-agnostic (Connect / Add playlist / Pair from phone).
- [ ] H5 No private API symbols: not run on the built app.

---

## Deviations (need operator sign-off)

1. PermissionKit is not wired. Its topics are communication handles and significant app updates; neither fits Kids Mode. Spec 07 §1.1 and the M1.4 list name it.
2. Live Activity masks the score under Spoiler Mode and does not end (spec 06 wants a stop on final).
3. PIN salt is stored in the hashed value, not the Keychain (`PINHash.swift`).
4. Siri tool intents live in the app target under `WERK_SIRI_AI`, because a package cannot inherit the flag.
5. ActivityKit macOS menu bar: no symbol in the macOS 27.3 SDK (see C4).
6. Telemetry fields `bufferAheadMs` and `droppedFrames` are not exposed by AetherEngine 7.83.1 (see D5).
7. Store archive: blocked by the account (personal team cannot provision the age-range and iCloud capabilities). Operator has deferred shipping, so it is not a Stage 1 criterion for now.
