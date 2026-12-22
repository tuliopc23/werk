# Werk native TV: parity checklist

This is Werk, not AIOStreams: the engine and server are upstream's, the app is ours. The product
and its looks are set out in `WERK.md`, `WERK_UI_RULES.md` and `DESIGN.md` at the root.

The reference is `packages/web` with the Werk skin, in TV mode, as `packages/smart-tv` ships it:
1280×720 logical, drawn at 1080p. Tick a row only after comparing it with the running web app.
Paths are under `packages/web/src`.

An AIOStreams server sends its own `/logo.png` when a configuration has no logo, and the web app
then shows it instead of Werk's. The native app treats that one as no logo, and `scripts/web-ref.mjs`
does the same for the reference.

## Not built yet (2026-12-21)

- Languages and right-to-left. The catalogs ship, but only about 30% of the native
  strings match the web's messages word for word; the wording has to be aligned first.
- Side rail (top tabs only).
- Live and sports rows on Home.
- DTS and TrueHD sound: the TV can't play it; the app picks another track or says so.

Nothing below is ticked until it has been compared with the web app. Blur speed, video
under the controls and subtitles over video can only be checked on the TV.

## Different from the web on purpose (0.2.0)

- Subtitles inside the video are never offered or drawn; they are only read to sync against.
  Only subtitle files are listed, so picture (PGS) subtitles are gone too.
- Default subtitle mode behaves as "Smart".
- Audio starts in the title's original language, then the viewer's, then English.
- OpenSubtitles is asked directly when the server has no subtitle in the viewer's language.
- Play and Resume always list the versions first; there is no auto-play setting.

## To check on the TV (0.2.0)

- [ ] A title with no pt-BR subtitle from the server gets one, and it syncs
- [ ] The player draws no subtitle of its own
- [ ] Audio and subtitle lists keep other languages behind "More languages"
- [ ] Play lists versions with names, badges; ratings show their logos
- [ ] Brazilian titles search the same on web and TV

## Werk brand (`WERK_UI_RULES.md`)

- [ ] Wordmark top left, one file for each theme; a configuration's own logo in its place
- [ ] Mark as the app's icon
- [ ] Start motion with `werk-chime`, in full on the day's first start, still after it; a key skips it
- [ ] Loading mark: the matrix's diagonal wave with the signal dot lit
- [ ] Dot matrix watermark on sign-in, settings header, pause screen, dialogs and versions panel
- [ ] Sign-in card's signal bar; empty states with the breathing dot
- [ ] Signal orange for progress, the current nav icon, the play knob and row numerals
- [ ] Sentence case everywhere; no all-caps captions, no mono metadata

## What Werk adds (`WERK.md`)

- [ ] Play names what it plays (Play, Resume 41:20, Play S2 E5) and fetches its stream on focus
- [ ] Arrangeable home rows, hidden ones a tap away
- [ ] Live TV: cards lead with what is on now, favourites first, previous channel, merged feeds, dead feeds switched
- [ ] Sports as its own tab: lead match, Watch finds channels, spoiler switch
- [ ] Sleep timer with fade and Undo
- [ ] Why won't it play, with the next stream offered
- [ ] One filter bar on Live TV, Search and Calendar; Month and Agenda
- [ ] Settings grouped as Watching, Browsing, Look and feel, App
- [ ] Phone setup: QR and code, confirmed on both screens

## Design (`styles/werk`, `packages/ui`)

- [ ] Colour tokens, accent and background overrides
- [ ] Akzidenz-Grotesk Pro (display), ABC Diatype (UI), Diatype Mono (timecodes)
- [ ] Wordmark and marks, Phosphor Bold nav icons, Lucide settings icons
- [ ] Buttons, pills, chips, badges
- [ ] Poster and landscape cards: progress bar, title, lines under posters, poster size
- [ ] Rails: header, See all, snapping, scroll easing
- [ ] Dialogs, menus, sheets, toasts, skeletons, empty and error states
- [ ] Glass: solid, frosted, liquid; art glass panels
- [ ] Art wash behind title, home and other pages (`components/shell/art-wash.tsx`)
- [ ] Motion: page transitions, focus scale, hero crossfade, card preview
- [ ] Sounds (`assets`, werk-sound)

## Entry

- [ ] Splash
- [ ] Server picker, saved servers, unreachable server (`app/servers`)
- [ ] Sign in: who's watching, password, Quick Connect (`app/sign-in`)
- [ ] QR pairing from a phone (`features/pairing`, `lib/pairing`)
- [ ] Link page (`app/link`)

## Shell (`components/shell`)

- [ ] Top tabs: floating pills, bar, fade; tab names shown or hidden
- [ ] Side rail: docked, floating, corner; page names
- [ ] Account menu: switch profile, server, configuration
- [ ] Start page
- [ ] New version notice, crash report

## Home (`app/home`, `features/home`, `components/media`)

- [ ] Hero: rotates, follows the card, follows in the corner; time on each title
- [ ] Featured choice
- [ ] Continue Watching, Next Up, merged; remove from resume
- [ ] Live now, sports on home
- [ ] Arranged rows: order, pinned, hidden
- [ ] Item menu (hold Select)
- [ ] Card preview and trailers on the rested card

## Titles (`app/item`, `app/person`)

- [ ] Header: logo art, facts, ratings and scores, overview, actions
- [ ] Play, resume, watched, favourite, rate, add to playlist
- [ ] Versions picker: badges, quick filters, find on open, unaired question (`features/versions`)
- [ ] Seasons, episodes: row, list, automatic; unaired marked
- [ ] Cast, person page, collections, similar, external links
- [ ] Trailers, played through the YouTube resolver (`features/trailers`, `lib/hosts/youtube.ts`)
- [ ] Spoiler hiding

## Browse

- [ ] Discover: type, catalog, genre, sort; last catalog remembered
- [ ] Library views
- [ ] Search with the TV keyboard, combined results
- [ ] Favourites
- [ ] History, sessions
- [ ] Playlists (`features/playlists`)
- [ ] Calendar

## Live TV (`app/live-tv`, `features/live-tv`)

- [ ] Channel list, merged sources, favourites first
- [ ] Guide, programme colours
- [ ] Channel details, channel numbers
- [ ] Reminders
- [ ] Failover between sources

## Sports (`app/sports`, `features/sports`)

- [ ] Hub: days, feeds, followed leagues and teams
- [ ] Competition: matches, standings, teams
- [ ] Team page
- [ ] Match page: score, pitch, events, channels showing it
- [ ] Official broadcaster match, regions, languages, least quality
- [ ] Scores hidden with spoilers

## Player (`app/player`, `features/player`, `lib/playback`)

- [ ] Same device profile as `lib/playback/device-profile.ts`
- [ ] Start, resume, progress and stop reports
- [ ] Version ranking, failover, several versions starting at once
- [ ] Stall recovery, live recovery
- [ ] Controls, seek bar, held seek, time and clock, trickplay previews
- [ ] Pause screen
- [ ] Audio tracks, preferred language
- [ ] DTS and TrueHD converted to AC-3 (`packages/smart-tv/converter`)
- [ ] Subtitles: server tracks, embedded Matroska and MP4, SRT, VTT, PGS, ASS
- [ ] Subtitle menu, search, sync, automatic sync, style, height, HDR brightness
- [ ] Chapters, skip intro, recap and credits (ask, skip, nothing)
- [ ] Next episode prompt, countdown, still watching, skip filler and recap episodes
- [ ] Speed, picture fit, sleep timer, statistics
- [ ] "Why won't it play?" (`features/playback-check`, `lib/playback/diagnose.ts`)
- [ ] Live controls, next and previous channel
- [ ] Trailer player, play link

## Together

- [ ] Watch party: host, join, chat, reactions, keep in step (`features/party`, `lib/party`)
- [ ] TV as a remote-control target (`features/remote`)

## Settings (`app/settings`, `lib/settings`)

Keys, defaults and storage (account or device) are the web app's.

- [ ] Playback: troubleshooting, versions, next episode, skipping, watch parties, starting playback
- [ ] Player: controls (skip length, held speed, time, previews), back in the player, quality
- [ ] Audio: languages, default track, audio types, picks per show
- [ ] Subtitles: language, types, preview, text, outline and shadow, background
- [ ] Home: featured, hero, merge, live TV place, row arrangement
- [ ] Live and sports: channels, spoilers, sports place, leagues, languages, broadcasters
- [ ] Posters and titles: poster size, lines, card preview, trailers, episodes
- [ ] Interface: navigation, side rail, top tabs, language, time format
- [ ] Theme: colours, background from artwork, glass
- [ ] Account: switch profile, server, ask who's watching
- [ ] Cache: what is saved, age limit, size, clear
- [ ] TV diagnostics
- [ ] About: versions, usage statistics

## TV behaviour (`lib/input`, `lib/tv.ts`, `lib/hosts/tizen`, `lib/perf`)

- [ ] Spatial focus, per-row memory, group entry rules
- [ ] Back: dialog, then page, then exit
- [ ] Hold Select for options
- [ ] Media, channel and number keys
- [ ] Keyboard opens on Select only
- [ ] Performance tier: effects step down by measured frame time
- [ ] Suspend and resume, screen kept on during playback
- [ ] Usage statistics, same opt-out

## Languages

- [ ] Every web locale, from its `.po` file
- [ ] Right-to-left mirroring
- [ ] Non-Latin scripts render on the TV

## Not carried over

- Downloads, the keyboard shortcuts page, desktop and Android sections: the web app hides them on Samsung TVs.
- Custom CSS and server CSS: there is no CSS engine. Accent and background colours carry over.
- Anime upscaling, HDR output, external player apps: the web app offers none of them on Samsung TVs.
