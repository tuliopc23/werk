# 06 — Sports Center (Werk's Core Moat)

> **Goal:** Preserve and extend the live Sports Center architecture audited in `packages/core/src/sports/*`, `packages/server/src/routes/jellyfin/sports.ts`, and `packages/web/src/features/sports/*` across all three builds, adding the **In-Player Match Sheet Drawer**, **One-Tap In-Player Feed Switcher**, resilient ESPN adapter, and native OS live score surfaces.

---

## 1. Audited Canonical Sports Contract

Every build consumes the exact same domain models (`packages/core/src/sports/types.ts`) — either via the connected Werk/AIOStreams server (`/Werk/Sports/*`) or directly on-device via the embedded Resilient ESPN Adapter when no Werk server is present:

### Canonical `/Werk/Sports/*` REST Endpoints
1. `GET /Werk/Sports/Catalog` → `{ competitions, defaults }`
2. `GET /Werk/Sports/Hub?leagues=...&date=YYYY-MM-DD&tz=<offsetMin>` → `Hub` (`date`, `groups[]`, `latest[]`, `live`, `partial`, `stale?`, `updatedAt?`)
3. `GET /Werk/Sports/Competitions/:sport/:league/Matches?month=YYYY-MM` → `Fixture[]`
4. `GET /Werk/Sports/Competitions/:sport/:league/Standings` → `StandingGroup[]`
5. `GET /Werk/Sports/Competitions/:sport/:league/Teams` → `Team[]`
6. `GET /Werk/Sports/Teams/:sport/:league/:teamId` → `TeamDetail` (`team`, `upcoming[]`, `results[]`, `standings[]`)
7. `GET /Werk/Sports/Matches/:sport/:league/:eventId?date=YYYY-MM-DD` → `MatchDetail` (`fixture`, `events[]`, `stats[]`, `lineups[]`, `bouts[]`, `attendance?`)
8. `GET /Werk/Sports/Matches/:sport/:league/:eventId/Streams?lang=...&region=...&useBroadcasters=true&minQuality=ANY` → `MatchedStream[]`

---

## 2. Resilient ESPN Adapter Specification (All Builds)

Upgrades `packages/core/src/sports/espn.ts` & `fetcher.ts` and ports identically to `WerkSports` (Swift) and `core/sports` (Kotlin):

1. **Dual-Host Automatic Fallback:**
   - Primary hosts: `https://site.api.espn.com/apis/site/v2/sports` (scoreboard, summary, teams, schedule) and `https://site.web.api.espn.com/apis/v2/sports` (standings).
   - On HTTP `403`, `429`, `5xx`, or `8s` timeout: retry against the alternate host with jitter backoff (`300ms`, `900ms`).
2. **Clean Request Hygiene:**
   - Send clean non-browser `User-Agent` and `Accept: application/json`; support optional per-provider outbound proxy on Server (`WERK_SPORTS_PROXY_URL`).
3. **Split Cache TTLs & Stale-While-Error:**
   - Live scoreboard / match summary: `20s–30s` TTL (serve stale up to `10m` on upstream outage).
   - Standings / teams / schedules: `900s` TTL (serve stale up to `24h`).
   - Always include `stale: boolean` and `updatedAt: ISO8601` so the UI shows a quiet amber indicator (`Updated 3m ago`) instead of crashing or blanking scores.

---

## 3. Canonical 4-Signal Stream Matcher

Ported verbatim from `packages/core/src/sports/matcher.ts` so Build A, B, and C rank channels identically:

1. **Text Normalization (`normalize()`):** Expands superscripts (`⁴ᴷ`, `ᴴᴰ`, `ᶠᴴᴰ`), applies Unicode `NFKD` diacritic stripping, lowercases, and strips club noise tokens (`fc`, `afc`, `cf`, `sc`, `ac`, `clube`, `de`, `the`) while expanding canonical club aliases (`manchester united → man utd`, `atletico mg → galo`, `paris saint germain → psg`, etc.).
2. **4 Matching Signals (Base Scores):**
   - **Signal 1 — EPG Guide (`92`):** Programme overlapping `[kickoff - 30m, kickoff + 150m]` contains both home & away tokens (or event/competition name for F1/UFC/Tennis).
   - **Signal 2 — Event Channel Name (`88` versus / `80` non-versus / `72` single-club + `vs/v/x` + competition):** Dedicated PPV/event channel names matching teams directly.
   - **Signal 3 — Direct Channel Search (`82`):** Channels returned by FTS5 / catalog search for the home/event short name.
   - **Signal 4 — Official / Regional Broadcasters (`74` ESPN broadcast list / `62` regional `BROADCASTERS` map):** Filtered by `minQuality` (`ANY`, `HD`, `FHD`, `4K`).
3. **Scoring Modifiers & Cutoff:**
   - `+8` preferred language match, `+5` preferred region match, `+qualityRank / 20`, `+6` favourite channel, `-6` SD/LQ penalty.
   - Clamped `[0, 100]`, minimum confidence threshold **`55`**, top **`40`** streams returned sorted by `confidence DESC, qualityRank DESC, channelName ASC`.
   - **Performance Upgrade:** On native clients and upgraded Build A, run Signal 1–4 directly against the local SQLite `channels` (`is_sporty = 1`) + `epg_programmes` + `search_index_fts` tables in `<30ms` with zero `limit: 5000` cap.

---

## 4. WCAG & $\Delta E \ge 22$ Club Color Collision Solver

Club accent bars and match cards use team colors from ESPN (`team.color`, `team.altColor`) with deterministic accessibility guards:
1. **Canvas Contrast Guard:** Compute WCAG 2.1 contrast ratio against current surface (`#1b1b19` dark / `#fbfaf7` light). If `< 3.0:1`, test `altColor`; if still `< 3.0:1`, shift lightness in CIELAB until contrast reaches `>= 3.5:1`.
2. **Home vs. Away Collision Guard ($\Delta E_{2000} \ge 22$):** Compute CIEDE2000 perceptual distance $\Delta E_{2000}(\text{homeColor}, \text{awayColor})$. If $\Delta E_{2000} < 22$, substitute `away.altColor` (or neutral Braun Chalk `#f3f2ee` / Hardware Grey `#c8c4bb` if both collide) so match momentum bars, stat comparisons, and scoreboards never blend two red or two blue clubs together.

---

## 5. Fixture-First Hub, In-Player Match Sheet & One-Tap Feed Switcher

### 5.1 Sports Hub & Team Tracking
- **Lead Match Hero:** Surfaces the user's top live or imminent followed-team/top-league match at the top with a direct **Watch** CTA (`On <Channel>, N backups if it fails`, mirroring `packages/web/src/features/sports/watch.tsx`).
- **Unified Release Calendar Integration:** Sports fixtures for followed teams appear seamlessly alongside Movie/Series release dates in the Calendar (Month & Agenda views).

### 5.2 In-Player Match Sheet Drawer (Over Active Live Video)
- **Trigger:** Press `Info` / `I` on TV remote or keyboard, swipe up / tap Match pill in Player HUD on mobile/tablet.
- **Presentation:** Translucent Matte Carbon (`#141413` at 88% opacity; Liquid Glass sheet on Apple OS 26/27; solid `#1b1b19` under `data-perf='lite'`) sliding in from the right (landscape/TV) or bottom (portrait) **without pausing, resizing, or interrupting live video or audio**.
- **Tabs (Live-Polling every `20s` while open):**
  1. **Overview & Events:** Live score (respecting Spoiler Mode if enabled), clock, goal scorers, cards, VAR, substitutions.
  2. **Stats:** Side-by-side possession, xG, shots on target, corners, passes with $\Delta E$-safe club color bars.
  3. **Lineups:** Tactical formation pitch view + starting XI + bench + subbed-in/out badges.
  4. **Table:** Live league standings highlighting both clubs in the current match.

### 5.3 One-Tap In-Player Feed Switcher
- Accessible directly from the Player HUD (`Feeds` pill or `Down` / `F` shortcut) whenever watching a matched fixture or multi-source logical channel.
- Lists all ranked matched streams (`confidence`, `4K`/`50fps`/`HEVC` badges, region/language tag, live health indicator green/amber/red).
- Selecting an alternate feed performs a hot swap while updating `setFeedGroups('match', ...)` / active failover stack so automatic failover continues seamlessly from the newly chosen feed.

### 5.4 Spoiler Mode Contract
- Global toggle + per-match temporary reveal (`Tap to reveal`).
- When **ON**:
  - Hides live/final scores (`– –`), goal lists, winner highlights, and live match events on Hub, Calendar, Detail, and Match Sheet.
  - Suppresses score text in **all OS-level integrations** (Apple Lock Screen / Dynamic Island / macOS 27.3 Menu Bar Live Activities, Widgets, Top Shelf, and Android Live Updates) — showing only `ARS v MCI · Live` instead of `ARS 2 – 1 MCI`.
