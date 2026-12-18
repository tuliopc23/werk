# 01 — Design System, Canonical Tokens & Multi-Platform Ergonomics

> **Goal:** Establish one canonical Braun / Dieter Rams / Swiss Functionalist Design Token Contract (`tokens.json` v2) reconciled with the live `werk-polish` codebase (`DESIGN.md`, `WERK_UI_RULES.md`, `packages/web/src/styles/werk/tokens.css`), and specify exact native translations for Web/TV, Apple HIG (Liquid Glass + Icon Composer), and Android (Material 3 + TV Guidelines).

---

## 1. Ground-Truth Token Reconciliation (Mandatory Cleanup)

**Audit Finding:** `werk-assets/tokens.json` in `werk-polish` is out of date—it lists `Familjen Grotesk` / `Host Grotesk` / `Fragment Mono` and sharp `2px`/`4px` radii, whereas `DESIGN.md`, `WERK_UI_RULES.md`, `packages/web/src/styles/werk/tokens.css`, and `packages/web/src/styles/werk/premium-fonts.css` use **Akzidenz-Grotesk Pro**, **ABC Diatype**, **ABC Diatype Mono**, and warm rounded radii (`0.875rem` / `1rem` / `9999px`).

**Action Required:** Replace `werk-assets/tokens.json` with the **Canonical Token Contract v2** below and add a codegen script (`scripts/werk/sync-tokens.mjs`) that emits:
1. `packages/web/src/styles/werk/tokens.css` (plain hex + space-separated RGB triplets ONLY—zero `oklch()`, zero `color-mix()` for 2020 Smart TVs).
2. `WerkDesignSystem/Generated/WerkTokens.swift` (Build B).
3. `core/designsystem/generated/WerkTokens.kt` (Build C).

### Canonical `tokens.json` v2 Schema

```json
{
  "schemaVersion": "2.0.0",
  "brand": "Werk",
  "colors": {
    "signal": {
      "base": "#e64415",
      "darkTextSafe": "#f0562a",
      "lightTextSafe": "#c8370f",
      "onSignal": "#141413"
    },
    "semantic": {
      "ok": "#2e9e62",
      "warn": "#d99b26",
      "error": "#c93b3b"
    },
    "dark": {
      "canvas": "#141413",
      "surface": "#1b1b19",
      "raised": "#242422",
      "hairline": "#34332f",
      "ink": "#f3f2ee",
      "ink2": "#c8c4bb",
      "ink3": "#96938a",
      "ring": "#f3f2ee"
    },
    "light": {
      "canvas": "#f2f0ea",
      "surface": "#fbfaf7",
      "raised": "#ffffff",
      "hairline": "#d9d5cb",
      "ink": "#141413",
      "ink2": "#4a4944",
      "ink3": "#636058",
      "ring": "#141413"
    }
  },
  "typography": {
    "display": {
      "family": "Akzidenz-Grotesk Pro",
      "webFamily": "'Akzidenz', 'Helvetica Neue', Arial, sans-serif",
      "weights": [700, 800],
      "heroLineHeight": 0.92,
      "heroTrackingEm": -0.028,
      "rowLineHeight": 1.05,
      "rowTrackingEm": -0.018
    },
    "ui": {
      "family": "ABC Diatype",
      "webFamily": "'Diatype', 'Helvetica Neue', Arial, sans-serif",
      "weights": [400, 500, 700],
      "bodyLineHeight": 1.5,
      "casing": "sentence-case-only"
    },
    "timecode": {
      "family": "ABC Diatype Mono",
      "webFamily": "'Diatype Mono', ui-monospace, monospace",
      "weights": [400, 500],
      "features": ["tnum"],
      "usage": "player-timecodes-only"
    }
  },
  "radii": {
    "card": 14,
    "panel": 16,
    "pill": 9999
  },
  "spacing": {
    "xs": 4,
    "sm": 8,
    "md": 16,
    "lg": 24,
    "xl": 32
  },
  "motion": {
    "splashMinMs": 2200,
    "focusSpringResponse": 0.22,
    "focusSpringDamping": 0.86
  }
}
```

### Strict Typographic & Surface Rules (All Platforms)
1. **Sentence case everywhere:** No all-caps section headers, tab labels, or micro-badges (exceptions: standard acronyms like `HDR`, `4K`, `DV`, `FHD`, `EPG`, `UFC`, `F1`, `NBA`).
2. **Timecodes only for Mono:** `ABC Diatype Mono` is strictly reserved for player timecodes, live match clocks, and scrub timestamps (`tabular-nums`). General metadata, codec badges, and UI copy use `ABC Diatype` with `tabular-nums` where numerals align vertically (standings tables, EPG times).
3. **Diacritics:** All bundled font weights (`packages/web/src/styles/werk/fonts-premium/`) cover EN, PT-BR, ES, and FR diacritics.
4. **Tonal Elevation over Drop Shadows:** Express hierarchy via `canvas → surface → raised` + `1px` `hairline` borders, never heavy shadows.
5. **Single Functional Accent:** Signal Orange (`#e64415`) is reserved exclusively for active focus/playhead progress, active nav icon, primary Play CTA, live indicators, active audio focus in Multiview, and the brand mark's top-right dot & underline bar.

---

## 2. Brand Mark, 3×3 Dot-Matrix Geometry & Icon Composer (`.icon`)

Audited from `packages/web/src/assets/werk-mark-dark.svg`, `packages/web/src/assets/werk-wordmark.svg`, and `packages/web/src/components/brand-logo.tsx`:

- **Mark Geometry:** A flat, grid-aligned **3×3 circular dot matrix** (8 neutral dots + **top-right dot in Signal Orange `#e64415`**) sitting above a horizontal **Signal Orange `#e64415` underline bar**.
- **Wordmark:** `WERK` uppercase geometric grotesque at uniform cap height, underlined by a Signal Orange bar spanning the wordmark width, paired with the 3×3 dot matrix aligned to the upper-right corner.
- **Theme Switching:** Dark theme uses chalk wordmark `#f3f2ee` + graphite/grey dots; Light theme uses carbon wordmark `#141413` + dark dots. Signal Orange `#e64415` never changes.
- **Watermarks:** Low-opacity 3×3 dot-matrix watermark appears on Sign-In, Settings header, and Player Pause screen.
- **Apple Icon Composer (`.icon` bundle for OS 26/27):**
  - **Layer 0 (Background):** Solid Matte Carbon `#141413` (Dark/Default) or Braun Chalk `#f2f0ea` (Light appearance) with subtle micro-grain material.
  - **Layer 1 (Grid Base):** The 8 neutral circular dots extruded with subtle specular edge lighting for Liquid Glass light refraction.
  - **Layer 2 (Signal Accent):** Top-right Signal Orange `#e64415` dot + bottom Signal Orange bar on the foreground parallax plane (tvOS layered parallax + iOS/macOS tinted/clear icon modes preserve dot contrast).
  - **Monochrome / Tinted Mode:** Maps Layer 2 to system tint while preserving 3×3 dot negative space.

---

## 3. Platform-Native UI Adaptation Matrix

Werk shares one visual soul across all platforms while respecting each OS's native ergonomics and Human Interface Guidelines.

### 3.1 Build A — Web, Desktop & Smart TV (`werk-aiostreams`)
- **CSS Architecture:** All rules live in `packages/web/src/styles/werk/*.css` using `html [data-ui='...']` specificity to outrank Tailwind utilities without mutating upstream TSX structure.
- **Navigation (`data-nav-*`):** Geometric spatial focus navigation (`packages/web/src/lib/input/`). Active focus ring is unmistakable (`2px solid var(--ring)`, `2px` offset).
- **TV Performance Tiers (`tv-lite.css`):**
  - `html[data-perf='lite']` (all Smart TVs) and `html[data-perf='constrained']` (measured low-end TVs): disable CSS transitions, keyframe animations, `backdrop-filter`, and hover card scaling. Keep spoiler blurs and crisp focus outlines intact.
  - `dist-legacy` build gate: `scripts/werk/check.sh` fails if any `oklch()` or `color-mix()` appears in compiled CSS.
- **TV Remote Key Map (Tizen, webOS, Android TV WebView, Desktop):**
  - `Channel Up` / `Channel Down` (`PageUp` / `PageDown`, Tizen `427`/`428`, webOS `33`/`34`): Direct channel zap in Live TV & Player.
  - `Previous / Last Channel` (`Shift+L`, remote `PRE-CH`): Instant toggle to previous channel (`lastChannelId()`).
  - `Info` / `I` / `N`: Opens In-Player Match Sheet (when watching a matched sports fixture) or Now/Next + Telemetry HUD.
  - `Long-Press OK / Enter` (`>= 450ms`): Opens Context Sheet (Add to Favourites, Choose Feed/Backup, Set Reminder, Hide Channel/Group, Mark Watched).
  - `0–9` Digits: Direct channel number entry overlay (`NumberEntry` in `packages/web/src/features/live-tv/channel-number.tsx`).
  - `Back`: Restores exact `PageStack` focus element and scroll offset.

### 3.2 Build B — Apple Native (iOS 26/27, iPadOS 26/27, tvOS 26/27, macOS 27.3+, visionOS)
- **Apple HIG + Liquid Glass:**
  - **Navigation Chrome Only:** Apply Liquid Glass (`.glassEffect(...)` / standard OS 26–27 `TabView` floating tab bar, `.searchable`, translucent toolbars, and player HUD pill controls) exclusively to floating navigation and playback overlays—**never** behind poster grids or EPG cells (which stay solid Braun Matte Carbon `#141413` / Surface `#1b1b19` for zero legibility loss and 120Hz ProMotion smoothness).
  - **iOS / iPadOS:** Floating bottom `TabView` (`Home`, `Sports`, `Live TV`, `Library`, `Search`) with `tabBarMinimizeBehavior(.onScrollDown)` on iPhone and sidebar-adaptable `.tabViewStyle(.sidebarAdaptable)` on iPadOS.
  - **tvOS 26/27:** Top floating Liquid Glass tab bar; native `.hoverEffect(.highlight)` + custom Braun Signal Orange focus ring on cards; Top Shelf extension for Continue Watching & Live Matches; Siri Remote touch/clickpad scrubbing with live Trickplay preview.
  - **macOS 27.3+:** Native `NavigationSplitView` sidebar with Liquid Glass vibrancy, unified toolbar search, keyboard shortcuts (`Space`, `J/K/L`, `Cmd+F`, `Cmd+Shift+L` Last Channel, `I` Match Sheet/Telemetry, `S` Spoiler Mode), native full-screen space without black flash.
  - **visionOS (Phase 2):** Spatial curved cinema window with automatic environment dimming and ornament-anchored Liquid Glass transport bar.
  - `// TODO [VERIFY_SDK]: Confirm exact SwiftUI Liquid Glass modifier names (.glassEffect(_:in:), GlassEffectContainer) against Xcode 27 / OS 26–27 SwiftUI headers before implementation.`

### 3.3 Build C — Android & Android TV Native (Material 3 + Compose for TV)
- **Phone & Tablet (`app-mobile`):**
  - Material 3 (`androidx.compose.material3`) with custom `WerkColorScheme` mapped 1:1 from `tokens.json` v2 (dynamic Material You wallpaper tinting is **disabled by default** to preserve Braun Carbon/Chalk + Signal Orange identity, with an optional user toggle).
  - `NavigationSuiteScaffold` adapts seamlessly between bottom bar (phone), navigation rail (foldable/landscape), and permanent drawer (tablet).
  - Edge-to-edge system bars (`enableEdgeToEdge()`) with predictive back gestures.
- **Android TV / Google TV (`app-tv`):**
  - Strict **Jetpack Compose for TV** (`androidx.tv:tv-material:1.1.0`, `androidx.tv:tv-foundation:1.0.0`) — **zero** legacy Leanback or `AndroidView` wrappers for UI chrome.
  - `NavigationDrawer` (left rail expanding on focus) or top `TabRow` matching 10-foot safe overscan margins (`48dp` horizontal, `27dp` vertical).
  - Cards use `androidx.tv.material3.Card` / `CompactCard` with `CardDefaults.scale(focusedScale = 1.05f)` and a crisp `2.dp` `#f3f2ee` / `#e64415` focus border (`BorderStroke`).
  - Explicit `FocusRequester` + `focusRestorer()` on every horizontal row and EPG grid so D-pad Back always restores exact focus.
  - Playback controls built on `androidx.media3:media3-ui-compose` + `media3-ui-compose-material3` (`1.11.1`) styled with Werk tokens.
