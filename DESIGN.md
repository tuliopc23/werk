---
name: Werk
description: Warm Braun/Rams/Swiss streaming, live TV, and sports player UI across web, desktop, Android, and Smart TVs.
colors:
  signal: "#e64415"
  signal-dark-brand: "#f0562a"
  signal-light-brand: "#c8370f"
  on-signal: "#141413"
  ok: "#2e9e62"
  warn: "#d99b26"
  error: "#c93b3b"
  dark-canvas: "#141413"
  dark-surface: "#1b1b19"
  dark-raised: "#242422"
  dark-hairline: "#34332f"
  dark-ink: "#f3f2ee"
  dark-ink-2: "#c8c4bb"
  dark-ink-3: "#8a877f"
  light-canvas: "#f2f0ea"
  light-surface: "#fbfaf7"
  light-raised: "#ffffff"
  light-hairline: "#d9d5cb"
  light-ink: "#141413"
  light-ink-2: "#4a4944"
  light-ink-3: "#77746c"
typography:
  display:
    fontFamily: "Akzidenz, 'Helvetica Neue', Arial, sans-serif"
    fontSize: "clamp(2.75rem, 6.4vw, 7rem)"
    fontWeight: 800
    lineHeight: 0.92
    letterSpacing: "-0.028em"
  page-title:
    fontFamily: "Akzidenz, 'Helvetica Neue', Arial, sans-serif"
    fontSize: "clamp(2.25rem, 4vw, 3.75rem)"
    fontWeight: 800
    lineHeight: 0.95
    letterSpacing: "-0.025em"
  row-title:
    fontFamily: "Akzidenz, 'Helvetica Neue', Arial, sans-serif"
    fontSize: "clamp(1.5rem, 2.2vw, 2.25rem)"
    fontWeight: 700
    lineHeight: 1.05
    letterSpacing: "-0.018em"
  section-title:
    fontFamily: "Akzidenz, 'Helvetica Neue', Arial, sans-serif"
    fontSize: "clamp(1.25rem, 1.6vw, 1.6rem)"
    fontWeight: 700
    lineHeight: 1.1
    letterSpacing: "-0.015em"
  card-title:
    fontFamily: "Akzidenz, 'Helvetica Neue', Arial, sans-serif"
    fontSize: "1.02rem"
    fontWeight: 700
    lineHeight: 1.2
    letterSpacing: "-0.012em"
  body:
    fontFamily: "Diatype, 'Helvetica Neue', Arial, sans-serif"
    fontSize: "1rem"
    fontWeight: 400
    lineHeight: 1.5
    letterSpacing: "0em"
  label:
    fontFamily: "Diatype, 'Helvetica Neue', Arial, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 700
    lineHeight: 1.25
    letterSpacing: "0em"
  numeric:
    fontFamily: "'Diatype Mono', ui-monospace, monospace"
    fontSize: "0.875rem"
    fontWeight: 500
    lineHeight: 1.2
    letterSpacing: "0em"
rounded:
  card: "0.875rem"
  panel: "1rem"
  pill: "9999px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "16px"
  lg: "24px"
  xl: "32px"
components:
  pill-button:
    backgroundColor: "{colors.signal}"
    textColor: "{colors.on-signal}"
    rounded: "{rounded.pill}"
    padding: "10px 20px"
  card-dark:
    backgroundColor: "{colors.dark-surface}"
    textColor: "{colors.dark-ink}"
    rounded: "{rounded.card}"
  card-light:
    backgroundColor: "{colors.light-surface}"
    textColor: "{colors.light-ink}"
    rounded: "{rounded.card}"
---

# Design System

## Overview

Werk is a warm Braun / Rams / Swiss design system layered over AIOStreams' `[data-ui]` component hooks in `packages/web/src/styles/werk/`. It replaces the upstream `Inter` + purple (`#6152df`) defaults from `packages/ui/theme.css` with **Akzidenz-Grotesk Pro** display type, **ABC Diatype** UI/body copy, **ABC Diatype Mono** player timecodes, warm carbon/paper neutrals, and a single signal orange accent (`#e64415`).

The same visual language ships across every surface: hosted web (`packages/web`, `packages/fastly`), macOS/desktop (`packages/desktop`), Android & Android TV (`packages/android`), and LG webOS / Samsung Tizen Smart TVs (`packages/smart-tv`, including 2020 legacy TVs via `dist-legacy`).

## Colors

- **Primary / Signal:** `#e64415` (`--werk-signal`) for progress bars, active nav icons, play controls, row numerals, and sign-in highlights. Text-safe brand variants step to `#f0562a` in dark mode and `#c8370f` in light mode (`--brand`).
- **Dark Theme (Warm Carbon, default):** Canvas `#141413`, paper `#1b1b19`, raised `#242422`, hairline `#34332f`, ink `#f3f2ee`, secondary `#c8c4bb`, tertiary `#8a877f`.
- **Light Theme (`html[data-werk-theme='light']`):** Canvas `#f2f0ea`, paper `#fbfaf7`, raised `#ffffff`, hairline `#d9d5cb`, ink `#141413`, secondary `#4a4944`, tertiary `#77746c`.
- **Semantic:** OK `#2e9e62`, Warning `#d99b26`, Error `#c93b3b`.
- **Legacy TV Constraint:** Every token in `packages/web/src/styles/werk/tokens.css` uses plain hex and space-separated RGB triplets (`--color-gray-*`, `--color-brand-*`). Never emit `oklch()` or `color-mix()` in shipped CSS.

## Typography

- **Display & Headings (`Akzidenz` / Akzidenz-Grotesk Pro, 700–800):** Tight tracking (`-0.028em` to `-0.012em`), compact line-height (`0.92` on hero/item titles, `1.05` on row titles), `text-wrap: balance`.
- **Body & UI (`Diatype` / ABC Diatype, 400/500/700):** Sentence case everywhere—never all-caps captions.
- **Timecodes (`Diatype Mono`):** Reserved strictly for player timecodes; never used for general metadata.
- **Diacritics:** Full Portuguese, Spanish, French, and English accent coverage across all three font families.

## Layout

- **Responsive & Touch:** `touch-action: manipulation` on interactive controls; horizontal media rows use `scroll-snap-type: x proximity` and `overscroll-behavior-x: contain` on touch/mobile (`<= 640px`).
- **10-Foot TV & Performance Tiers:** `html[data-perf='lite']` (all TVs) and `html[data-perf='constrained']` (measured slow TVs) disable transitions, animations, `backdrop-filter`, and hover card scaling (`tv-lite.css`), while preserving spoiler covers and clear focus rings.

## Elevation & Depth

- Depth is expressed primarily through **tonal surface steps** (`canvas -> surface -> raised`) and subtle hairlines (`#34332f` dark / `#d9d5cb` light) rather than heavy drop shadows.
- Floating navigation bars use `backdrop-filter: blur(10px)` on modern/touch surfaces and fall back to solid surface fills under `html[data-perf]`.
- Artwork-tinted panels (`data-art-wash`) must remain legible in both Dark and Light themes.

## Shapes

- **Pills (`9999px`):** Buttons, tabs, navigation active pills, and filter chips.
- **Cards & Panels (`0.875rem` – `1rem`):** Poster cards, wide cards, detail panels, and modals.

## Components

- **Brand Marks & Watermarks:** `BrandLogo` renders theme-matched `werk-mark-{dark,light}.svg` and `werk-wordmark{,-light}.svg`; dot-matrix watermark appears on sign-in, settings header, and pause screen.
- **Cards & Ratings:** Bold Akzidenz title (`1.02rem`, 700), quiet Diatype subtitle (`0.85rem`), clear format/rating badges, and unmistakable `:focus-visible` outline (`2px solid var(--ring)`, `2px` offset).
- **Navigation:** Phosphor Bold icons; active item receives a pill background and signal orange icon.
- **Sports Tab (`sports.css`):** Team-centric match cards, lead match hierarchy, live channel matching, and spoiler-safe score toggles.
- **Player & HUD (`player.css`, `player-hud.css`):** Timecodes in `Diatype Mono`, sleep timer with fade-out + Undo, stream failure explanation with next-stream action, and QR phone-pairing (`#/pair`).

## Do's and Don'ts

- **Do** write Werk overrides in `packages/web/src/styles/werk/` using `html [data-ui='...']` specificity and keep TSX edits minimal for clean upstream AIOStreams rebases.
- **Do** use sentence case across all UI labels, headings, and badges.
- **Don't** introduce `oklch()`, `color-mix()`, or unguarded heavy `backdrop-filter` / `will-change` that break 2020 Smart TVs (`dist-legacy`) or drop frames on constrained hardware.
- **Don't** use `Diatype Mono` for non-timecode metadata or all-caps micro-captions.
