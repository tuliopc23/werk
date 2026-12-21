# Product — Werk Landing Page

<!-- impeccable:product-schema 1 -->

> Specialized Impeccable product record for `packages/landing` (overrides root `PRODUCT.md` for the marketing site). Root `.impeccable/` and `packages/web/.impeccable/` remain untouched.

## Platform

web

## Stack

Astro 7 static site (`output: 'static'`, `trailingSlash: 'never'`), GSAP (`ScrollTrigger`, `Flip`, `SplitText`), and Lenis smooth scrolling (single scroll engine synced to `gsap.ticker`). Hosted on Fastly Compute (`packages/landing/fastly/`).

## Users

Brazilian households (primary, `pt-BR`) and English-speaking viewers (secondary, `en`) who want a proper, fast, cinema-grade app for live TV, films, series, and live sports across every screen they own — replacing clunky, bare channel-list apps. They arrive from search or word of mouth on phones first and desktops/TVs second. Their job on the site: immediately understand what Werk is, inspect real product screens and interactive demos, check platform/store availability (Apple, Android, Smart TVs, Desktop), see the honest roadmap, and start onboarding via WhatsApp.

## Product Purpose

Showcase and convert visitors for Werk — a source-agnostic, cross-screen media, live TV, and sports player. The landing page sells the Werk experience and guided plans (8K Channels for live TV/sports and Curated Library for films/series), leading visitors to WhatsApp onboarding and eventually an automated connect flow.

## Positioning

"Real television. On every screen." Werk is framed as a **precision media instrument** — not a generic streaming template or plain channel list. It pairs Warm Braun / Dieter Rams / Swiss Industrial Cinema restraint with real capabilities: dedicated Sports Center, in-player match sheet, Spoiler Mode, Dolby Vision / HDR10+ / Atmos / TrueHD playback, 3-stage live failover, QR phone-to-TV pairing, and native platform roadmaps.

## Operating Context

- **Paired bilingual routing (6 indexable routes × 2 languages + legal & 404):**
  - Home: `/` ↔ `/en`
  - Features: `/recursos` ↔ `/en/features`
  - Playback: `/reproducao` ↔ `/en/playback`
  - Apps & Devices: `/apps` ↔ `/en/apps`
  - Roadmap: `/roadmap` ↔ `/en/roadmap`
  - Connect: `/conectar` ↔ `/en/connect`
  - Legal drafts (`noindex`): `/termos`, `/privacidade`, `/en/terms`, `/en/privacy`, `/404`, `/en/404`
- **SEO & copy boundary:** Enforced by `packages/landing/scripts/check-seo.mjs`. Must maintain reciprocal `hreflang`, `<title>` ≤ 62 chars, `<meta description>` ≤ 165 chars, valid sitemap & internal links, and **zero mentions** of upstream/competitor names (`aiostreams`, `stremio`, `debrid`, `jellyfin`, `torrentio`, `torrent`).
- **Hosting & edge policy:** Fastly Compute (`packages/landing/fastly/`), verified with `npm test`.

## Capabilities and Constraints

- **Dual themes:** User-controlled **Warm Carbon Dark (`#141413`)** default and **Warm Paper Light (`#f2f0ea`)** toggle persisted in `localStorage('werk-landing-theme')` with a zero-FOUC inline `<head>` script.
- **Scored intro motion + sound:** Official 3×3 dot matrix → signal ignition → `WERK` rise → orange bar animation synced to `public/sound/werk-chime.mp3` (with `werk-stinger.mp3` gesture fallback when autoplay is blocked), once per session, skippable (`Esc`/button), replayable from footer, bypassed under `prefers-reduced-motion`.
- **Honest store & roadmap status:** In-flight native apps (Apple App Store / TestFlight, Google Play) display truthful status pills rather than dead/fabricated store links. Plans use placeholder prices (`00`) and WhatsApp placeholder (`https://wa.me/0000000000`) until launch.
- **Localization:** Natural Brazilian Portuguese (`pt-BR`) default with zero hardcoded English leaks in UI chrome or demos; English mirror under `/en/*`.
- **Accessibility:** Full `prefers-reduced-motion` support, keyboard focus rings (`2.5px solid #e64415`), WCAG AA+ contrast (`>= 4.5:1`) in both Dark and Light modes, 44px minimum tap targets, and keeping all pinned story chapters in the semantic DOM tree.

## Brand Commitments

- **Direction:** Warm Braun / Dieter Rams / Swiss Industrial Cinema.
- **Typography:** Akzidenz-Grotesk Pro (700/800) for display/headings, ABC Diatype (400/500/700) for UI/body, ABC Diatype Mono strictly for timecodes, telemetry readouts, and chapter indices. Sentence case everywhere.
- **Color:** Signal orange `#e64415` (`--signal-text` `#f0562a` dark / `#c8370f` light), Dark `#141413` / `#1b1b19` / `#f3f2ee`, Light `#f2f0ea` / `#fbfaf7` / `#141413`.
- **Iconography & marks:** Phosphor Bold (`Icon.astro`) and clean vector ecosystem/store marks (`BrandMark.astro`: Apple, App Store, TestFlight, Android, Google Play, Direct APK, Apple TV, Android TV, Google TV, LG webOS, Samsung Tizen, Fire TV, macOS, Windows, Linux, Web).

## Evidence on Hand

- Official audio signatures: `packages/landing/public/sound/werk-chime.mp3` and `werk-stinger.mp3`.
- Licensed font files: `packages/landing/public/fonts/` (`akzidenz-700/800`, `diatype-400/500/700`, `diatype-mono-400`).
- App screenshots and atmospheric backdrops: `packages/landing/src/assets/shots/` and `packages/landing/src/assets/bg/` (documented in `packages/landing/ASSETS.md`).
- Master multi-platform specs: `docs/master-spec/{00,01,04,06,07,08}.md`.
- **Absent — never fabricate:** user counts, testimonials, press quotes, verified benchmark claims, live store URLs, or final commercial pricing.

## Product Principles

1. **Real product, zero template theater:** Show hardware-framed app screens and honest interactive demos (Spoiler Mode, Telemetry HUD, 3-stage Failover) instead of SaaS filler.
2. **Plain Brazilian Portuguese & English:** If a household wouldn't say it, rewrite it. Zero technical jargon leaks and zero forbidden upstream names.
3. **One calibrated accent:** Signal orange `#e64415` earns attention by staying rare against warm carbon and paper.
4. **Honest status on every platform:** Clearly distinguish what ships now (Web, Desktop, Direct APK, LG webOS, Samsung Tizen) from Phase 1 native flagships and Phase 2 expansion.
5. **Performance & accessibility as craft:** Locked 60fps GSAP/Lenis motion, clean reduced-motion fallback, zero FOUC, WCAG AA+ contrast, and strict SEO checks.
