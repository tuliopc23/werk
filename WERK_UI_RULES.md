# Werk UI rules

The skin lives in `packages/web/src/styles/werk/` and is a CSS layer over AIOStreams' stable `[data-ui]` hooks. Every rule starts with `html ` so it outranks Tailwind utilities. Keep TSX edits to a minimum so upstream rebases stay clean.

## Direction

Braun / Rams / Swiss, kept warm and rounded. Bold type, generous space, one signal colour. Not austere: pills and rounded cards stay.

## Type

- **Akzidenz-Grotesk Pro** (Bold 700, Super 800) for display and headings. Titles at 800, tracking about -0.025em, line height about 0.92.
- **ABC Diatype** (400, 500, 700) for all text and UI: labels, tabs, badges, descriptions, settings.
- **ABC Diatype Mono** only for player timecodes.
- All three cover Portuguese, Spanish and French accents. Sentence case everywhere; no all-caps captions, no mono metadata.

## Colour

- Signal orange `#e64415`: progress, the active nav icon, the play knob, row numerals, the sign-in bar and hover.
- Dark: canvas `#141413`, paper `#1b1b19`, ink `#f3f2ee`.
- Light: canvas `#f2f0ea`, paper `#fbfaf7`, ink `#141413`. Set with `html[data-werk-theme='light']`; System / Light / Dark lives in Settings → Theme.

## Shape and icons

- Pills for buttons and tabs, 1–1.5rem radius on cards and panels.
- Navigation icons are Phosphor Bold. The active item gets a pill background and an orange icon.

## Brand

- Logo files: `werk-mark-{dark,light}.svg`, `werk-wordmark{,-light}.svg`. The wordmark has one cap height and sits large in the top-left corner, like Braun's mark on a device. `BrandLogo` renders both; the stylesheet shows the one for the theme.
- Start motion: the inline SVG in `index.html`, at least 2.2 s, none under reduced motion.
- A dot-matrix watermark marks the sign-in card, settings header and pause screen.

## AIOStreams settings

The skin follows the app's own settings: card hover previews (`card-preview-*`), artwork-tinted panels (`data-art-wash`, kept legible in light), navigation placement (`data-nav`), and TV lite mode (`data-perf='lite'`, which switches off motion and blur).
