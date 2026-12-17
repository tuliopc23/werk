# Product

<!-- impeccable:product-schema 1 -->

> Written from the owner's brief, not from an interview. Facts the brief did not state are marked *(inferred)*.

## Platform

web

## Stack

Astro 7 static site, GSAP (ScrollTrigger, Flip, SplitText) and Lenis. Hosted on Fastly Compute from `packages/landing/fastly`.

## Users

Brazilian households that watch TV, films, series and sport through a list of channels today and want it to work like an app: covers, ratings, the day's matches, a player that respects the screen. They are not technical. They arrive from a search or a message from a friend, on a phone first and a TV second *(inferred)*. Their job on the site: understand in one screen what Werk is, see the real app, and start a conversation or pick a plan.

Secondary audience: people who already have a list and are comparing.

## Product Purpose

Werk is an app (web, Windows, macOS, Linux, Android, LG and Samsung TVs) that turns a list of channels into a library. The site sells the app and a bundle around it: an 8K channel list and a custom film and series library. Success is a visitor starting a WhatsApp conversation, and later the automated "get connected" flow.

## Positioning

"This is an app, not a list." The product shown is the real app, in screenshots, with its own typography. A plain channel list cannot show covers, cast, ratings, the day's fixtures, subtitles or a player.

## Operating Context

Portuguese (Brazil) first, English second, two pages (home and features) plus a connect page and legal pages. Search matters a great deal: the site must be indexable, with paired pt-BR and English pages.

## Capabilities and Constraints

- The site never names AIOStreams, Stremio, debrid, Jellyfin or any competitor, and avoids technical terms. "IPTV" appears sparingly (title, one description, one comparison heading, one FAQ answer) because Brazilians search for it.
- Real app screenshots and real claims only. Prices are placeholders ("00"). The WhatsApp link is a placeholder. A reserved slot exists for the future automated connect flow.
- Terms and privacy pages are draft placeholders and stay `noindex`.
- The final domain is undecided; `SITE_URL` is a placeholder until it is.

## Brand Commitments

Wordmark "Werk" with the orange rule. Akzidenz-Grotesk Pro for display, ABC Diatype for text, Diatype Mono for numerals. One accent, `#E64415`. Light and dark both supported. Dieter Rams and Braun as the references: sentence case, restraint, one idea per screen.

## Evidence on Hand

- Eight generated background images and real app captures in `src/assets/` (see `ASSETS.md`).
- Absent, not to be invented: reviews, testimonials, customer counts, prices, a real player capture, performance figures.
- The captures show third-party artwork (posters, cast, team logos). This is the owner's call.

## Product Principles

1. Show the real thing on every screen.
2. Plain words. If a household would not say it, do not write it.
3. One accent, one idea per screen.
4. Nothing invented: no numbers, quotes or claims the app does not make.
