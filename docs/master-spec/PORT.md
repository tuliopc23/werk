# Werk native port — plan and tracker

Resume with: `Continue the Werk port from docs/master-spec/PORT.md`

This replaces the Stage 1 matrix as the work list (decided 2026-12-21). The baseline is the existing Werk Mac
app (`packages/desktop` serving `packages/web`). The native app (`~/Developer/werk-apple`) must do what it does,
look like it, adapted to SwiftUI and the macOS / iOS / tvOS 27 HIG, and then go further (IPTV, more servers,
better guide, system integration).

Status: `[ ]` open, `[~]` in progress, `[x]` done. Done means seen running on the operator's server and compared
with the baseline screen. A passing build or test is not enough.

## Why the native app fell short (checked in code)

- The Jellyfin adapter copies every movie and series into one local list. It never asks for the server's views,
  so the operator's catalogs, home rows and ordering are lost (`WerkIngest/Adapters.swift`,
  `WerkProtocols/JellyfinCatalog.swift`).
- Only the Primary image is stored: no logos, backdrops or episode art.
- Resume, Next Up, Similar, search hints and the server's `/Werk/Sports/*` routes are not used.
- Screens were written from the spec without looking at the baseline app.

## Audit: native against baseline (seen on screen, 2026-12-21)

| Area | Baseline | Native today |
|---|---|---|
| Navigation | floating six-icon tab bar, avatar, back | sidebar; settings button only on Home |
| Brand and theme | wordmark on every page, dark, orange | no mark, light, system sidebar |
| Home | hero with logo art, Continue watching with time left, catalog rows | one "Recently added" poster row |
| Search | server search; All / Movies / Shows / People with counts; recents | local copy only; "dune" finds nothing |
| Sports | featured match, crests, league chips, Watch with backups, Following, Competitions with logos | text rows, no crests |
| Live | Guide and Channels views, preview, groups, TV / Sports switch | empty grid, no logos, no preview |
| Empty state | dot matrix, title, text, pill action | system symbol and text |

Behaviour to keep: a Continue watching card resumes at once; Home's hero Play / More info; Sports lives both as
a tab and inside Live; the Live header switches TV / Sports.

## Reuse or rewrite

| Code | Decision |
|---|---|
| Packages, XcodeGen projects, tokens, fonts, app icon | keep |
| `WerkStorage` (database, watch progress), M3U / XMLTV / Xtream / HDHomeRun | keep, for non-server sources |
| `PlaybackEngine` contract, failover, drift | keep |
| Widgets, App Intents, Live Activities, Kids Mode, pairing | keep, reconnect to the new models |
| `JellyfinAdapter` sync model | delete; server browsing is live, with a disk cache |
| `WerkFeatures` screens | rewrite screen by screen, delete each old one as its replacement lands |
| `WerkSports` ESPN client and matcher | keep only for servers without `/Werk/Sports` |
| Playback engine | decide at P5 by playing the same streams on AetherEngine and on libmpv (MPVKit, what the baseline uses) |

## Navigation (operator, 2026-12-21)

- macOS: a native window toolbar that carries the tabs and search. The current native app's search is broken and
  missing from the toolbar.
- iPhone / iPad: a dock-like tab bar, as Jellyfin clients have.
- tvOS: take the focus layout and behaviour from the baseline's Android TV build (`packages/android`,
  `packages/web/src/lib/tv.ts`).
- Baseline is the production web app. The operator will send more repos (Jellyfin and IPTV clients) to study for
  patterns; nothing is copied from them.

## Done means (operator, 2026-12-21)

The native build replaces the current Mac app for daily use and is installed on the operator's iPhone, with
playback at Infuse level and feature parity or better. No store work. Target: as soon as possible.
The iPhone install is signed with the personal team, so it expires and is re-installed periodically.

## Decisions

- Engine (operator, 2026-12-21): AetherEngine first, AVPlayer (AVKit) as the fallback. No KSPlayer. Zaply and
  Plozz play this way, as far as the operator and the repos show.
- Server: a small client of our own that mirrors `lib/jellyfin/client.ts` and `queries.ts`, including the
  `aiostreams` fields and `/Werk/*`. The Jellyfin SDK types do not carry them.
- No code is copied from any reference app.

## Lessons from the other apps

- Zaply: live list with now / next and a large preview with Play, Add, Catch-up; guide with preview header over
  the grid; reminders on upcoming programmes; match cards with large crests; ratings badges on the hero.
  Its Mac build is an iPad layout: we use real Mac toolbar, pointer and keyboard behaviour.
- UHF: one section per playlist, visible EPG sync failure with a retry. Stock look; not a visual reference.
- Plozz, Lume: one library over many servers and IPTV; engine fallback; player settings per device.

## Critical path to replacing the Mac app

P1 server core → P2 design system and navigation → P3 Home → P4 title and versions → P5 player → P6 search,
discover, library → P7 Live → P8 Sports → P9 settings → install on Mac and iPhone. P10 comes after.

## Plan by platform (grounded 2026-12-21)

Sources: SwiftUI interfaces in the installed 27.3 SDKs, Apple HIG (tab bars, toolbars, designing for tvOS),
Xcode's bundled docs, the baseline app, Zaply, UHF, Plozz, Lume, Neptune. No Xcode MCP server is connected.
States: **Written** compiles, not yet seen running · **Older** exists, needs the Werk design · **To do**.

### Shell

| Part | iPhone / iPad | Mac | Apple TV | State |
|---|---|---|---|---|
| Sections | floating tab bar, search as its own role tab; iPad `sidebarAdaptable` | native sidebar: wordmark, sections, catalogs, Settings (operator, 2026-12-21) | top tab bar | Written |
| Search | search tab | `.searchable(placement: .toolbar)`, ⌘F | search tab, system keyboard | Written |
| Scrolling chrome | `tabBarMinimizeBehavior(.onScrollDown)`, soft scroll edge | `backgroundExtensionEffect` under toolbar, `sharedBackgroundVisibility(.hidden)` for the wordmark | bar scrolls away; Menu returns to it | partly Written |
| Commands | keyboard on iPad | every toolbar item also in the menu bar | remote play/pause, Menu | Older |
| Mini player | `tabViewBottomAccessory` | floating window / PiP | PiP | To do |

### Screens

| Screen | Content and behaviour | Motion and interaction | State |
|---|---|---|---|
| Home | hero with logo art, Play / More info; Continue watching resumes on click; Next up; one row per catalog; Upcoming; Live now; reorder rows (`reorderable`, 27) | hero cross-fade, card lift on hover/focus, press scale, poster zoom to title on iPhone, cross-fade on TV | Written; hero rotation, Live now, reorder To do |
| Title | backdrop, logo, facts, ratings; Play/Resume; Trailer, Watched, Favourite, Versions; seasons, episodes, cast, similar | parallax backdrop, `symbolEffect` on heart and check, haptic on iPhone | Written |
| Versions | server labels, filter, Search again, copy link, download | sheet with detents on iPhone | Written; copy, download To do |
| Search | All / Movies / Shows / People with counts, recents | debounced, results animate in | Written; tapping recents and people pages To do |
| Library | catalogs, genres, paging, Favourites, History, Playlists, Downloads, Calendar | pill filters, paging on scroll | Written: catalogs, Favourites |
| Live | Guide and channel list, large preview, now/next, groups, favourites, reminders, catch-up, multiview | focus preview after 500 ms, now line, pinch zoom on guide | Older |
| Sports | featured match, crests, league chips, Watch with backups, Following, Competitions, spoilers, Live Activities | score flip, live pulse | Older |
| Settings | every web section, native `Settings` window on Mac, grouped form elsewhere, search | system | Older |
| Empty, loading, error | dot matrix, one line, one pill; skeleton rows | dot matrix pulse while loading | Written (empty, error) |

### Player

| Part | What | State |
|---|---|---|
| Engine | AetherEngine, AVPlayer fallback; other versions stand by and take over on failure | Written (failover) |
| Watch state | resume, start/progress/stop reports to the server | Written |
| Look | title block, chapter ticks, "Ends at", pill Skip intro / Skip credits, next episode card | Older |
| Panels | episodes, chapters, versions, audio, subtitles, speed, sleep, crop, stats | Older |
| System | PiP, AirPlay, Now Playing, Handoff, frame-rate and HDR matching on TV, scrub previews | Older |
| Subtitles | server and add-on tracks, style, delay, search | To do for server items |

### Look and motion

Dark canvas `#141413`, signal `#e64415`, pills (9999), cards 14, panels 16. Display face for titles, UI face for
text, mono for timecodes. One spring (0.22 / 0.86) for press, hover and focus. Liquid Glass only on controls that
float over content, never on content. Reduce Motion turns movement into fades; Reduce Transparency makes bars solid.

### Order

| # | Step | Proof |
|---|---|---|
| 1 | Run on the Mac against the operator's server; fix Home, title, search, play | seen beside the baseline |
| 2 | Player look and panels | a film and an episode start, resume, skip, switch version |
| 3 | Live and guide | channels show logos, programmes, preview |
| 4 | Sports | crests, Watch plays a feed |
| 5 | Settings and Library sections | every web option reachable |
| 6 | iPhone build and install | seen on the phone |
| 7 | Apple TV focus pass | seen in the tvOS simulator |
| 8 | Beyond the baseline: IPTV sources in the same Home, system features | per item |

Build hygiene: one derived-data folder per tool, incremental builds, check free disk before each build (floor
115 GB), delete the folders when a milestone ends.

## References

Baseline code: `packages/web/src` (`app/`, `features/`, `components/`, `lib/jellyfin/`), server routes in
`packages/server/src/routes/jellyfin/`. Brand: `werk-assets/`, `packages/ui/src/shared/werk-mark.tsx`.
Outside, for patterns: Swiftfin (SwiftUI), Rivulet (tvOS; Plex, Jellyfin, Emby, live TV), Plezy (Flutter, mpv).

## P0 — Baseline

- [~] Walk the baseline app. Seen: Home, Discover, Search and results, Sports Today / Following / Competitions,
      match page, movie and series pages, versions sheet, player, Live guide and channels, Library Favourites and
      History (still loading), most settings sections.
- [ ] Not yet seen: person, competition and team pages, Playlists, Downloads, Calendar, Watch together, sign-in
      and server picker, context menus, hover previews, mini player, pause screen, player panels, Android TV build.
- [x] Commit the pending werk-apple changes (brand mark, duplicate-item import fix): 8a66395, 83da480.

## P1 — Server core (Jellyfin API as the baseline speaks it)

- [ ] Sign-in: server address, password, Quick Connect, public users, several servers, profile switch
- [ ] Server info: feature flags, server name and logo, `aiostreams` extension fields
- [ ] User configuration read and written (languages, subtitle mode, home settings saved to the account)
- [ ] `/UserViews`: libraries and catalogs, hidden types left out, genre-required catalogs
- [ ] `/Items` pages with the baseline's filters and sorts; `/UserItems/Resume`; `/Shows/NextUp`; Upcoming
- [ ] Item detail, seasons, episodes, similar, people, collections
- [ ] Images: primary, backdrop, logo, thumb, with sizes; disk cache
- [ ] Search hints and search; recent searches
- [ ] Watch state: playing, progress, stopped; played; favourites
- [ ] Playback info and versions; media segments; subtitles
- [ ] Live TV channels, programmes, guide info; playlists
- [ ] Disk cache so saved pages show at once

## P2 — Design system

- [ ] Type roles and colour tokens from `werk-assets/tokens.json`, dark and light, theme presets and accent
- [ ] Pill buttons (capsule) everywhere: filled, quiet, icon-with-caption, segmented pills, filter chips
- [ ] Header: wordmark with signal bar and dot matrix top-left, back pill, floating six-icon tab pill, avatar
      (macOS toolbar; iOS tab bar; tvOS top bar)
- [ ] Dot matrix: settings section header, sheets, empty state, watermark
- [ ] Branded empty, failed (with Retry) and loading (skeleton) states
- [ ] Artwork wash background, glass surfaces (Liquid Glass where the HIG puts it)
- [ ] Motion: press, hover lift and preview, focus (tvOS), page and sheet transitions, Reduce Motion
- [ ] Splash with start sound

## P3 — Home

- [ ] Hero: logo art, year, rating, genres, overview, Play, More info; rotate or follow the selected card
- [ ] Rows: Continue watching (progress, time left), Next Up, one per view, live now, sports
- [ ] Row header with emoji and type label, See all, paging arrows
- [ ] Arrange, pin and hide rows

## P4 — Title pages and versions

- [ ] Movie and series header: logo, meta, overview, Play / Resume, Trailer, Watched, Favourite, More
- [ ] Season pills, episode row / list, rate season, spoiler hiding
- [ ] Cast, details, More like this, trailers, person page, collection page
- [ ] Versions sheet: the server's formatted labels, filter, quick filters, badges, download, copy link,
      auto-play first, try next on failure

## P5 — Player

- [ ] Engine decision (see Reuse or rewrite)
- [ ] Loading cover with title logo and progress
- [ ] Controls: title block, clock, mini player, seek bar with chapter ticks, time / Ends at, play, ±10 s,
      previous / next episode, volume, episodes, chapters, versions, audio, subtitles, speed, sleep, fit,
      watch party, stats, PiP, full screen
- [ ] Skip intro / recap / credits, next-episode prompt, still-watching
- [ ] Pause screen with watermark, seek previews, subtitle style and sync, audio delay, night mode
- [ ] Keyboard, pointer, touch gestures, tvOS remote; Now Playing and system controls

## P6 — Discover, Search, Library

- [ ] Discover: catalog picker, Movies / Shows, All / Unwatched, genre and period chips, grid
- [ ] Search: field, recents with remove and clear, grouped or combined results, people and channels
- [ ] Library: Favourites, History, Playlists, Downloads, Calendar, Watch together

## P7 — Live TV

- [ ] Guide: Recent / All, Guide / Channels, search, groups, Now, zoom, day; preview strip with Watch and favourite
- [ ] Channel logos, numbers, country and quality tags; one entry per channel with backups; reminders
- [ ] Failover and zapping

## P8 — Sports

- [ ] Today: day stepper, hide spoilers, featured match with crests and score, Watch with backup count
- [ ] Live now and league chips; match rows with crests
- [ ] Match page: score card, venue, Watch / Actions / Stats / Line-ups, channel list
- [ ] Following and pins, Competitions, standings, team pages
- [ ] Data from `/Werk/Sports/*`; direct ESPN only for other servers

## P9 — Settings

All options, grouped and searchable as in the baseline (sidebar on macOS / iPad, list on iPhone, tvOS style).
Source of truth per section: `packages/web/src/app/settings/`.

- [ ] Playback: troubleshooting check; versions; next episode; skipping; watch parties
- [ ] Player: engine, quality, cache, back behaviour, controls, skip length, video (HW decode, Dolby Vision,
      upscaling, HDR, frame rate), mpv.conf
- [ ] Audio: languages, track types, per-show memory, output, passthrough, dialogue boost, night mode, delay
- [ ] Subtitles: languages, mode, types, font, size, colour, outline, background, preview
- [ ] Home; Live and sports; Posters, trailers and episodes
- [ ] Interface: start page, navigation style, language, time format
- [ ] Theme: colours, presets, accent, backgrounds, glass, start sound
- [ ] Shortcuts and gestures (remappable)
- [ ] Account, Downloads, Cache, App, About and licences

Web-only options (custom CSS, TV diagnostics, renderer) have no native counterpart and are left out.

## P10 — Beyond the baseline, then other platforms

- [ ] IPTV sources (M3U, Xtream, HDHomeRun, XMLTV) feeding the same Live, Search and Sports screens
- [ ] Plex and Emby through the same screen models
- [ ] Widgets, Siri, Spotlight, Live Activities, Top Shelf reconnected
- [ ] iPhone and iPad layout pass on each screen; iPhone install
- [ ] tvOS focus and remote pass on each screen
- [ ] Rename the Mac app "werk macOS" once everything above passes

## Working rules

- One heavy job at a time, one derived-data folder, deleted when a phase ends; stop below 120 GB free.
- Build macOS while working; compile iOS and tvOS once at the end of a phase.
- Commit per item on `main`; push only when asked.
