# Werk Native Samsung Tizen 5.5+ Port — Ground-Truth Production Specification

**Target Workspace:** `apps/tizen-native/` (Cargo workspace + `.NET` Tizen host)
**Canonical Feature & Visual Baseline:** Latest `packages/web` + `packages/desktop` (macOS) + `packages/android` (Android TV) + battle-tested Tizen host insights from `packages/tizen`
**Hard Target Platform:** Samsung Q60T (`NikeL`, **Tizen 5.5**, Linux kernel **`4.1.10`**, 32-bit `armv7l` softfp, **`glibc <= 2.24`**, **OpenGL ES 2.0**), forward-compatible with Tizen 6.0–9.0.
**UI Engine:** Rust + **Slint `1.19.1`** (`FemtoVGRenderer` over `OpenGLInterface` on Tizen; `winit` + `mcp` + `live-preview` on macOS).

---

## 0. Codebase Audit & Discrepancies Against External Brief

Deep inspection of the live `werk-aiostreams` repository revealed six architectural ground truths that supersede the external brief:

| # | External Brief Assumption | Ground-Truth Repository Reality | Impact on `apps/tizen-native` |
|---|---|---|---|
| **1** | Client talks directly to AIOStreams manifests, Xtream Codes, M3U/XMLTV, TMDB, TVDB, MDBList, Fanart, OpenSubtitles, and SubDL. | All Werk clients (`packages/web`, `packages/desktop`, `packages/android`, `packages/tizen`) speak the **Jellyfin REST API + `/AIOStreams/*` + `/Werk/Sports/*` extensions** (`packages/web/src/lib/jellyfin/client.ts`). The AIOStreams server aggregates all Stremio addons, debrid/Usenet sources, metadata, subtitles, and IPTV/EPG behind the Jellyfin mount (`/jellyfin` or custom mount path). | `werk-core` implements the complete **Jellyfin + AIOStreams + Werk REST client** (40+ verified endpoints) plus **direct ESPN fallback** (`site.api.espn.com` / `site.web.api.espn.com`) and **Cloudflare Durable Object QR Pairing** (`werk-pair` relay configured in `werk.json`). Zero raw M3U/XMLTV/TMDB/OpenSubtitles client scrapers needed. |
| **2** | Uses Samsung WebAPI `AVPlay` (`webapis.avplay`). | Existing `.NET` host (`packages/tizen/src/TvPlayer.cs`, `Tizen.NET.Sdk/1.2.1`, `tizen40`) uses **`Tizen.Multimedia.Player`** bound to a lowered `ElmSharp.Window("video") { Alpha = true }` with `PlayerDisplayMode.Roi` / `LetterBox`. | Reuse the proven `Tizen.Multimedia.Player` patterns verbatim: `User-Agent`/`Cookie`-only headers, `blank.srt` stall workaround when Slint renders subtitles, coalesced single-flight `SetPlayPositionAsync` seek loop, and `127.0.0.1` `Loopback.cs` server for `data:` trailer HLS manifests. |
| **3** | Canonical tokens live in DTCG `.tokens.json`; 8 default sports leagues. | Canonical tokens live in `packages/web/src/styles/werk/tokens.css` and `DESIGN.md` (no `.tokens.json` in repo). Sports catalog (`packages/core/src/sports/catalog.ts`) defines **30 competitions** with **11 defaults** (`DEFAULT_COMPETITIONS`). | `just sync-tokens` parses `packages/web/src/styles/werk/tokens.css` directly to generate `crates/werk-ui/ui/tokens.slint`. Sports Hub ships all 30 competitions and 11 defaults. |
| **4** | Client-side cache mirrors server SQLite + zstd. | `packages/web/src/lib/cache/store.ts` uses an IndexedDB store (`aiostreams-web-cache`) partitioned into 6 categories (`home`, `titles`, `history`, `search`, `artwork`, `account`) with 50 MB default TV budget and 7-day stale cap. | `werk-storage` implements a native **bundled SQLite 3.55 + FTS5 + WAL + `zstd` L2 + `moka` L1** replacement preserving the exact 6 cache categories, per-scope invalidation (`<server>|<user>`), and byte-weighted VRAM/disk budgets. |
| **5** | QR pairing / Watch Party not specified in detail. | Real QR pairing (`packages/web/src/lib/pairing/`, `werk.json`) uses a **10-char Crockford Base32 code**, **PBKDF2-HMAC-SHA256 (600,000 iterations, salt `werk-pair-2`) → 16-byte relay ID + 32-byte AES-256-GCM key**, polling `<pairRelay>/v1/{id}` every 2s (5m TTL). Watch Party (`packages/web/src/lib/party/`) uses the same crypto (100,000 iterations, salt `aiostreams-party-1`). | `werk-core::pairing` and `werk-core::party` implement wire-compatible PBKDF2 + AES-256-GCM (`ring` + `base64`) so any phone running Werk `#/pair` signs in the native Tizen TV seamlessly. |
| **6** | Settings assumed flat local config. | Real settings (`packages/web/src/lib/settings/store.ts` & `index.ts`) use a **3-tier inheritance model**: `synced` (server `/DisplayPreferences/aiostreams-web` with per-profile + `everyone` doc + `~` sentinel), `device` (local + `d:<key>` default from `everyone`), and `local` (device-only), organized into 4 groups (**Watching**, **Browsing**, **Look and feel**, **App**). | `werk-core::settings` implements full bidirectional sync with `/DisplayPreferences/aiostreams-web` + local SQLite persistence, preserving 100% of settings and multi-profile owner editing (`Settings for: You / Everyone / Profile`). |

---

## 1. Exact Feature & Settings Parity Matrix

### 1.1 Routes & Screens (`packages/web/src/router.tsx` & `packages/web/src/app.tsx`)

Every single screen and overlay from the desktop/Android TV baseline maps 1-to-1 to a native Slint screen and Rust controller:

| Baseline Route / Component | Real Repo Source | Native Module (`werk-ui` / `werk-core`) | Tizen 5.5 Specifics |
|---|---|---|---|
| **Branded Loading Screen & Chime** | `packages/web/index.html`, `werk-sound/werk-chime.mp3`, `werk-stinger.mp3` | `ui/screens/splash.slint`, `tizen-host/SfxBridge.cs` | 60fps GLES2 motion branding that doubles as the **first-paint boot gate**: absorbs `1x1` surface settlement, GL/font warm-up, SQLite/session hydration, and startup frame-time probe before revealing full UI; once/day full intro (`werk-intro-day`), compact branded hold on repeat launches, skip once hydrated, `WavPlayer` chime (gated by `werk-sound`). |
| **Server List / Add Server** | `packages/web/src/app/servers/page.tsx` | `ui/screens/servers.slint`, `core/servers.rs` | Saved servers list, URL entry via native Tizen IME (`Keyboard.cs`), "Set up with phone" QR button, reachability probe (`/System/Info/Public`). |
| **QR Phone Pairing (`PairScreen`)** | `packages/web/src/features/pairing/pair-screen.tsx`, `lib/pairing/client.ts` | `ui/screens/pair.slint`, `core/pairing.rs` | Native `qrcode` rasterized onto `slint::Image`, formatted `XXXXX-XXXXX` code, 2s relay poll against `werk.json` `pairRelay`, "Sign in as NAME on HOST?" confirmation + "Not me" reject, optional device settings copy (`PairSettings`). |
| **Sign-In / Quick Connect / Unreachable** | `packages/web/src/app/sign-in/page.tsx` | `ui/screens/sign_in.slint`, `core/session.rs` | Username/password (`/Users/AuthenticateByName`), Quick Connect (`/QuickConnect/Initiate` + `/QuickConnect/Connect` + `/Users/AuthenticateWithQuickConnect`), PIN sign-in, Unreachable retry screen. |
| **User / Profile Picker (`SharedPicker`)** | `packages/web/src/app.tsx`, `lib/profiles.ts` | `ui/screens/user_picker.slint`, `core/profiles.rs` | Cross-server & multi-profile avatars (`/AIOStreams/Users`), PIN pad entry (`/AIOStreams/Token`), `askWho` on launch / after 30m idle. |
| **Home (`/`)** | `packages/web/src/app/home/page.tsx`, `features/home/` | `ui/screens/home.slint`, `core/home.rs` | Hero banner (`rotate` / `follow` / `corner` modes, configurable interval), Continue Watching (`/UserItems/Resume`), Next Up (`/Shows/NextUp`, merge option), Live Now row, customizable row order/pin/hide (`homeRows` + Arrange Home modal). |
| **Discover / Catalogs (`/discover`, `/discover/$viewId`)** | `packages/web/src/app/discover/page.tsx` | `ui/screens/discover.slint`, `core/catalog.rs` | Library switcher (`/UserViews`), kind tabs, genre filter (`/Genres`), sort picker, random pick, remembers last catalog per type (`rememberCatalog`). |
| **Sports Hub (`/sports`)** | `packages/web/src/app/sports/page.tsx`, `features/sports/` | `ui/screens/sports_hub.slint`, `core/sports/` | Date strip, **Lead Match** hero card (`lead.ts`), Followed Teams & Pinned competitions, all **30 competitions** (11 defaults), live 30s polling, **Spoiler Mode** score masking, League Picker modal, direct Watch-on-Match channel finder. |
| **Competition Detail (`/sports/$sport/$league`)** | `packages/web/src/app/sports/competition/page.tsx` | `ui/screens/sports_competition.slint` | Month fixtures, Standings table with promotion/relegation zone color bars, Teams grid. |
| **Match Detail (`/sports/$sport/$league/match/$eventId`)** | `packages/web/src/app/sports/match/page.tsx` | `ui/screens/sports_match.slint` | Live 20s polling, Timeline key events (goals, cards, subs, VAR), Match Stats bar comparisons, Lineups + tactical pitch formation (`pitch.tsx`), MMA/F1 Bouts/Sessions, **Watch Feeds** sheet powered by 4-signal Sports-to-IPTV matcher. |
| **Team Detail (`/sports/$sport/$league/team/$teamId`)** | `packages/web/src/app/sports/team/page.tsx` | `ui/screens/sports_team.slint` | Follow/Unfollow toggle (`sportsTeams`), mini-standings slice (3 rows around team), upcoming fixtures (10), recent results (8). |
| **Live TV & Full EPG (`/live`)** | `packages/web/src/app/live-tv/page.tsx`, `features/live-tv/` | `ui/screens/live_tv.slint`, `core/live_tv.rs` | Channels view (leads with "On Now", favourites first, merged duplicate feeds via `channelKey()`), **Full Time-Grid TV Guide / EPG** (`/LiveTv/Programs`, `/LiveTv/GuideInfo`), channel details modal, channel number keypad entry, live reminders, `Previous Channel` shortcut & `Now` overlay, automatic dead-feed failover (`useFailover`). |
| **Calendar (`/calendar`)** | `packages/web/src/app/calendar/page.tsx` | `ui/screens/calendar.slint`, `core/calendar.rs` | Upcoming episodes/releases (`/Shows/Upcoming`), **Month grid** and **Agenda list** views, shared filter bar. |
| **Search (`/search`)** | `packages/web/src/app/search/page.tsx` | `ui/screens/search.slint`, `core/search.rs` | Instant local **SQLite FTS5 + `nucleo-matcher`** fuzzy search over cached items/channels/teams + live `/Search/Hints` & `/Items?SearchTerm=` queries, `combineSearch` toggle, persistent search history (`search-history.ts`). |
| **Favourites / Playlists (`/favourites`)** | `packages/web/src/app/favourites/page.tsx`, `features/playlists/` | `ui/screens/favourites.slint`, `core/playlists.rs` | Favourites filter by kind (`Movie`, `Series`, `TvChannel`, etc.), custom Playlists CRUD & reorder (`/Playlists/*`). |
| **History / Activity (`/history`)** | `packages/web/src/app/history/page.tsx` | `ui/screens/history.slint`, `core/history.rs` | Watch history (`/AIOStreams/History`), active sessions (`/Sessions`, `/AIOStreams/Activity`), Clear History, Export History JSON. |
| **Title Detail (`/item/$itemId`)** | `packages/web/src/app/item/page.tsx` | `ui/screens/item_detail.slint`, `core/item.rs` | Backdrop + optional art-wash, smart Play button (`Play` / `Resume 41:20` / `Play S2 E5`) with focus-triggered stream preload (`preloadVersions`), Ratings, Overview, Cast/Crew, **Season/Episode Picker** (row/list layouts, spoiler blur on unwatched episodes, mark played up to), Collections, Similar items, Trailers. |
| **Person Detail (`/person/$personId`)** | `packages/web/src/app/person/page.tsx` | `ui/screens/person.slint` | Bio, filmography credits grid. |
| **Stream / Version Selector** | `packages/web/src/features/versions/` | `ui/components/version_picker.slint`, `core/versions.rs` | Quick filters (`quickFilters`), format/HDR/audio badges (`versionBadges`), Tizen 5.5 hardware capability ranking, unaired warning dialog. |
| **Full Player & OSD (`/play/$itemId`, `/play/trailer/$itemId`, `/play/link`)** | `packages/web/src/app/player/page.tsx`, `features/player/`, `lib/playback/` | `ui/screens/player.slint`, `core/playback/`, `tizen-host/TvPlayer.cs` | Transparent `VideoHole` over `Tizen.Multimedia.Player`, Braun OSD, Trickplay scrub thumbnails (`/Videos/{id}/Trickplay`), Chapters, Segment skip (`Intro`/`Recap`/`Outro`/`Preview`/`Commercial`), Next Episode countdown + Still Watching prompt, Audio/Subtitle track pickers, **Custom Slint Subtitle Overlay** (`rsubs-lib` + `blank.srt`), Subtitle Sync offset, **Sleep Timer** (with audio fade + Undo), **Pause Screen** (dot-matrix watermark + metadata), **Mini-Player** (ROI window hole), **Why Won't It Play** diagnostics (`diagnose.ts`), Playback Stats HUD, Watch Party chat/reactions overlay, Remote Control receiver. |
| **Settings (`/settings`)** | `packages/web/src/app/settings/page.tsx` | `ui/screens/settings.slint`, `core/settings/` | Wide 2-column TV layout (240px grouped tab sidebar + scrollable panel), Settings Search, multi-profile owner switcher (`Settings for: You / Everyone / Profile`), all 4 groups & all TV-relevant sections + **TV Diagnostics** + **UI Sound Effects** toggle. |

### 1.2 Complete Settings Parity Matrix (`packages/web/src/lib/settings/index.ts`)

100% of settings from `packages/web/src/lib/settings/index.ts` are mapped below, including their exact persistence tier (`synced` = server `/DisplayPreferences/aiostreams-web`, `device` = local with `everyone` default `d:<key>`, `local` = device-only):

| Group | Section | Setting Keys & Values | Tier | Tizen 5.5 Implementation |
|---|---|---|---|---|
| **Watching** | **Playback** | `autoPlayFirst`, `preloadVersions`, `chapterSkips`, `segment.{Intro,Recap,Outro,Preview,Commercial}` (`ask`/`skip`/`none`), `quickFilters`, `badges`, `next.{prompt,lead,countdown,fallbackFirst,stillWatching,skipFillers,skipRecaps,markUnaired}`, `party.{messages,reactions,reactionSet,speedSync}` | `synced` | Full parity in `werk-core::playback` & `werk-core::party`. |
| **Watching** | **Player** | `player.{choice,link,engine,cacheSize,quality,back,pictureInPicture,miniCorner}`, `controls.{seekStep,volumeStep,holdRate,thumbnails,timeLeft,clock}`, `failover.{enabled,parallel,stagger,grace}`, `video.{fit,hardwareDecoding,dolbyVision,frameRate,tunneling,gpuSubtitles,upscaling,superResolution,hdrOutput}` | `device` / `local` | `player.quality` (max bitrate transcode cap), `player.back` (`stop`/`minimise`), `controls.*`, `failover.*`, `video.fit` (`fit`/`crop`/`stretch` → `LetterBox`/`CroppedFull`/`FullScreen`) wired directly to `TvPlayer.cs`. Desktop/Android-only hardware toggles (`engine`, `tunneling`, `upscaling`, `mpv` options) preserved in schema for sync compatibility, gracefully hidden or marked "Hardware Managed (Tizen)" in TV UI. |
| **Watching** | **Audio** | Server preferred audio language (`/Users/Configuration`), `audio.{channels,device,passthrough,passthroughFormat.*,dialogueBoost,nightMode,delayMs,ac3Encode}` | `server` / `device` | Server audio language preference fully editable; `Tizen.Multimedia.Player` native track selection + `delayMs` / passthrough capability flags surfaced cleanly; software-only DSP toggles (`dialogueBoost`, `nightMode`) documented as unavailable on Tizen `Player` hardware pipeline unless decoded. |
| **Watching** | **Subtitles** | Server subtitle language/mode (`/Users/Configuration`), `subtitle.{size,font,fontFile,bold,textColor,outline,outlineColor,shadow,backgroundColor,backgroundOpacity,overrideStyled,position,hdrBrightness}` | `server` / `synced` / `device` | **100% full parity** rendered natively in Slint (`SubtitleOverlay.slint`) via `rsubs-lib` synchronized to `TvPlayer` playhead (`positionMs`) — bypasses Tizen's buggy native subtitle renderer (`blank.srt` trick). `hdrBrightness` defaults to `80%` on TV. |
| **Browsing** | **Home** | `featured` (`auto`/up to 4 sources), `homeRows` (order/pin/hide), `mergeNextUp`, `heroMode` (`rotate`/`follow`/`corner`), `heroSeconds` (`5..30`) | `synced` | Full parity + native D-pad "Arrange Home" reorder screen. |
| **Browsing** | **Live & Sports** | `liveTv` (`home`/`nav`/`off`), `liveMerge`, `liveFavouritesFirst`, `sports` (`home`/`nav`/`off`), `spoilers` (`blurSpoilers`), `sportsLeagues` (30 competitions), `sportsTeams`, `sportsLanguages`, `sportsRegions`, `sportsBroadcasters`, `sportsQuality` (`ANY`/`HD`/`FHD`/`4K`) | `synced` | Full parity in `werk-core::sports` & `werk-core::live_tv`. |
| **Browsing** | **Posters & Titles** | `posterSize` (`small`/`medium`/`large`), `posterLines` (`title`,`year`), `episodeLayout` (`auto`/`row`/`list`), `cardPreview`, `trailer.{cards,hero,item}`, `trailerSound` | `synced` / `device` | Full parity. Inline card/hero trailer playback uses `TvPlayer.Place(roi)` + `Loopback.cs`. |
| **Look and feel** | **Interface** | `language` (30 locales from `packages/web/src/locales/*.po`), `timeFormat` (`auto`/`12`/`24`), `combineSearch`, `startPage`, `tvNavigation` (`rail`/`top`), `railShape` (`docked`/`floating`/`corner`), `railNames` (`auto`/`always`/`never`), `topBar` (`pill`/`bar`/`fade`), `tabNames` (`shown`/`hidden`), **Native UI Sound Effects** (`werk-sound` toggle: startup chime + D-pad SFX) | `synced` / `device` | Full TV navigation layouts + native `WavPlayer` SFX toggle (with automatic fallback/mute if audio focus conflicts with `TvPlayer`). |
| **Look and feel** | **Theme** | `werk-theme` (`system`/`light`/`dark`), `theme.colors.{accent,background}`, `theme.glassSurface` (`solid`/`frosted`/`liquid`), `theme.artBackground` (`item`/`browse`/`other`), `theme.artGlass`, `theme.{customCss,serverCss,cssItems}`, **Visual Effects Tier** (`visualEffects`: `auto`/`full`/`light`) | `synced` / `device` | Warm Carbon Dark / Warm Paper Light + custom accent/background color overrides applied live to `WerkTokens` global. `visualEffects` (`auto` default) is calibrated by the startup frame-time probe during the branded loading screen and gates glass/art-wash/transition weight on Q60T GLES2. CSS items preserved in synced store (N/A for native Slint rendering, noted clearly). |
| **App** | **Account** | Profile info, Switch User, Sign Out, Change Server, `account.askWho`, Quick Connect approval | `local` / `device` | Full parity + QR Phone Re-Pair option. |
| **App** | **Cache** | `cache.{enabled,maxStaleDays,maxSizeMb}` (default `50 MB` on TV), `cache.categories.{home,titles,history,search,artwork,account}`, per-category usage breakdown + Clear Cache | `local` | Direct SQLite `werk_cache` telemetry & one-click category pruning. |
| **App** | **TV Diagnostics** | Live RSS / Swap / `MemAvailable`, GLES2 FPS / frame-pace telemetry, VRAM `moka` texture budget usage, recent errors (`host.log` + `werk.log`), "Why Won't It Play" 4-check wizard, Send Report (`/AIOStreams/Reports`) | `local` | Ported from `packages/web/src/app/settings/diagnostics.tsx` + `Inspection.cs` telemetry. |
| **App** | **About & Updates** | App version, Tizen version & TV model, server version, `app.updateChannel` (`installed`/`stable`/`nightly`), SHA-256 `libwerk_tizen.so` self-updater check/apply, OSS licenses | `local` | Full parity with `SelfUpdater.cs`. |

---

## 2. Design System & Visual Fidelity Spec

### 2.1 Token Single Source of Truth (`just sync-tokens`)

Canonical tokens live in `packages/web/src/styles/werk/tokens.css` and `DESIGN.md`. A deterministic generator script (`apps/tizen-native/scripts/sync-tokens.mjs`) parses `tokens.css` and emits `crates/werk-ui/ui/tokens.slint` (`export global WerkTokens { ... }`).

**Exact Verified Palette (`tokens.css`):**

| Token | Warm Carbon Dark (Default) | Warm Paper Light | Usage |
|---|---|---|---|
| `signal` | `#e64415` | `#e64415` | Progress bars, active nav icon, play knob, row numerals, sign-in bar |
| `brand` | `#f0562a` | `#c8370f` | Text-safe signal orange |
| `on-signal` | `#141413` | `#141413` | Text/icons over signal orange pills |
| `canvas` | `#141413` | `#f2f0ea` | Root background |
| `surface` (`paper`) | `#1b1b19` | `#fbfaf7` | Cards, panels, modals |
| `raised` | `#242422` | `#ffffff` | Elevated cards, focused pills, sheets |
| `hairline` | `#34332f` | `#d9d5cb` | 1px structural borders |
| `ink` | `#f3f2ee` | `#141413` | Primary text & focus ring (`--ring`) |
| `ink-2` | `#c8c4bb` | `#4a4944` | Secondary copy |
| `ink-3` | `#96938a` | `#636058` | Muted timestamps, captions |
| `ok` / `warn` / `error` | `#2e9e62` / `#d99b26` / `#c93b3b` | `#2e9e62` / `#d99b26` / `#c93b3b` | Semantic badges & diagnostics |

**Radii & Spacing Scale:**
- Spacing: `xs = 4px`, `sm = 8px`, `md = 16px`, `lg = 24px`, `xl = 32px`, `2xl = 48px`, `safe-x = 64px` (10-foot TV overscan margin on 1920×1080).
- Radii: `radius-card = 14px` (`0.875rem`), `radius-panel = 16px` (`1rem`), `radius-pill = 9999px`.

### 2.2 Typography & ARMv7 Glyph-Atlas Discipline

Bundle the exact Werk fonts from `packages/web/src/styles/werk/fonts-premium/` (converted to `.ttf`/`.otf` at build time if required by `FemtoVG`/`fontdue`, or loaded directly if `.woff2` is decoded via `wuff`):
- **Display / Headings:** `Akzidenz-Grotesk Pro` (`700` Bold, `800` Super).
- **UI & Body:** `ABC Diatype` (`400`, `500`, `700`). Sentence case everywhere — **zero all-caps captions**.
- **Player Timecodes Only:** `ABC Diatype Mono` (`400`). Never used for general metadata.

**Discrete 1080p TV Type Scale (Zero Dynamic `font-size` Animations):**
To prevent `FemtoVG` glyph-atlas thrashing on 32-bit ARMv7, every text element MUST bind to one of these fixed discrete sizes and **never animate `font-size`**:
- `display`: `72px` (Akzidenz 800, line-height `0.92`, tracking `-0.028em`)
- `page-title`: `48px` (Akzidenz 800, line-height `0.95`, tracking `-0.025em`)
- `row-title`: `28px` (Akzidenz 700, line-height `1.05`, tracking `-0.018em`)
- `section-title`: `22px` (Akzidenz 700, line-height `1.10`, tracking `-0.015em`)
- `card-title`: `18px` (Akzidenz 700, line-height `1.20`, tracking `-0.012em`)
- `body`: `18px` (Diatype 400, line-height `1.50`)
- `label`: `16px` (Diatype 700, line-height `1.25`)
- `caption`: `14px` (Diatype 400, line-height `1.30`)
- `numeric`: `18px` (Diatype Mono 400 — player timecodes only)

### 2.3 Shared Werk Primitives (`crates/werk-ui/ui/primitives/`)

1. `WerkCard.slint` (Poster 2:3, Wide 16:9, Episode, Channel, Match) — crisp 3px `ink` focus ring (`2px` offset), optional subtle elevation border, **no** expensive drop shadows or `scale()` reflows on Q60; focus indicated by instant border ring + tonal lift (`surface` → `raised`).
2. `WerkRow.slint` — horizontal virtualized rail with row numeral in `signal` orange, smooth D-pad `ensure-visible` horizontal centering, and off-screen texture eviction callbacks.
3. `WerkPillButton.slint` & `WerkFilterChip.slint` — `9999px` radius, `signal` primary / `raised` secondary / ghost variants, Phosphor Bold vector icons.
4. `WerkSheet.slint` — modal / slide-over panel (Version Picker, Track Selector, Sleep Timer, Arrange Home, Watch Party, Why Won't It Play) with opaque/translucent matte carbon backdrop (`high_gpu_effects` gates `backdrop-blur`).
5. `WerkEmptyState.slint` — structured empty/error state with icon, title, concise description, and primary action pill.
6. `WerkNav.slint` — supports both `top` (`pill`/`bar`/`fade`) and `rail` (`docked`/`floating`/`corner`) TV navigation modes, `BrandLogo` mark/wordmark top-left, active item pill + `signal` orange Phosphor Bold icon.
7. `WerkProgress.slint` & `WerkSkeleton.slint` — `signal` orange progress bar + static/pulse-gated tonal skeleton blocks.
8. `WerkTagPill.slint` & `WerkDotMatrix.slint` — format/HDR/resolution/confidence badges + Braun T3 dot-matrix watermark for Sign-In, Settings header, and Pause screen.

### 2.4 Branded Loading Screen (First-Paint Gate) & Optional `WavPlayer` SFX

- **Motion Branding as Boot & First-Paint Gate (`ui/screens/splash.slint`):** Rather than showing a generic spinner or risking a black-screen / unstyled first paint on cold TV boot, Werk's branded startup animation acts as the deterministic loading gate before mounting the full UI:
  - **Surface-Ready Guard:** `tizen-host` and `werk_resize()` ignore degenerate initial EGL surface dimensions (`width < 320 || height < 240`, including Samsung's known `1x1` first-frame surface bug) and defer frame latch until real 1080p dimensions arrive.
  - **Parallel Background Warm-Up:** While the branded loading screen renders at 60fps, Rust concurrently warms the GLES2 glyph atlas (Akzidenz/Diatype), opens SQLite WAL, restores `servers` + `kv_settings` + `SessionManager`, hydrates initial Home/Profile data from the L2 `zstd` cache, and runs a lightweight **startup frame-time probe** (measuring frame pacing over the initial animated frames to auto-select `Full` vs. `Light` visual effects when `visualEffects == auto`).
  - **Choreography (`viewBox 668×246`, pure Slint vector `Path` / `Rectangle`):**
    1. `0–50ms`: Dark carbon canvas `#141413` + trigger `werk_host_play_sfx(SFX_CHIME)` (pre-converted 48kHz 16-bit PCM `.wav` from `packages/web/werk-sound/werk-chime.mp3`).
    2. `50–500ms`: 3×3 dot matrix snaps in (`40ms` stagger); top-right dot (`cx=656, cy=14`) ignites `#3a3937` → `#e64415` at `80ms`.
    3. `380–1700ms`: `W`, `E`, `R`, `K` vector paths rise (`translateY 28px → 0`, `opacity 0 → 1`, `130ms` stagger).
    4. `800–2500ms`: Bottom signal bar (`#e64415`, `588×8`) draws left-to-right (`width: 0 → 100%`).
    5. `>= 2500ms` (or immediately on repeat same-day launches): Crossfade into the fully hydrated target screen (Home / User Picker / Servers) only once **both** `surface_valid && hydration_ready` are true (bounded by a `4s` offline/timeout ceiling so unreachable servers never stall boot). Any remote key press skips remaining motion once `hydration_ready` is true — never revealing an empty/half-painted frame.
- **Native UI SFX (`tizen-host/SfxBridge.cs`):** Uses `Tizen.Multimedia.WavPlayer.Start(wavPath, AudioStreamPolicy(AudioStreamType.Media))` for `chime.wav`, `focus.wav`, `confirm.wav`, `back.wav`. Controlled by Settings → Interface → **Sound effects** (`werk-sound`). **Hard Safety Gate:** Automatically mutes UI SFX while `TvPlayer` is active (`Playing`/`Preparing`) so `WavPlayer` never steals audio focus or stalls `Tizen.Multimedia.Player`; if Q60 hardware testing shows >40ms latency or audio glitches, SFX defaults to `chime-only` or `off` without blocking the app.

### 2.5 VRAM, Image Pipeline & `FemtoVG` GLES2 Budget (Q60T Guardrails)

- Never upload full 2K/4K TMDB posters directly to GLES2 textures.
- **Strict Decode & Downscale Rules (`werk-storage::images`):**
  - Poster card (`2:3`): resize to max `260×390` (`~405 KB` RGBA)
  - Wide card (`16:9`): resize to max `420×236` (`~396 KB` RGBA)
  - Hero backdrop: resize to max `1280×720` (`~3.6 MB` RGBA, single active texture)
  - Club crest / Channel logo: resize to max `96×96` (`~37 KB` RGBA; `resvg` rasterizes SVG crests once and caches PNG in SQLite L2)
- **L1 RAM Texture Budget (`moka`):** Hard byte-weight cap of **`48 MiB`** on Tizen 5.5 (`128 MiB` on macOS preview). Eviction listener drops `slint::Image` handles for off-screen rails immediately.
- **`FemtoVG` GLES2 Discipline & Adaptive Visual Effects (`Auto` / `Full` / `Light`):** Avoid per-card runtime stencil clipping, blurs, and drop shadows during rapid D-pad rail scrolling (prefer pre-baked/simple rounded textures and instant 3px focus rings). If the startup frame-time probe detects frame pacing below target on Q60T (or user selects `Light`), `visualEffects` automatically disables frosted glass overlays, backdrop art-washes, and non-essential transitions to keep navigation locked at 60fps.

### 2.6 Golden Frame Checklist (Slint MCP Visual Verification)

Every milestone must pass automated 1920×1080 screenshot capture and visual diffing via Slint MCP (`SLINT_BACKEND=headless SLINT_MCP_PORT=8080`) for:
1. `golden_splash_mid` & `golden_splash_final` (Dark)
2. `golden_servers_and_pair_qr` (Dark + Light)
3. `golden_home_hero_and_rails` (Dark + Light, focus ring on card 1 and nav tab)
4. `golden_sports_hub_live` (with Lead Match, Spoiler Mode ON vs OFF)
5. `golden_sports_match_lineups_and_feeds`
6. `golden_live_tv_epg_grid`
7. `golden_item_detail_series_episodes`
8. `golden_version_picker_sheet`
9. `golden_player_osd_and_custom_subtitles` (transparent VideoHole verified)
10. `golden_settings_wide_and_diagnostics`

---

## 3. Architecture, Module Boundaries & Crate Manifest

### 3.1 Workspace Layout (`apps/tizen-native/`)

```text
apps/tizen-native/
├── Cargo.toml                        # Workspace root + shared dependency pins
├── justfile                          # fmt, lint, test, sync-tokens, preview-mcp, build-tizen, package-tpk
├── scripts/
│   ├── sync-tokens.mjs               # Parses packages/web/src/styles/werk/tokens.css -> tokens.slint
│   ├── lint-slint-tokens.mjs         # Bans raw #hex, px font/spacing literals in screen .slint files
│   └── check-glibc.sh                # readelf -V assertion: zero GLIBC_>2.24 symbols
├── assets/
│   ├── fonts/                        # Akzidenz 700/800, Diatype 400/500/700, Diatype Mono 400
│   ├── sfx/                          # 48kHz PCM WAVs (chime, focus, confirm, back)
│   └── icons/                        # Phosphor Bold SVGs + werk-mark / werk-wordmark SVGs
├── crates/
│   ├── werk-core/                    # Pure Rust domain: Jellyfin/AIOStreams client, Session/Auth,
│   │                                 # QR Pairing, Watch Party, Sports Hub + ESPN fallback +
│   │                                 # 4-signal nucleo-matcher, Live TV/EPG lineup & failover,
│   │                                 # Stream ranker (Q60 capability profile), Subtitle parser,
│   │                                 # 3-tier Settings sync, PlaybackController trait
│   ├── werk-storage/                 # Bundled SQLite 3.55 + FTS5 + WAL + rusqlite_migration +
│   │                                 # r2d2_sqlite + moka L1 + zstd L2 + zune-jpeg/fast_image_resize/resvg
│   ├── werk-ui/                      # Slint 1.19.1 UI: generated tokens.slint, 8 primitives,
│   │                                 # splash + all 16 screens + sheets + VideoHole + SubtitleOverlay
│   ├── werk-desktop-preview/         # 1920x1080 macOS preview (winit + FemtoVG, Samsung remote keys,
│   │                                 # mock TvPlayer, opt-in --features mcp,live-preview)
│   └── werk-tizen-ffi/               # cdylib -> libwerk_tizen.so (armv7-unknown-linux-gnueabi.2.24)
│                                     # Slint Platform + WindowAdapter + OpenGLInterface + cbindgen C ABI
└── tizen-host/                       # Minimal .NET 8 / tizen40 .tpk (~300 LOC core + proven helpers)
    ├── WerkTizen.csproj
    ├── tizen-manifest.xml            # appid: club.werk.tizen, api-version="4.0", profile="tv"
    ├── Program.cs                    # TVGLApplication + lowered video Window + memfd_create loader
    ├── NativeBridge.cs               # Auto-synced P/Invoke bindings matching werk_tizen.h
    ├── TvPlayer.cs                   # Tizen.Multimedia.Player + blank.srt + ROI + coalesced seek
    ├── Loopback.cs                   # 127.0.0.1 server for data: trailer manifests
    ├── Keyboard.cs                   # Native Tizen IME Entry + XF86Back exclusive grab
    ├── SfxBridge.cs                  # Tizen.Multimedia.WavPlayer (gated on active video)
    ├── RemoteInput.cs                # Samsung TV keycodes -> WerkKey enum
    ├── SelfUpdater.cs                # SHA-256 verified libwerk_tizen.so atomic swap
    └── Inspection.cs                 # #if INSPECTABLE port 8124 telemetry & log server
```

### 3.2 Verified Crate Manifest (ARMv7 / Linux 4.1.10 Safe)

All crates explicitly forbid `io_uring`, `epoll_pwait2`, `statx`, `clone3`, Vulkan, WebGPU, `aws-lc-sys`, and system OpenSSL:

| Crate | Version / Target | Features & ARMv7 / Linux 4.1.10 Notes |
|---|---|---|
| `slint`, `slint-build` | `1.19.1` | Tizen: `default-features = false, features = ["compat-1-2", "std", "renderer-femtovg", "opengl"]`. Preview: adds `backend-winit`; MCP strictly behind optional feature `mcp` (`slint/mcp`, `slint/live-preview`). |
| `tokio` | `1.x` | `rt-multi-thread`, `net`, `time`, `sync`, `macros`. Uses `epoll` (zero `io_uring`). Cap `worker_threads(2)` on Q60. |
| `reqwest` | `0.13.x` | `default-features = false, features = ["rustls-tls-webpki-roots-no-provider", "http2", "gzip", "zstd", "json", "stream"]` + explicit `rustls::crypto::ring::default_provider().install_default()`. **Never** `aws-lc-rs` or `native-tls`. |
| `reqwest-middleware`, `reqwest-retry`, `governor` | latest compatible | Exponential backoff on 429/5xx, token-bucket rate limiting for ESPN & Jellyfin batch calls. |
| `rusqlite`, `rusqlite_migration`, `r2d2_sqlite` | `0.44.x` (or latest bundled SQLite 3.5x) | `features = ["bundled", "bundled-full", "serde_json", "jiff", "functions"]`. Enables FTS5 + JSON1 + WAL statically with zero OS SQLite dependency. |
| `moka` | `0.12.x` | `features = ["future"]`. Byte-weighted L1 RAM cache for decoded `slint::Image` and hot queries. |
| `zstd` | `0.13.x` | L2 compressed JSON/image blobs in SQLite (level 3 fast compression). |
| `zune-jpeg`, `image`, `fast_image_resize`, `resvg` | `0.5.x` / `0.25.x` / `6.2.x` / `0.45.x` | Fast JPEG decode + SIMD/scalar downscale to exact card dimensions before GLES2 upload; `resvg` only for SVG crests. |
| `nucleo-matcher` | `0.3.1` | Fast fuzzy matching for Search + Sports-to-IPTV channel matcher. |
| `jiff` | `0.2.x` | `features = ["serde", "tzdb-bundle-always"]`. Bundled IANA tzdb avoids stale 2020 TV `/usr/share/zoneinfo`. |
| `rsubs-lib` | latest | Parses SRT / VTT / ASS external & sidecar subtitles for custom Slint rendering. |
| `qrcode` | `0.14.x` | Native QR matrix generation for `#/pair` onboarding. |
| `ring`, `sha2`, `hmac`, `base64` | latest | PBKDF2-HMAC-SHA256 + AES-256-GCM for QR Pairing & Watch Party; SHA-256 for `.so` self-updater. |
| `serde`, `serde_json`, `thiserror`, `anyhow`, `tracing`, `tracing-subscriber` | latest | Typed DTOs, structured errors, rolling file + port 8124 log sink. |
| `cbindgen`, `wiremock`, `cargo-nextest` | dev/build | Auto-generated `werk_tizen.h` C ABI header; offline HTTP mocking & fast parallel test runner. |

### 3.3 Flat C ABI Contract (`werk-tizen-ffi` ↔ `tizen-host`)

`cbindgen` generates `tizen-host/werk_tizen.h` from `crates/werk-tizen-ffi/src/abi.rs`. All strings are UTF-8 null-terminated; all callbacks execute on the Tizen `EcoreMainloop` thread or marshal via `EcoreMainloop.PostAndWakeUp`:

- **Host → Rust (`libwerk_tizen.so` exports):**
  - `WerkApp* werk_init(const WerkHostConfig* cfg, const WerkHostCallbacks* cbs)` — passes `data_dir`, `cache_dir`, `res_dir`, `tizen_version`, `model_name`, `device_id`, `locale`, EGL `get_proc_address` / `make_current` / `swap_buffers`, and callbacks.
  - `void werk_resize(WerkApp* app, uint32_t width, uint32_t height, float scale)`
  - `void werk_render_frame(WerkApp* app)` — drives `slint::platform::update_timers_and_animations()` and `FemtoVGRenderer::render()`.
  - `void werk_on_key(WerkApp* app, WerkKey key, bool pressed)` — Samsung remote keys (`Up`, `Down`, `Left`, `Right`, `Enter`, `Back`, `Play`, `Pause`, `PlayPause`, `Stop`, `FastForward`, `Rewind`, `ChannelUp`, `ChannelDown`, `PreviousChannel`, `Info`, `Guide`, `Red`, `Green`, `Yellow`, `Blue`, `Digit0..9`, `Exit`).
  - `void werk_on_ime_result(WerkApp* app, const char* text, bool submitted)`
  - `void werk_on_player_state(WerkApp* app, const WerkPlayerState* state)` — `position_ms`, `duration_ms`, `paused`, `buffering`, `seeking`, `speed`, `video_w`, `video_h`, `fps`, `audio_idx`, `sub_idx`, `idle`.
  - `void werk_on_player_tracks(WerkApp* app, const char* tracks_json)`
  - `void werk_on_player_event(WerkApp* app, WerkPlayerEvent ev, const char* detail)` — `Loaded`, `Restart`, `Eof`, `Error`, `Interrupted`.
  - `void werk_on_subtitle_text(WerkApp* app, const char* text, uint32_t duration_ms)`
  - `void werk_lifecycle(WerkApp* app, WerkLifecycle ev)` — `Pause`, `Resume`, `LowMemory` (triggers aggressive `moka` eviction!), `Terminate`.
  - `void werk_destroy(WerkApp* app)`
- **Rust → Host (`WerkHostCallbacks` function pointers):**
  - `request_redraw()` — schedules next GL frame on `TVGLApplication`.
  - `player_load(const char* url, const char* user_agent, const char* cookie, int64_t start_ms, bool use_blank_srt)`
  - `player_set_paused(bool paused)`, `player_seek(int64_t position_ms)`, `player_set_speed(float rate)`, `player_set_tracks(int32_t audio_idx, int32_t sub_idx)`, `player_set_fit(uint8_t fit_mode)`, `player_set_roi(bool enabled, int32_t x, int32_t y, int32_t w, int32_t h)`, `player_stop()`
  - `ime_show(const char* initial_text, uint8_t input_kind)`, `ime_close()`
  - `sfx_play(uint8_t sfx_id)` (`Chime`, `Focus`, `Confirm`, `Back`)
  - `app_exit()`

### 3.4 `Tizen.Multimedia.Player` + Custom Slint Subtitle Sync & Q60 Stream Ranker

- **Video Plane Compositing:** `ElmSharp.Window("video") { Alpha = true }` is created and shown first. `TVGLApplication` EGL window sits directly above it. During playback (fullscreen or ROI mini-player/card trailer), Slint clears the `VideoHole` rectangle to `rgba(0,0,0,0)` so the hardware video plane shows cleanly underneath the 60fps Slint OSD.
- **Custom Slint Subtitle Overlay:** Whenever an external SRT/VTT/ASS subtitle track is selected (or embedded subtitles are toggled to Slint mode), Rust instructs `TvPlayer.cs` to bind `blank.srt` (preventing Tizen's native subtitle stall), parses the subtitle file via `rsubs-lib` into a sorted cue vector, and updates `SubtitleOverlay.slint` in `O(log n)` on every `position_ms` tick (interpolated locally between 250ms/500ms `TvPlayer` reports for crisp cue boundaries). Honors 100% of `SubtitleStyle` settings (size, font, bold, colors, outline, shadow, background opacity, vertical position, and `hdrBrightness` dimming).
- **Q60T Hardware Capability Profile in Stream Ranker:** When `autoPlayFirst` or failover ranks `/Items/{id}/PlaybackInfo` `MediaSources`:
  - **Boost (+):** HEVC/H.264/VP9, HDR10/HDR10+, EAC3/AC3/AAC, direct-play containers (MKV/MP4/HLS).
  - **Penalize (-):** Dolby Vision Profile 7 FEL (no Q60T decode), TrueHD / DTS-HD MA / DTS (2020 Samsung TVs drop DTS audio tracks silently in `Tizen.Multimedia.Player`), AV1 (unsupported on NikeL SoC).
  - All streams remain manually selectable in `VersionPicker`; penalties only govern auto-play ordering and failover priority.

### 3.5 Tizen 4.0–5.5 Host Hardening (UEP Loader, Surface Guard & Media Key Grab)

Field-proven requirements for 2018–2020 Samsung TVs (`tizen40` / Tizen 5.5) under a standard Public certificate:

- **UEP Bypass (`memfd_create` Syscall 385 + In-Memory ELF Loader Fallback):** 2018–2020 Samsung TVs block `dlopen` of native `.so` libraries from the app directory under a Public certificate. `Program.cs` loads `libwerk_tizen.so` into anonymous memory via Linux ARMv7 `memfd_create` (syscall `385`). Gate 1 verifies whether Q60T permits `dlopen("/proc/self/fd/<fd>")` directly and keeps an in-memory ELF loader fallback ready if firmware UEP rejects fd-backed `dlopen`.
- **Degenerate `1x1` First-Frame Surface Guard:** Samsung TVs occasionally report a `1x1` EGL surface on the first frame, causing a persistent black screen if the renderer latches onto it. `Program.cs` and `werk_resize()` reject any surface `< 320×240` and hold the branded loading screen until valid 1080p dimensions arrive.
- **Foreground GL Window Media-Key Grab (No "Not Available" Toast):** On Tizen 4.0–5.5, grabbing `XF86AudioPlayPause` / `XF86AudioPlay` / `XF86AudioPause` on the lowered `ElmSharp.Window("video")` fails to suppress Samsung's system "Not Available" toast because topmost grabs only apply to the foreground window. Bind topmost media-key grabs to the foreground `TVGLApplication` GL/DALi window (and `ecore_wl2_window_keygrab_set(..., TOPMOST)` on Tizen 6+ builds), logging `GLKey.KeyPressedName` on Q60T in Gate 1 so only observed key names are reserved.

---

## 4. Storage, Caching & Networking Spec

### 4.1 Embedded SQLite Schema (`crates/werk-storage/migrations/001_init.sql`)

Single bundled SQLite 3.55 database at `<DirectoryInfo.Data>/werk.db` with `PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA temp_store = MEMORY; PRAGMA cache_size = -8000;` (8 MiB page cache cap). Writes run through a serialized DB actor; reads run on an `r2d2_sqlite` pool (2–4 connections) via `tokio::task::spawn_blocking`.

```sql
-- 1. Saved servers & auth credentials
CREATE TABLE servers (
  base TEXT PRIMARY KEY,
  server_id TEXT NOT NULL DEFAULT '',
  name TEXT NOT NULL DEFAULT '',
  token TEXT,
  user_id TEXT,
  last_user_id TEXT,
  left_user_id TEXT,
  updated_at INTEGER NOT NULL
);

-- 2. Local + cached synced settings (3-tier inheritance mirror)
CREATE TABLE kv_settings (
  scope TEXT NOT NULL,      -- 'device', 'local', 'prefs:<userId>', 'everyone:<everyoneId>'
  key TEXT NOT NULL,
  value TEXT NOT NULL,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (scope, key)
);

-- 3. Tiered L2 Cache (exact 6 categories matching packages/web/src/lib/cache/store.ts)
CREATE TABLE cache_entries (
  id TEXT PRIMARY KEY,
  category TEXT NOT NULL CHECK (category IN ('home','titles','history','search','artwork','account')),
  scope TEXT NOT NULL,      -- '<server>|<user>' or '<server>|' or ''
  etag TEXT,
  content_type TEXT NOT NULL,
  raw_size INTEGER NOT NULL,
  stored_size INTEGER NOT NULL,
  saved_at INTEGER NOT NULL,
  used_at INTEGER NOT NULL,
  payload_zstd BLOB NOT NULL
);
CREATE INDEX idx_cache_cat_used ON cache_entries(category, used_at);
CREATE INDEX idx_cache_scope ON cache_entries(scope);

-- 4. Local FTS5 instant search index (movies, series, live channels, sports teams/competitions)
CREATE VIRTUAL TABLE search_fts USING fts5(
  entity_id UNINDEXED,
  entity_type UNINDEXED,    -- 'item', 'channel', 'team', 'competition'
  scope UNINDEXED,
  title,
  subtitle,
  tags,
  tokenize = 'unicode61 remove_diacritics 2'
);

-- 5. Search history & last playback failure diagnostics
CREATE TABLE search_history (
  scope TEXT NOT NULL,
  term TEXT NOT NULL,
  used_at INTEGER NOT NULL,
  PRIMARY KEY (scope, term)
);
```

### 4.2 Caching, Networking & Resilience Rules

- **L1 (`moka`) + L2 (`zstd` SQLite):**
  - Decoded `slint::Image` textures live in `moka` (`max_capacity = 48 MiB`, byte-weighted by `w * h * 4`).
  - Raw resized PNG/JPEG bytes and JSON API responses live in `cache_entries` compressed with `zstd` level 3.
  - Default TV disk budget: `50 MiB` (`settings.cache.maxSizeMb`), pruning LRU entries to `90%` (`PRUNE_TO = 0.9`) whenever exceeded, with `used_at` touch throttling (`6h`) to avoid write amplification on TV eMMC flash.
- **HTTP, TLS & DNS Resilience (`reqwest` + `rustls`/`ring`):**
  - Sends exact Jellyfin `Authorization: MediaBrowser Client="Werk Tizen", Device="Samsung <Model>", DeviceId="<tizenid>", Version="<ver>", Token="<tok>"` header.
  - Sends `X-AIOStreams-Client`, `X-AIOStreams-Device`, `X-AIOStreams-Platform: tizen` hint headers when server CORS/capability allows (`allowHints`).
  - **DNS Caching & Bounded Retries:** Samsung TV DNS lookups can stall ~5 seconds on cold wake. `werk-core` wraps `reqwest`'s resolver with an in-memory DNS cache (bounded TTL + stale-on-error fallback) and bounded retries so Home/Sports bootstrap never fails with transient lookup timeouts.
  - Default timeout `25s`, automatic `If-None-Match` ETag revalidation, `reqwest-retry` (max 2 retries on 429/502/503/504 with `Retry-After` support), and `governor` rate limiter (10 req/s burst for ESPN fallback).
- **Sports-to-IPTV Pipeline (`werk-core::sports::matcher`):**
  - Exact port of the 4-signal algorithm in `packages/core/src/sports/matcher.ts`: (1) EPG Guide match (`base 92`), (2) Channel name direct event match (`base 88/80/72`), (3) Server channel search (`base 82`), (4) Official/Regional broadcaster match (`base 74/62`), plus language (`+8`), region (`+5`), quality rank (`rank/20`), favourite (`+6`), SD/LQ penalty (`-6`), threshold `>= 55`, top 40 sorted by confidence → qualityRank → name.
  - Augmented with `nucleo-matcher` for fuzzy fallback on heavily abbreviated IPTV channel names while preserving exact deterministic scoring parity on all existing unit test cases.

---

## 5. Tooling, Slint MCP, Lint/Format & Testing Strategy

### 5.1 Slint MCP & AI Skill Scaffolding

- **Slint AI Skill:** Install official `slint-ui/ai-plugins` skill (`npx skills add slint-ui/ai-plugins --skill slint`) so agents have full Slint 1.19.1 diagnostics and layout idioms.
- **Embedded Slint MCP Server:** Strictly gated behind optional feature flags in `crates/werk-desktop-preview/Cargo.toml` (`mcp = ["slint/mcp"]`, `live-preview = ["slint/live-preview"]`) — **never** in default features or `werk-tizen-ffi`.
  - Interactive macOS preview: `just preview-mcp` (`SLINT_EMIT_DEBUG_INFO=1 SLINT_MCP_PORT=8080 SLINT_LIVE_PREVIEW=1 cargo run -p werk-desktop-preview --features mcp,live-preview`).
  - Autonomous headless visual/D-pad QA: `SLINT_BACKEND=headless SLINT_EMIT_DEBUG_INFO=1 SLINT_MCP_PORT=8080 cargo run -p werk-desktop-preview --features mcp`.

### 5.2 Unified `justfile` Recipes (`apps/tizen-native/justfile`)

| Recipe | Command / Action |
|---|---|
| `just sync-tokens` | Runs `node scripts/sync-tokens.mjs` to regenerate `crates/werk-ui/ui/tokens.slint` from `packages/web/src/styles/werk/tokens.css`. |
| `just fmt` | `cargo fmt --all`, `slint-lsp format -i crates/werk-ui/ui/**/*.slint`, `taplo fmt`, `dotnet format tizen-host/WerkTizen.csproj`. |
| `just lint` | `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `node scripts/lint-slint-tokens.mjs` (bans raw `#hex` / hardcoded font/spacing literals in screen `.slint` files), Slint compile check. |
| `just test` | `cargo nextest run --workspace` (unit tests, SQLite/FTS5/zstd round-trip tests, PBKDF2/AES-GCM QR pairing vector tests against TS output, `wiremock` Jellyfin/ESPN/failover integration suites, Q60 stream-ranker tests). |
| `just verify` | Single batch validation gate: `just sync-tokens && just lint && just test`. |
| `just preview-mcp` | Launches 1920×1080 macOS preview with Samsung remote keyboard mapping, mock `TvPlayer`, and Slint MCP on `:8080`. |
| `just build-tizen` | `cargo zigbuild -p werk-tizen-ffi --release --target armv7-unknown-linux-gnueabi.2.24` + `scripts/check-glibc.sh` (asserts zero `GLIBC_>2.24` symbols via `readelf -V`). |
| `just package-tpk` | Copies `libwerk_tizen.so`, fonts, WAV SFX, and `blank.srt` into `tizen-host/`, builds `.tpk` with `.NET 8` + `Tizen.NET.Sdk`, outputs `out/werk-release/werk-tizen-native-<ver>.tpk`. |
| `just deploy-tv <ip>` | Installs `.tpk` onto Q60T via `apps2samsung-cli install` and forwards `sdb forward tcp:8124 tcp:8124` for live log/RSS inspection. |

### 5.3 Feature-Complete Batch Validation Protocol (Strict)

1. **No Micro-Building:** Never run `cargo test` or `cargo clippy` after every small edit.
2. **Cohesive Feature Units:** Design and implement an entire crate, subsystem, or complete screen end-to-end (parallelizing independent modules across subagents).
3. **Single Unified Gate:** Run `just verify` once per completed feature/milestone, followed by headless Slint MCP Golden Frame & D-pad navigation verification at milestone boundaries.
