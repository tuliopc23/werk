# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

High-standard streaming viewers and sports fans who expect market-leading video and audio quality, cutting-edge format playback, and a fast, snappy, visually refined interface across every screen they own (macOS/desktop, web, Android phones & TV, LG webOS, and Samsung Tizen Smart TVs). They follow favorite teams and leagues (e.g., Arsenal in the Premier League) and want live sports, live TV, films, and series unified in one responsive app.

## Product Purpose

Werk is a cross-screen streaming, live TV, and sports player app forked from AIOStreams (stream engine and server from upstream; player UI, desktop/Android/Smart TV shells, and hosting by Werk). It brings debrid services, Usenet, Stremio addons, and live channel feeds into a unified library and player with reference-grade playback (Dolby Vision, Dolby Audio, Dolby Atmos, TrueHD, MPV with `gpu-next`, and hardware upscaling) and a dedicated Sports tab. Success means instant, reliable playback in the best format each device supports, a fast and visually impressive UI at both desktop/mobile and 10-foot TV scales, and seamless continuity across screens.

## Positioning

Reference-grade playback and live sports in a warm Braun/Rams-inspired interface — pairing cutting-edge format support (Dolby Vision, Atmos, TrueHD, MPV `gpu-next`) and multi-device optimization with sophisticated cards, ratings, illustrations, and team-centric sports tracking.

## Operating Context

- **Multi-surface delivery:** Shared web UI (`packages/web`, `packages/ui`) packaged for macOS/desktop (`packages/desktop`), Android & Android TV (`packages/android` with `werk_upscaler`), LG webOS & Samsung Tizen (`packages/smart-tv`, including 2020 legacy TVs), and hosted web (`packages/fastly`), alongside configuration (`packages/frontend`) and docs (`packages/docs`). `packages/landing/PRODUCT.md` maintains a child override for the marketing site.
- **Core workflows:** Play/Resume with stream preloading; customizable Home rows; Live TV with merged feeds, automatic dead-feed failover, Previous Channel (`Shift+L`), and Now (`N`); Sports tab with team tracking, lead match surfacing, spoiler toggle, and channel matching; Search & Calendar (Month and Agenda); player Sleep timer; QR phone pairing (`#/pair`); and grouped Settings (Watching, Browsing, Look and feel, App).
- **Localization:** English, Portuguese (BR), Spanish, and French with full diacritic support.

## Capabilities and Constraints

- **Playback & performance:** Must leverage each device's full hardware and software capabilities — Dolby Vision, Dolby Audio, Dolby Atmos, TrueHD, MPV `gpu-next`, and native upscaling — while keeping navigation and UI transitions snappy.
- **Upstream rebase boundary:** The Werk skin lives in `packages/web/src/styles/werk/` as a CSS layer over stable `[data-ui]` hooks (`html ` specificity). Keep TSX edits minimal so upstream AIOStreams merges stay clean.
- **2020 Smart TV compatibility:** Must pass `dist-legacy` builds without `oklch()` or `color-mix()` in CSS, and respect TV lite mode (`data-perf='lite'`, which disables motion and blur).
- **Local verification:** All checks run locally via `scripts/werk/check.sh` (lint, typecheck, tests, `dist-standalone` and `dist-legacy` builds, and legacy CSS validation).

## Brand Commitments

- **Direction:** Braun / Rams / Swiss, kept warm and rounded — pills for buttons and tabs, 1–1.5rem radius on cards and panels, generous space, and sophisticated ratings, cards, and illustrations.
- **Typography:** Akzidenz-Grotesk Pro (Bold 700, Super 800) for display/headings; ABC Diatype (400, 500, 700) for all UI and body text; ABC Diatype Mono for player timecodes only. Sentence case everywhere; no all-caps captions, no mono metadata.
- **Color:** Signal orange `#e64415` accent; Dark (`#141413` canvas, `#1b1b19` paper, `#f3f2ee` ink) and Light (`#f2f0ea` canvas, `#fbfaf7` paper, `#141413` ink) themes.
- **Icons & Marks:** Phosphor Bold icons; `werk-mark-{dark,light}.svg` and `werk-wordmark{,-light}.svg`; dot-matrix watermark on sign-in card, settings header, and pause screen; start motion >= 2.2s (disabled under reduced motion).

## Evidence on Hand

- `WERK.md`, `WERK_UI_RULES.md`, and `werk.json` at the repository root.
- Premium font files in `packages/web/src/styles/werk/fonts-premium/` and brand assets in `werk-assets/`.
- Child product record at `packages/landing/PRODUCT.md` for the marketing site.
- Absent, not to be fabricated: unverified performance benchmarks, user counts, or customer testimonials.

## Product Principles

1. **Reference-grade playback first:** Always surface and play the highest-fidelity format (Dolby Vision, Atmos, TrueHD, MPV `gpu-next`) the device supports without sacrificing UI responsiveness.
2. **One cohesive app across every screen:** Desktop, web, Android, and 10-foot Smart TVs (including 2020 legacy hardware) share one crisp, remote- and pointer-friendly experience.
3. **Sports and live TV as first-class citizens:** Track favorite teams, surface live matches and channels effortlessly, and fail over dead feeds automatically.
4. **Precision over clutter:** Warm Braun/Rams restraint — bold type, generous space, one signal color (`#e64415`), sophisticated cards, ratings, and illustrations without visual noise.
5. **Clean upstream boundaries:** Keep styling in the CSS `[data-ui]` layer and minimize structural divergence from upstream AIOStreams.

## Accessibility & Inclusion

- 10-foot TV legibility and full D-pad/remote focus navigation across Smart TVs and Android TV.
- Reduced-motion support (`prefers-reduced-motion` and `data-perf='lite'`).
- Full diacritic coverage across English, Portuguese, Spanish, and French.
