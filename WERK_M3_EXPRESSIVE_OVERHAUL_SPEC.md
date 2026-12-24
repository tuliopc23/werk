# Werk Material Expressive — Comprehensive Migration Specification (`werk-aiostreams` & `apps/tizen-native`)

**Target Repository:** `tuliopc23/werk-aiostreams` (`packages/web`, `packages/frontend`, `packages/ui`, `packages/core`, `apps/tizen-native`)
**Primary UI Library (Web):** `material` v3.21.0+ (`floor/material` / `md3.io` — `material/react`)
**Design Language:** Werk Braun / Rams / Swiss Warm Carbon & Archival Paper mapped onto Material 3 Expressive tonal containment, shape hierarchy, and spring physics
**Status:** Specification Ready (Pre-Implementation)

---

## 1. Architecture, `md3.io` Integration & Shadow DOM Boundary Blueprint

### 1.1 Browser Floor & Legacy TV Retirement
Because `apps/tizen-native` (Rust + Slint 1.19.1) replaces legacy 2018–2020 Samsung TVs, **`packages/web`'s `build:legacy` (`dist-legacy`, `chrome >= 68`) target is retired**. This eliminates the Chromium 68 `popover` / `linear()` blocker and allows both React frontends to standardize on a modern baseline:

- **Unified Browser / WebView Floor:** `chrome >= 114`, `edge >= 114`, `firefox >= 125`, `safari >= 17.2`, `ios_saf >= 17.2`.
- **Platform Features Unlocked:** Top Layer `popover` + `<dialog>` (required by all `md3.io` overlays), CSS `linear()` spring easing (graceful static fallback if unsupported), CSS `color-mix(in srgb, ...)` for tinted state layers, and native Custom Elements + Adopted Stylesheets.
- **Files to Update on Floor Cutover:**
  - `packages/web/package.json` (`browserslist` bumped from `chrome >= 94` / `safari >= 15.4`; remove `build:legacy` script)
  - `packages/frontend/package.json` (`browserslist` bumped from `chrome >= 109` / `safari >= 16.4`)
  - `packages/web/rsbuild.config.ts` (remove `legacy` / `dist-legacy` branch, `compat/postcss-tv.cjs`, and `lib/legacy-polyfills.ts` wiring once confirmed unused by webOS 5)

### 1.2 Package Installation & Tree-Shaking Strategy
Install `material` (zero runtime dependencies, MIT license) in `@aiostreams/ui` so both `packages/web` and `packages/frontend` consume a single versioned bridge:

```bash
pnpm -F @aiostreams/ui add material
```

- **Component Imports:** Always import named React wrappers from `material/react` (`Button`, `SplitButton`, `ButtonGroup`, `IconButton`, `SegmentedButton`, `Toolbar`, `NavigationBar`, `NavigationRail`, `NavigationDrawer`, `Tabs`, `Card`, `Chip`, `Dialog`, `Menu`, `MenuItem`, `BottomSheet`, `SideSheet`, `Snackbar`, `Tooltip`, `Badge`, `Divider`, `List`, `ListItem`, `LoadingIndicator`, `Progress`). Each React wrapper registers its custom element (`<m-button>`, `<m-dialog>`, etc.) on first mount and carries its own Shadow DOM adopted stylesheet.
- **Stylesheet Loading (Root Entry Points):** Import **once** at the top of `packages/web/src/main.tsx` and `packages/frontend/src/main.tsx` in exact cascade order:
  1. `material/styles/base-elements` (light/dark tokens, reset, cascade layer order, `prefers-contrast` support — omits global factory ripple rules because custom elements bundle their own Shadow DOM ripple)
  2. `material/styles/typography` (Material 3 typescale CSS custom properties)
  3. `@aiostreams/ui/werk-m3e-tokens.css` (new shared Werk × `md3.io` token override layer — overrides `--mtrl-sys-*` and maps `--werk-*` aliases)
  4. Existing Tailwind / app stylesheets
- **Token Prefix Forward-Compatibility (`--mtrl-` → `--m-`):** `material` v3.21.0 defaults to `--mtrl-sys-*` and introduces opt-in `--m-sys-*` (`material/elements/styles-m`) ahead of v4.0. Define all Werk semantic values once as `--werk-*` custom properties and alias them to `--mtrl-sys-*` in a single generated block so switching to `--m-sys-*` on v4.0 is a 1-file prefix swap.

### 1.3 Shadow DOM vs. Light DOM Boundary Contract
Because each `md3.io` custom element creates its own Shadow Root (`material` docs note factories/light-DOM are faster for hundreds of repeated rows), enforce a strict, unambiguous boundary:

| Layer / Surface | DOM Model | Implementation | Rationale |
| :--- | :--- | :--- | :--- |
| **App Chrome & Navigation** | Shadow DOM (`md3.io`) | `NavigationRail`, `NavigationBar`, `NavigationDrawer`, `Tabs`, `Toolbar` | Quarantines legacy Tailwind v3/v4 and `[data-ui]` specificity rules; gives exact M3E indicator pills, state layers, and density scaling. |
| **Actions & Overlays** | Shadow DOM (`md3.io`) | `Button`, `SplitButton`, `ButtonGroup`, `IconButton`, `SegmentedButton`, `Chip`, `Dialog`, `Menu`, `BottomSheet`, `SideSheet`, `Snackbar`, `Tooltip` | Native Top Layer `popover` / `<dialog>` eliminates z-index wars over video players and modals. |
| **Settings & Config Containers** | Shadow DOM (`md3.io`) + Light DOM inner forms | `Card`, `List`, `ListItem`, `Divider`, `Badge` wrapping untouched Light-DOM form fields | Gives tactile tonal grouping and section hierarchy without touching form state or validation. |
| **Loading & Progress** | Shadow DOM (`md3.io`) | `LoadingIndicator`, `Progress` (linear/circular, flat/wavy) | Authentic M3E 7-shape morphing loader & wavy media buffer progress styled in Werk Signal Orange. |
| **High-Density Media Surfaces** | **Light DOM React** | Custom React + `motion` (`cards.tsx`, `items-row.tsx`, `media-row/`, `hero.tsx`, `guide.tsx`, Sports match cards, Player HUD) | Avoids mounting hundreds of Shadow Roots in virtualized rows/EPG grids; consumes identical `--mtrl-sys-*` tokens + matching spring curves. |
| **All Form Controls** | **Light DOM React (Untouched)** | Existing `@aiostreams/ui` Radix/Zag inputs, `react-hook-form`, `zod`, CodeMirror, `@dnd-kit` | Hard constraint: zero form replacement; harmonized via CSS custom properties only. |

### 1.4 React 19 Integration, Portals & Graceful Degradation
- **React 19 Event & Ref Conventions:** Wrap `material/react` primitives in thin `@aiostreams/ui/m3e/` barrel adapters only where Werk defaults apply (e.g., `WerkButton`, `WerkSplitButton`, `WerkDialog`, `WerkLoadingIndicator`) so prop types, refs, and custom events stay consistent across `packages/web` and `packages/frontend`.
- **Top-Layer Stacking over Fullscreen Video:** Fullscreen player overlays (`features/player/`) must mount inside the fullscreen container when `document.fullscreenElement` is active; `md3.io` `<dialog>` / `popover` overlays automatically promote to the browser Top Layer above fullscreen video without manual `z-index` hacks.
- **Reduced Motion & Constrained TV Mode (`html[data-perf]`):**
  - Under `@media (prefers-reduced-motion: reduce)` and `html[data-perf='lite']` / `html[data-perf='constrained']`, override `--mtrl-sys-motion-duration-*` to `0ms`, disable `backdrop-filter`, and disable Light-DOM `motion` spring scale/y-offset transitions while preserving focus rings (`2px solid var(--mtrl-sys-color-on-surface)`) and spoiler masks.

---

## 2. Werk × `md3.io` Token Architecture

All values below derive directly from Werk's verified palette (`packages/web/src/styles/werk/tokens.css`, `DESIGN.md`) translated into `md3.io`'s exact `--mtrl-sys-*` custom properties. **Never use stock Material purple (`#6750A4`) or cool slate grays.**

### 2.1 Color Role & 5-Step Tonal Surface Mapping

| `md3.io` Token (`--mtrl-sys-color-*`) | Dark Mode (Warm Carbon) | Light Mode (Archival Paper) | Werk Semantic Role |
| :--- | :--- | :--- | :--- |
| `--mtrl-sys-color-background` | `#141413` | `#f2f0ea` | App canvas (`--werk-canvas`) |
| `--mtrl-sys-color-surface` | `#141413` | `#f2f0ea` | Base surface |
| `--mtrl-sys-color-surface-dim` | `#0f0f0e` | `#e6e3da` | Recessed media wells, player backdrop |
| `--mtrl-sys-color-surface-bright` | `#2e2e2b` | `#ffffff` | Highlighted raised surface |
| `--mtrl-sys-color-surface-container-lowest` | `#0e0e0d` | `#ffffff` | Recessed code/filter wells (dark); crisp cards (light) |
| `--mtrl-sys-color-surface-container-low` | `#1b1b19` | `#fbfaf7` | Primary grouped section cards (`--werk-surface`) |
| `--mtrl-sys-color-surface-container` | `#20201d` | `#f5f3ed` | Default container, navigation rail/bar fill |
| `--mtrl-sys-color-surface-container-high` | `#242422` | `#ece9e1` | Interactive cards, chips, dialogs (`--werk-raised`) |
| `--mtrl-sys-color-surface-container-highest` | `#2f2e2b` | `#e2dfd6` | Active pills, hover fill, progress track |
| `--mtrl-sys-color-on-surface` | `#f3f2ee` | `#141413` | Primary ink (`--werk-ink`) |
| `--mtrl-sys-color-on-surface-variant` | `#c8c4bb` | `#4a4944` | Secondary ink (`--werk-ink-2`) |
| `--mtrl-sys-color-outline` | `#6e6c65` | `#77746c` | Strong control borders, active outlines |
| `--mtrl-sys-color-outline-variant` | `#34332f` | `#d9d5cb` | Subtle dividers (`--werk-hairline`) |
| `--mtrl-sys-color-primary` | `#e64415` | `#c8370f` | Werk Signal Orange (`#e64415` fill; `#c8370f` light WCAG AA) |
| `--mtrl-sys-color-on-primary` | `#141413` | `#fbfaf7` | High-contrast ink on Signal Orange |
| `--mtrl-sys-color-primary-container` | `#3a190e` | `#ffe4d6` | Deep ember (dark) / warm apricot wash (light) — never neon |
| `--mtrl-sys-color-on-primary-container` | `#ffbaa0` | `#551c0c` | Text/icons inside primary container |
| `--mtrl-sys-color-secondary` | `#c8c4bb` | `#4a4944` | Warm hardware stone (replaces Material pastel secondary) |
| `--mtrl-sys-color-on-secondary` | `#141413` | `#fbfaf7` | Ink on secondary |
| `--mtrl-sys-color-secondary-container` | `#2c2b28` | `#e4e0d7` | Active nav indicator pill, selected filter chip fill |
| `--mtrl-sys-color-on-secondary-container` | `#f3f2ee` | `#141413` | Ink/icon inside selected nav pill (active icon tinted Signal) |
| `--mtrl-sys-color-tertiary` | `#d99b26` | `#9a6b0d` | Warm amber (live/warning/ratings accent) |
| `--mtrl-sys-color-on-tertiary` | `#141413` | `#ffffff` | Ink on tertiary |
| `--mtrl-sys-color-tertiary-container` | `#33250c` | `#faeccd` | Tonal badge container for live/amber callouts |
| `--mtrl-sys-color-on-tertiary-container` | `#f5d08a` | `#473104` | Ink inside tertiary container |
| `--mtrl-sys-color-error` | `#e05555` | `#c93b3b` | Semantic error (`--werk-error`) |
| `--mtrl-sys-color-on-error` | `#141413` | `#ffffff` | Ink on error |
| `--mtrl-sys-color-error-container` | `#3d1414` | `#fde2e2` | Error alert/banner container |
| `--mtrl-sys-color-on-error-container` | `#ffb4b4` | `#691414` | Ink inside error container |
| `--mtrl-sys-color-success` | `#2e9e62` | `#227a4b` | Semantic OK (`--werk-ok`) |
| `--mtrl-sys-color-warning` | `#d99b26` | `#a67210` | Semantic Warn (`--werk-warn`) |
| `--mtrl-sys-color-scrim` | `#000000` | `#000000` | Dialog/sheet backdrop scrim |
| `--mtrl-sys-color-inverse-surface` | `#f3f2ee` | `#1b1b19` | Snackbar & tooltip surface |
| `--mtrl-sys-color-inverse-on-surface` | `#141413` | `#f3f2ee` | Snackbar & tooltip ink |
| `--mtrl-sys-color-inverse-primary` | `#c8370f` | `#f0562a` | Action link inside snackbar |

### 2.2 Typography, Shape, Density & Motion Tokens

```css
/* packages/ui/src/styles/werk-m3e-tokens.css */
:root {
  /* Typefaces (Akzidenz display, Diatype UI/body; Diatype Mono strictly for timecodes) */
  --mtrl-ref-typeface-brand: 'Akzidenz', 'Helvetica Neue', Arial, sans-serif;
  --mtrl-ref-typeface-plain: 'Diatype', 'Helvetica Neue', Arial, sans-serif;
  --werk-font-numeric: 'Diatype Mono', ui-monospace, monospace;

  /* Tighter Braun/Swiss display tracking & line-height overrides */
  --mtrl-sys-typescale-display-large-font-weight: 800;
  --mtrl-sys-typescale-display-large-letter-spacing: -0.028em;
  --mtrl-sys-typescale-display-large-line-height: 0.94;
  --mtrl-sys-typescale-headline-large-font-weight: 800;
  --mtrl-sys-typescale-headline-large-letter-spacing: -0.024em;
  --mtrl-sys-typescale-headline-medium-font-weight: 700;
  --mtrl-sys-typescale-headline-medium-letter-spacing: -0.018em;
  --mtrl-sys-typescale-title-large-font-weight: 700;
  --mtrl-sys-typescale-title-large-letter-spacing: -0.015em;
  --mtrl-sys-typescale-label-large-font-weight: 600;
  --mtrl-sys-typescale-label-large-letter-spacing: 0em;

  /* M3 Expressive Shape Scale (aligned to Werk 14px/16px/pill geometry) */
  --mtrl-sys-shape-corner-none: 0px;
  --mtrl-sys-shape-corner-extra-small: 4px;
  --mtrl-sys-shape-corner-small: 8px;
  --mtrl-sys-shape-corner-medium: 12px;
  --mtrl-sys-shape-corner-large: 16px;
  --mtrl-sys-shape-corner-extra-large: 28px;
  --mtrl-sys-shape-corner-full: 9999px;

  /* State Layer Opacities */
  --mtrl-sys-state-hover-state-layer-opacity: 0.08;
  --mtrl-sys-state-focus-state-layer-opacity: 0.12;
  --mtrl-sys-state-pressed-state-layer-opacity: 0.14;

  /* Werk Guardrailed Spring Curves (Damped Braun precision: Standard spatial for chrome, Expressive for hero/press) */
  --werk-spring-spatial-fast: linear(0, 0.009, 0.035 2.1%, 0.141, 0.281 6.7%, 0.723 12.9%, 0.938 16.7%, 1.017, 1.041 20.5%, 1.049 22.8%, 1.045 25.4%, 1.009 36.8%, 0.996 44.5%, 1);
  --werk-spring-spatial-fast-duration: 360ms;
  --werk-spring-spatial-default: linear(0, 0.006, 0.025 2.8%, 0.101 6.1%, 0.539 18.9%, 0.721 25.3%, 0.849 31.5%, 0.937 38.1%, 0.985 45.2%, 1.006 53.3%, 1.008 61.5%, 1);
  --werk-spring-spatial-default-duration: 420ms;
  --werk-spring-effects-fast: cubic-bezier(0.2, 0, 0, 1);
  --werk-spring-effects-fast-duration: 150ms;
  --werk-spring-effects-default: cubic-bezier(0.2, 0, 0, 1);
  --werk-spring-effects-default-duration: 220ms;

  /* Default density (0 for streaming/TV; -1 or -2 scoped to dense config tables in packages/frontend) */
  --mtrl-density: 0;
}

/* Dark / Light Scheme Wiring */
:root,
.dark,
[data-werk-theme='dark'] {
  color-scheme: dark;
  --mtrl-sys-color-primary: #e64415;
  --mtrl-sys-color-on-primary: #141413;
  --mtrl-sys-color-primary-container: #3a190e;
  --mtrl-sys-color-on-primary-container: #ffbaa0;
  --mtrl-sys-color-surface: #141413;
  --mtrl-sys-color-surface-container-lowest: #0e0e0d;
  --mtrl-sys-color-surface-container-low: #1b1b19;
  --mtrl-sys-color-surface-container: #20201d;
  --mtrl-sys-color-surface-container-high: #242422;
  --mtrl-sys-color-surface-container-highest: #2f2e2b;
  --mtrl-sys-color-on-surface: #f3f2ee;
  --mtrl-sys-color-on-surface-variant: #c8c4bb;
  --mtrl-sys-color-outline: #6e6c65;
  --mtrl-sys-color-outline-variant: #34332f;
}

html[data-werk-theme='light'] {
  color-scheme: light;
  --mtrl-sys-color-primary: #c8370f;
  --mtrl-sys-color-on-primary: #fbfaf7;
  --mtrl-sys-color-primary-container: #ffe4d6;
  --mtrl-sys-color-on-primary-container: #551c0c;
  --mtrl-sys-color-surface: #f2f0ea;
  --mtrl-sys-color-surface-container-lowest: #ffffff;
  --mtrl-sys-color-surface-container-low: #fbfaf7;
  --mtrl-sys-color-surface-container: #f5f3ed;
  --mtrl-sys-color-surface-container-high: #ece9e1;
  --mtrl-sys-color-surface-container-highest: #e2dfd6;
  --mtrl-sys-color-on-surface: #141413;
  --mtrl-sys-color-on-surface-variant: #4a4944;
  --mtrl-sys-color-outline: #77746c;
  --mtrl-sys-color-outline-variant: #d9d5cb;
}
```

### 2.3 Branded Loading & Progress Token Overrides
Every `md3.io` `<LoadingIndicator />` and `<Progress />` inherits Werk brand tokens automatically — never blue or purple:
- **Contained Morphing Loader:** Active morphing shape in `--mtrl-sys-color-primary` (`#e64415` dark / `#c8370f` light) centered inside a `--mtrl-sys-color-primary-container` (`#3a190e` dark / `#ffe4d6` light) circular container (`size={48}` for page/modal waits, `size={32}` for inline refreshes).
- **Wavy / Linear Media Progress (`<Progress shape="wavy" />`):** Active wave in `--mtrl-sys-color-primary`, buffer ahead track in `color-mix(in srgb, var(--mtrl-sys-color-primary) 28%, var(--mtrl-sys-color-surface-container-highest))`, remaining track in `--mtrl-sys-color-surface-container-highest`.
- **Skeletons (`card-skeleton.tsx`, `packages/ui/src/skeleton/`):** Base fill `--mtrl-sys-color-surface-container-low`, subtle warm shimmer highlight `--mtrl-sys-color-surface-container-high` (zero cold blue-gray).

---

## 3. Expressive Design Patterns Applied to Werk Surfaces

### 3.1 App Chrome (`packages/web/src/components/shell/` & `packages/frontend/src/app/`)
- **Navigation Rail / Top Bar (`packages/web`):**
  - Replace custom nav button lists in `components/shell/nav/` with `md3.io` `NavigationRail` (desktop/tablet sidebar mode) and `NavigationBar` / floating `Toolbar` (compact/top-tab mode).
  - Active indicator pill uses `--mtrl-sys-color-secondary-container` with the active icon tinted `--mtrl-sys-color-primary` (preserving Werk's iconic Signal Orange active-icon rule from `WERK_UI_RULES.md`).
  - Keep `BrandLogo` (`werk-wordmark.svg` / `werk-mark-dark.svg`) pinned top-left above the rail/bar.
- **Configurator Navigation (`packages/frontend`):**
  - Replace the purple sidebar/tabs in `app/configure/layout.tsx` and `app/dashboard/shell.tsx` with `md3.io` `NavigationRail` (desktop) + `NavigationDrawer` (mobile) + a bottom/top **Floating `Toolbar`** holding the primary `SplitButton` (**Save & Install** primary action + dropdown for Copy Manifest URL / Export JSON / QR Pair).

### 3.2 Poster Cards (Custom Light-DOM React — `packages/web/src/components/media/cards.tsx`)
Poster cards stay in **Light DOM** for 60 fps scrolling across 100+ items while adopting full M3 Expressive token and shape physics:
- **Geometry & Containment:** Outer container `--mtrl-sys-shape-corner-large` (`16px`) on `--mtrl-sys-color-surface-container-low` (zero `1px` border at rest); inner artwork clipped to `12px` (`--mtrl-sys-shape-corner-medium`) when padded or flush `16px` on full-bleed posters.
- **Interactive States:**
  - **Rest:** Flat tonal card (`surface-container-low`), Akzidenz 700 title (`1.02rem`, `--mtrl-sys-color-on-surface`), Diatype subtitle (`--mtrl-sys-color-on-surface-variant`).
  - **Hover / Focus:** Surface steps to `surface-container-high`, subtle `scale(1.025)` via `--werk-spring-spatial-fast`, focus ring `2px solid var(--mtrl-sys-color-on-surface)` (`offset: 3px`).
  - **Press (Shape Morph):** Corner radius tightens `16px → 10px` (`--werk-spring-spatial-fast`) with `scale(0.97)` — tactile Braun hardware click without bouncy overshoot.
- **Badges & Progress:** Watch-progress bar uses `3px` `--mtrl-sys-color-primary` over `--mtrl-sys-color-surface-container-highest`. Format/HDR/rating badges use compact `8px` tonal pills (`surface-container-highest` or `tertiary-container` for Live/4K) — sentence case, zero all-caps.

### 3.3 Content Rows, Carousels & Hero (`items-row.tsx`, `media-row/`, `hero.tsx`)
- **Row Rhythm:** Section headers in Akzidenz 700 (`headline-medium`) paired with a Signal Orange row numeral/accent bar and an `md3.io` `Button` (`variant="text"`) for **See all** + `IconButton` pair (`variant="tonal"`) for horizontal scroll nudging.
- **Hero Banner (`hero.tsx`):** Full-bleed artwork with warm carbon scrim (`#141413` gradient, never cold black), Akzidenz 800 title, and an `md3.io` **`SplitButton`** (**Play / Resume 41:20** in Signal Orange `primary` + chevron menu opening the Versions Picker sheet) beside a tonal `ButtonGroup` (Watchlist, Mark Watched, Trailer, More).

### 3.4 Settings & AIOStreams Config Views (`packages/web/src/app/settings/` & `packages/frontend/src/components/menu/`)
- **Grouped Tonal Containers:** Replace flat border-separated rows with M3 Expressive **grouped section cards** (`surface-container-low`, `20px` outer radius, `2px` inner vertical gap between list items where the first item has `20px 20px 6px 6px`, middle items `6px`, last item `6px 6px 20px 20px` — authentic M3 Expressive segmented list grouping).
- **Density Scoping:** Apply `--mtrl-density: -1` on `packages/frontend` settings cards and `--mtrl-density: -2` on dense addon/filter lists (`my-addons.tsx`, `filters/index.tsx`, `dashboard/*`) so power-user density stays crisp.
- **Dialogs, Sheets & Menus:** Migrate all modals (`config-modal.tsx`, `link-offer-modal.tsx`, `audience-modal.tsx`, `item-menu.tsx`, Versions Picker) to `md3.io` `Dialog`, `SideSheet` / `BottomSheet`, and `Menu` with `28px` (`extra-large`) corners on `surface-container-high` and Werk dot-matrix watermark in the sheet/dialog header.

### 3.5 Loading, Progress, Empty & Error States
- **Short Waits (`200ms–5s`):** `md3.io` `<LoadingIndicator contained />` in Signal Orange on `primary-container` (replaces `packages/ui/src/loading-spinner/`).
- **Determinate / Streaming Waits (Addon Fetching, Manifest Sync, Buffering):** `md3.io` `<Progress shape="wavy" />` (linear with `buffer` prop for media/stream loading; circular `size={48}` for modal tasks).
- **Empty & Error States (`empty-state.tsx`, `unreachable.tsx`):** Centered tonal card (`surface-container-low`, `28px` radius), Werk breathing signal dot or vector icon in `primary-container` / `error-container`, sentence-case headline, and an `md3.io` `Button` (`variant="filled"` or `"tonal"`).

---

## 4. Forms Preservation & Visual Harmony Contract

**HARD CONSTRAINT: Zero form inputs, validation hooks, or form state libraries are migrated to `md3.io`.**

### 4.1 Explicit Out-of-Scope Files (Do NOT Swap Components)
- **`packages/ui/src/` (Keep Radix / Zag / React Hook Form Primitives Intact):**
  - `form/{form.tsx,fields.tsx,schema-presets.ts,submit-field.tsx,zod-resolver.ts}`
  - `text-input/`, `textarea/`, `password-input/`, `number-input/`, `duration-input/`, `color-input/`
  - `select/`, `native-select/`, `combobox/`, `autocomplete/`
  - `checkbox/`, `radio-group/`, `switch/`, `slider/`
  - `date-picker/`, `calendar/`, `simple-dropzone/`, `basic-field/`
- **`packages/frontend/src/` (Keep Complex Editors & DnD Intact):**
  - All `react-hook-form` + `zod` form flows in `components/menu/{addons,filters,formatter,services,sorting,profiles,proxy,miscellaneous}/`
  - `@uiw/react-codemirror` expression/SEL editors and `@dnd-kit/*` sortable lists

### 4.2 Visual Harmonization Rules (Zero Clash Around Untouched Forms)
Add a single token-bridge stylesheet (`packages/ui/src/styles/werk-forms-harmony.css`) that maps existing `@aiostreams/ui` CSS variables onto the new `--mtrl-sys-*` tokens without changing any DOM structure or JS behavior:
- **Input Backgrounds:** Map `--input-bg` / `--paper` to `var(--mtrl-sys-color-surface-container-highest)` (filled look) or `var(--mtrl-sys-color-surface-container-lowest)` inside `surface-container-low` section cards.
- **Borders & Focus Rings:** Idle border `1px solid var(--mtrl-sys-color-outline-variant)`; focus border `2px solid var(--mtrl-sys-color-primary)` with zero purple `--color-brand-*` bleed (re-map `--color-brand-500` in `packages/frontend/src/app/theme-v4.css` from `97 82 223` to `230 68 21`).
- **Radii & Typography:** Align text inputs/selects to `var(--mtrl-sys-shape-corner-medium)` (`12px`), labels to `Diatype` 600 (`--mtrl-sys-color-on-surface`), helper text to `--mtrl-sys-color-on-surface-variant`.
- **Action Footers:** Place untouched forms inside `md3.io` `<Card>` sections, and use `md3.io` `<Button>` / `<ButtonGroup>` for form Reset / Save / Test action bars (wiring native `<button type="submit">` or calling `form.handleSubmit()` from `onClick`).

---

## 5. Dedicated Icon Pipeline, Emoji Purge & Global Iconography Overhaul Plan

### 5.1 Unified Icon Architecture (Shadow DOM + Light DOM)
Because `md3.io` does **not** ship an icon library and accepts icons as **SVG markup strings** (`icon="<svg ...>"`) inside Shadow DOM, build a single tree-shaken icon registry in `packages/ui/src/icons/`:

- **Canonical Icon Set:** **Material Symbols Rounded** (weight `500`, optical size `24`, grade `0` light / `-25` dark for optical balance; `FILL: 0` at rest, `FILL: 1` for active/selected nav and toggle states).
- **Delivery Format:** Self-hosted static SVG path map (`packages/ui/src/icons/registry.ts`) generated at build time from `@material-symbols/svg-500` (only the ~85–110 icons actually used — zero multi-megabyte font downloads, zero FOUT, instant rendering inside Shadow DOM!).
- **Dual-Mode API (`packages/ui/src/icons/werk-icon.tsx`):**
  1. `werkIconSvg(name, { filled?: boolean, size?: number }): string` — returns a clean, sanitized `<svg viewBox="0 -960 960 960" fill="currentColor">...</svg>` string for `md3.io` `icon={werkIconSvg('play_arrow', { filled: true })}` props.
  2. `<WerkIcon name="play_arrow" filled={active} size={20} className="..." />` — thin Light-DOM React component rendering the exact same SVG path with `aria-hidden="true"` and semantic `currentColor` inheritance.

### 5.2 Complete Codebase Emoji Purge Inventory & Replacement Plan
Live scan of the repository identified **522 total emoji occurrences** across four packages. Every UI-facing emoji must be replaced with a structured icon key (`WerkIconName`) rather than raw Unicode:

| Package / Location | Count | Current Emoji Usage | Replacement Strategy & Target Icon(s) |
| :--- | :---: | :--- | :--- |
| `packages/core/src/utils/formatter-definitions.ts` | 128 | Stream formatter preset preview strings & template labels (`🎥`, `🔊`, `🌐`, `⚡`, `📦`, `💾`, `🌱`, `📺`, `🔥`) | **Keep user-configurable Stremio stream output strings** (since Stremio clients render plain text), **purge all UI labels/descriptions/category headers** in formatter pickers → `movie`, `volume_up`, `language`, `bolt`, `inventory_2`, `storage`, `eco`, `tv`, `local_fire_department`. |
| `packages/core/src/presets/{mediafusion,penguplay,stremthru,meteor,...}.ts` | 81+ | Addon preset descriptions, status tags, option labels (`⚠️`, `✅`, `🔑`, `🚀`, `🎬`, `📡`) | Replace UI metadata emojis with structured `icon?: WerkIconName` field on preset option schemas → `warning`, `check_circle`, `key`, `rocket_launch`, `theaters`, `cell_tower`. |
| `packages/core/src/main/statistics.ts` & `packages/core/src/utils/constants.ts` | 63 | Filter/sort/stats category labels (`🎞️`, `🎧`, `💬`, `🏷️`, `📊`, `🔒`, `⭐`) | Add semantic `icon` key to constants/stat descriptors; strip leading emojis from display strings → `video_file`, `headphones`, `subtitles`, `label`, `bar_chart`, `lock`, `star`. |
| `packages/core/src/streams/{fetcher,filterer}.ts` & `builtins/library/meta.ts` | 24 | Diagnostic/status strings shown in config & test output | Strip emojis; return typed `severity` (`info`/`warn`/`error`/`success`) rendered via `<WerkIcon />` in frontend. |
| `packages/frontend/src/utils/diff/manifest.ts` | 8 | `⚑ CATALOG ORDER`, `⚑ NEW CATALOG`, `⚑ CATALOG REMOVED`, `⚑ EXTRA REQUIRED`, `⚑ CATALOG CHANGED`, `⚑ NEW ID PREFIXES` | Replace `⚑` prefix with `flag` badge component (`<WerkIcon name="flag" />`) + tonal `tertiary-container` / `error-container` badge. |
| `packages/web/src/app/settings/_components/reaction-setting.tsx` & `packages/web/src/lib/settings/index.ts` | 36 | Watch Party reaction picker (`👍`, `👎`, `👏`, `🙌`, `🙏`, `🤝`, etc.) | **Intentional exception / curated choice:** Either preserve Watch Party chat reactions as user-authored reaction glyphs (distinct from UI chrome) OR map default quick-reactions to crisp vector badges (`thumb_up`, `favorite`, `celebration`, `sentiment_very_satisfied`, `local_fire_department`) while keeping custom emoji input optional. |
| `packages/web/src/components/media/scores.tsx` & `lib/input/keys.ts` | 3 | Star/score glyph & keycap symbols | Replace with `star` (filled) and dedicated SVG keycap glyphs (`key-caps.tsx`). |
| `packages/ui/src/shared/donation-modal.tsx` & `utils/clipboard.ts` | 2 | `💖` in donation modal; `⌘` shortcut hint | Replace `💖` with `<WerkIcon name="favorite" filled />` tinted `--mtrl-sys-color-primary`; keep `⌘` (macOS hardware key symbol, not an emoji). |

### 5.3 Existing Icon Consolidation Rules
- **Retire fragmented packs:** Remove `lucide-react` from `packages/frontend` and remove `react-icons/bi`, `react-icons/lu`, `react-icons/md`, `react-icons/fa`, and `react-icons/pi` from `packages/web` and `packages/frontend` (retain only brand-mark SVGs in `components/brand-icons.tsx` and `components/shared/social-icon.tsx` for third-party logos like IMDb, TMDB, Trakt, GitHub, Discord).
- **Optical & Semantic Rules:**
  - Nav icons: `24px`, `filled: true` when active (tinted `--mtrl-sys-color-primary`), `filled: false` at rest (`--mtrl-sys-color-on-surface-variant`).
  - Button / Chip / List-row icons: `18px–20px`, inherit `currentColor`.
  - Card overlay / Player controls: `22px–24px`, high-contrast `--mtrl-sys-color-on-surface` (or `#f3f2ee` over video).

---

## 6. Codebase-Aware Component Migration Matrix

| Existing File / Component | Action | Target Component | Key Props, Shadow DOM / Token & Motion Notes |
| :--- | :--- | :--- | :--- |
| `packages/frontend/src/app/theme-v4.css` & `globals.css` | **Restyle Tokens Only** | `@aiostreams/ui/werk-m3e-tokens.css` | Delete `#6152df` purple, `Inter` default, and `.halo` rainbow gradient; wire Warm Carbon/Archival Paper + Signal Orange tokens. |
| `packages/web/src/styles/werk/tokens.css` | **Upgrade to Source of Truth** | Shared `--werk-*` + `--mtrl-sys-*` | Add 5-step `surface-container-*`, `primary-container`, `outline-variant`, shape & spring tokens. |
| `packages/ui/src/button/` | **Swap to `md3.io`** | `Button`, `IconButton`, `SplitButton`, `ButtonGroup` (`material/react`) | Map `intent="primary"` → `variant="filled"`, `secondary` → `tonal`, `outline` → `outlined`, `ghost` → `text`; pass `icon={werkIconSvg(...)}`. |
| `packages/ui/src/modal/` & `drawer/` | **Swap to `md3.io`** | `Dialog`, `BottomSheet`, `SideSheet` (`material/react`) | Native Top Layer; `28px` corners; keep `WerkDotMatrix` header watermark in light-DOM slot. |
| `packages/ui/src/dropdown-menu/`, `context-menu/`, `popover/` | **Swap to `md3.io`** | `Menu`, `MenuItem` (`material/react`) | Native `popover` Top Layer; replaces Radix popper positioning for action menus (keep Radix Select/Combobox untouched inside forms). |
| `packages/ui/src/tabs/` & `packages/web/src/components/pill-tabs.tsx` | **Swap to `md3.io`** | `Tabs` / `SegmentedButton` (`material/react`) | Expressive pill indicator morphing on `--werk-spring-spatial-fast`. |
| `packages/ui/src/badge/` & `packages/web/src/components/filter-bar.tsx` | **Swap to `md3.io`** | `Badge`, `Chip` (`material/react`) | Filter chips (`variant="filter"`) with `selected` tonal morph (`surface-container-high` → `primary-container`). |
| `packages/ui/src/loading-spinner/` | **Swap to `md3.io`** | `LoadingIndicator`, `Progress` (`material/react`) | Styled strictly in Signal Orange + `primary-container`; wavy linear progress for streaming/fetch waits. |
| `packages/ui/src/tooltip/` & `toaster/` | **Swap to `md3.io`** | `Tooltip`, `Snackbar` (`material/react`) | Rich tooltips for config explanations; `inverse-surface` snackbars (retire `sonner` once parity verified). |
| `packages/web/src/components/shell/nav/` | **Swap to `md3.io`** | `NavigationRail`, `NavigationBar`, `Toolbar` (`material/react`) | Signal Orange active icon inside `secondary-container` pill; supports docked/floating/top-bar settings. |
| `packages/frontend/src/app/configure/layout.tsx` & `dashboard/shell.tsx` | **Swap to `md3.io`** | `NavigationRail`, `NavigationDrawer`, Floating `Toolbar` + `SplitButton` | Replaces upstream purple shell with Werk M3E configurator chrome & floating Save/Install bar. |
| `packages/web/src/components/media/cards.tsx` & `card-preview.tsx` | **Build Custom M3E Light-DOM** | `WerkPosterCard`, `WerkWideCard` | Light DOM + `motion`; `16px → 10px` press corner morph, `surface-container-low → high` hover, zero Shadow DOM overhead. |
| `packages/web/src/components/media/{items-row.tsx,hero.tsx,media-row/}` | **Wrap + Restyle M3E Light-DOM** | Custom rail/hero + `md3.io` `SplitButton` & `IconButton` | Hero CTA becomes `SplitButton` (Play/Resume + Versions); rails keep Embla/virtualization with M3E header rhythm. |
| `packages/web/src/app/live-tv/` & `app/sports/` | **Wrap + Restyle M3E Light-DOM** | Tonal containers + `md3.io` `Chip`, `Tabs`, `SplitButton` | Virtualized 2D EPG grid & pitch/match cards stay Light DOM; filters/tabs/actions use `md3.io`. |
| `packages/web/src/app/settings/` & `packages/frontend/src/components/menu/*` | **Wrap with `md3.io` Containers** | `Card`, `List`, `ListItem`, `Divider` + untouched Light-DOM forms | Segmented grouped container radii (`20px`/`6px`); `--mtrl-density: -1/-2` in configurator. |
| `packages/ui/src/{form,text-input,select,switch,checkbox,slider,...}` | **Leave Untouched (Token Harmonize)** | Existing Radix / Zag / RHF primitives | Zero component replacement; restyled cleanly via `werk-forms-harmony.css`. |

---

## 7. Phased Execution Roadmap & QA Verification Gates

### Phase 1: `md3.io` Foundation, Werk Token Layer & Browser-Floor Cutover
- **Files:** `packages/ui/package.json`, `packages/ui/src/styles/{werk-m3e-tokens.css,werk-forms-harmony.css}`, `packages/web/src/styles/werk/tokens.css`, `packages/frontend/src/app/{theme-v4.css,globals.css}`, `packages/web/package.json`, `packages/frontend/package.json`, `packages/web/rsbuild.config.ts`.
- **Verification Gate:** Both `pnpm -F @aiostreams/web build` and `pnpm -F @aiostreams/frontend build` succeed; zero `#6152df` / purple tokens remain in computed styles; `data-werk-theme="dark"` and `"light"` switch all `--mtrl-sys-color-*` roles across Shadow DOM boundaries.

### Phase 2: Unified Icon Pipeline & Complete Emoji Purge
- **Files:** `packages/ui/src/icons/{registry.ts,werk-icon.tsx}`, `packages/core/src/{utils/constants.ts,utils/formatter-definitions.ts,presets/*,main/statistics.ts}`, `packages/frontend/src/utils/diff/manifest.ts`, `packages/ui/src/shared/donation-modal.tsx`, `packages/web/src/components/media/scores.tsx`.
- **Verification Gate:** Automated regex CI check confirms **0 UI-chrome emojis** in `packages/frontend/src`, `packages/ui/src`, and `packages/core/src` metadata labels; `lucide-react` and non-brand `react-icons` imports removed; icons render crisply in both `md3.io` Shadow DOM props and Light DOM.

### Phase 3: App Shell, Navigation & Werk-Branded Loading States
- **Files:** `packages/web/src/components/shell/{layout.tsx,nav/*}`, `packages/frontend/src/app/{configure/layout.tsx,dashboard/shell.tsx}`, `packages/ui/src/loading-spinner/*`, `packages/web/src/components/empty-state.tsx`.
- **Verification Gate:** Keyboard/focus traversal works cleanly through `NavigationRail`/`NavigationBar`/`Toolbar`; `LoadingIndicator` and wavy `Progress` render in Signal Orange `#e64415` on `#3a190e` (dark) and `#c8370f` on `#ffe4d6` (light).

### Phase 4: Poster Cards, Content Rows, Hero & Media Views
- **Files:** `packages/web/src/components/media/{cards.tsx,card-preview.tsx,card-skeleton.tsx,hero.tsx,items-row.tsx}`, `packages/web/src/app/{home,item,live-tv,sports}/*`, pruning superseded overrides in `packages/web/src/styles/werk/{cards.css,surfaces.css,detail.css}`.
- **Verification Gate:** 60 fps scroll verified on 100+ poster rows and EPG guide; press corner morph (`16px → 10px`) smooth on modern browsers and snaps cleanly (`0ms`) under `prefers-reduced-motion` and `html[data-perf='lite']`.

### Phase 5: Settings, AIOStreams Config Containers & Form Harmonization
- **Files:** `packages/frontend/src/components/menu/*`, `packages/web/src/app/settings/*`, `packages/ui/src/{modal,drawer,dropdown-menu,tabs,tooltip}/*`.
- **Verification Gate:** Every `react-hook-form` / `zod` submission, CodeMirror expression edit, and `@dnd-kit` reorder passes existing tests with zero regressions; visual audit confirms untouched inputs harmonize seamlessly inside `md3.io` grouped containers.

### Phase 6: Motion Polish, Accessibility & Cross-Surface QA
- **Verification Gate:** WCAG AA contrast check (`>= 4.5:1` text, `>= 3:1` UI) in both Dark Warm Carbon and Light Archival Paper; full keyboard + Top Layer `popover` focus-trap audit; Playwright/visual snapshots across Desktop, Mobile, and 1080p TV mode; `pnpm test` and `typecheck` green across all packages.

---

## 8. Addendum: `apps/tizen-native` (Rust + Slint 1.19.1) Parity Specification

`apps/tizen-native` targets 2018–2020 Samsung TVs (Q60T, Tizen 5.5, 32-bit `armv7l` softfp, OpenGL ES 2.0 + FemtoVG, `33 ms` p95 frame budget). It does **not** use `md3.io`, but achieves 1:1 visual parity through three clean upgrades:

1. **Extend Token Sync (`apps/tizen-native/scripts/sync-tokens.mjs` → `crates/werk-ui/ui/theme.slint`):**
   - Parse the new 5-step `--mtrl-sys-color-surface-container-*`, `primary-container`, `on-primary-container`, `secondary-container`, `tertiary-container`, and `outline-variant` hex tokens from `packages/web/src/styles/werk/tokens.css` and emit them onto `global Theme` in `theme.slint` (both dark and light branches).
   - Add shape tokens (`radius-xs: 4px`, `radius-sm: 8px`, `radius-md: 12px`, `radius-lg: 16px`, `radius-xl: 28px`, `radius-full: 9999px`) and grouped-list corner helpers to `theme.slint`.
2. **Unified SVG Icon Sync (`crates/werk-ui/ui/icons/*.svg`):**
   - Replace the ~48 standalone SVGs in `crates/werk-ui/ui/icons/` from the exact same **Material Symbols Rounded (weight 500)** SVG source used by `packages/ui/src/icons/registry.ts`, adding `-fill.svg` variants for active nav/favorite states. Zero runtime overhead.
3. **Hardware-Safe Motion & Loading (`Perf.light` Gated):**
   - Map M3 Expressive's official `cubic-bezier` spring approximations into `Theme` easing/duration constants for Slint `animate` blocks (`animate border-radius`, `animate background`, `animate y/x`), gated strictly by `Perf.light ? 0ms : ...`.
   - **Q60T Guardrail:** Do **not** port 60 fps multi-shape Bezier path morphing (`LoadingIndicator`) to FemtoVG. Style loading states in `Theme.signal` on `Theme.primary-container` using a lightweight rotating circular arc or the existing diagonal dot-matrix wave (`mark.slint` / `splash.slint`).
   - Run `just verify` + `just build-tizen` + `scripts/check-glibc.sh` (`<= GLIBC_2.24`) and re-verify Q60T gate G3 (`interval p95 <= 33 ms`) and G5 (`VmRSS < 180 MiB`).
