# PROGRESS

Resume with: `Continue Werk execution from docs/master-spec/PROGRESS.md`

## Stage 0 — Pre-flight (done)
- [x] tokens.json v2 (`werk-assets/tokens.json`)
- [x] `scripts/werk/sync-tokens.mjs` emits `werk-assets/generated/WerkTokens.{swift,kt}`; `--check` verifies tokens.css hex values, no oklch/color-mix, generated files fresh. Sensor: `node scripts/werk/sync-tokens.mjs --check` exit 0.
- [x] SDK_VERIFIED.md, 6/6 resolved.
- Next step: Stage 1, M1.1 (scaffold `~/Developer/werk-apple`). Repo is on `main` (werk-polish merged), not a `werk-polish` branch.

## Stage 1 — Apple (iOS/iPadOS/macOS 27) [in progress]
- [x] M1.1 scaffold (~/Developer/werk-apple @ c69ca8c): 8 SPM packages, XcodeGen project.yml (run `xcodegen generate`), schemes WERK_UNRESTRICTED / WERK_STORE, WerkTokens.swift, Werk.icon. Sensor: swift test green in all 8 packages; xcodebuild build exit 0 for both schemes on iOS Simulator and macOS.
- [ ] M1.2 storage/networking/protocols  [ ] M1.3 playback  [ ] M1.4 UI/sports/OS27 integrations
- Note: deployment target OS 26 (Xcode 27.3 SDK); regenerate WerkTokens.swift with sync-tokens.mjs then copy.
## Stage 2 — Android phone/tablet [ ]
## Stage 3 — Enhanced fork [ ]
## Stage 4 — TVs (4A tvOS, 4B Android TV/Fire OS, 4C Tizen/webOS) [ ]
