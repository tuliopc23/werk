# Werk UI rules (Braun / HfG Ulm)

Werk is a CSS-first skin over AIOStreams. All styling lives in `packages/web/src/styles/werk/`, imported once from `packages/web/src/styles.css`.

## Tokens (source: `werk-assets/tokens.json`)
Canvas `#141413` · Surface 1 `#1B1B19` · Surface 2 `#242422` · Hairline `#3A3937` · Ink `#F3F2EE` / `#C8C4BB` / `#8A877F`
Signal `#E64415` (progress, seek fill, primary CTA, active nav indicator, live dots only) · LEDs ok `#2E9E62`, warn `#D99B26`, error `#C93B3B`.
Radii: 0 bars, 2px cards/inputs, 4px buttons/dialogs, 9999px only on the play button, seek thumb and status dots.
Fonts: Familjen Grotesk (headings), Host Grotesk (body), Fragment Mono (codec/HDR, runtimes, episode codes, clocks; tabular-nums, uppercase, 0.06em).

## Forbidden
`backdrop-filter`, heavy `box-shadow`, hover/focus `transform: scale`, parallax, glassmorphism, pill tabs/badges.
Focus: `2px solid #F3F2EE`, offset 2px, max 60ms linear (0ms under `html[data-perf='lite']`).
The active video player container never gets an opaque background (libmpv, ExoPlayer and AVPlay render beneath the WebView).

## Untouched zones
`packages/core`, `packages/server`, `packages/web/src/lib` (except the webOS service ID), JSX structure under `src/app`, Radix and spatial-focus logic.
Allowed `.tsx` micro-patches: the brand logo, and the `perf=lite` gate.
