# Stage 1 — Apple 27 alignment research (2026-12-21)

Purpose: check the werk-apple Stage 1 app against the current Apple platform guidance (iOS 27, iPadOS 27, macOS 27.3, tvOS 27) and the Human Interface Guidelines, and list what the next pass must verify or build. This file records what was read, what the code does today, and what is still open. It changes no code. Matrix rows are in `STAGE1-ACCEPTANCE.md`; section numbers below refer to it.

Sources are marked **P** (Apple primary: developer.apple.com) or **S** (secondary: a third-party article). Anything resting only on an S source is unverified until its Apple page is read.

## 1. Platform and framework changes that touch Werk

| Item | Source | What it says | Werk today | Status |
|---|---|---|---|---|
| App Intents Testing framework | P: iOS 27 what's new | Validates an App Intents integration through real system pathways, without UI automation | A3 notes the framework exists; `testTheAppExportsItsIntentsToTheSystem` only checks that six intents are exported. No intent is run through the framework | Gap: run the six intents through it (A3) |
| View Annotations (`showsEntity`) | P: iOS 27 what's new | Maps views to entities so Siri can act on what is on screen | Used on title, match, player and live channel views (C4) | Adopted |
| Entity and intent schemas, Spotlight semantic index | P: iOS 27 what's new | Entity schemas feed the Spotlight semantic index; intent schemas need no phrases | `WerkTitleEntity`, channel, match and team entities, Spotlight (F2) | Adopted, device check open |
| Evaluations framework | P: iOS 27 what's new (WWDC26 298, 299, 335) | Checks AI features across dynamic conditions, beyond unit tests | Not used. The Assistant (Foundation Models) is tested with unit tests and a keyword fallback | Gap: run evaluations on the query compiler and the recap (F7, C4) |
| Foundation Models: multi-provider, multimodal, Dynamic Profiles | P: iOS 27 what's new | Any language model conforming to the protocol; images in prompts; OCR and barcode tools | Status-only use of Foundation Models plus the query compiler | Not required by spec; record as an option |
| Core AI | P: iOS 27 what's new | On-device model loading and specialisation | Not used | Not required by spec |
| NowPlaying framework (WWDC26 312) | P: iOS 27 what's new | Connects playback to Lock Screen, Control Center, Dynamic Island and CarPlay | No `MPNowPlayingInfoCenter` or `MPRemoteCommandCenter` in app code. Whether AetherEngine publishes Now Playing itself is unverified (its checkout is not in the local build cache) | Gap, or unverified if the engine already does it. Check first (C3, D) |
| SwiftUI document API (`ReadableDocument`, `WritableDocument`, `Document`) | P: SwiftUI reference | For `DocumentGroup` apps | Not used. Werk is not a document app (Deviation 8) | Correctly not adopted |
| `reorderable()` and `swipeActionsContainer()` | S (blog), P: what's new (reorder across lists and grids) | Drag reorder in lists and grids; swipe actions on any view | Adopted behind `#available`, with fallbacks (S5, F1) | Adopted |
| Lazy subviews and prefetch for smooth scrolling | P: iOS 27 what's new (WWDC26 321) | Lazily load subviews that prefetch content | Not checked against the Home rows, Guide or poster grids | Open: measure against G3 and G4 |
| `AsyncImage(request:)` and lazy state initialisation | S (blog) | Smaller image and state costs | Not used: posters use Nuke (J1) | Not required |
| Toolbar visibility priority, auto-minimise | S (blog), matrix J2 | Toolbar items collapse by priority | Used on Home and Settings behind availability checks (J2) | Adopted, device check open |
| Search as a tab, `TabRole.search` | P: HIG what's new (June 2026: "search as a tab" terminology) | Search tab terminology and behaviour | Adopted: `Tab(role: .search)` in `RootView` | Adopted. Check whether the prominent tab role (S, blog) fits the Search tab |
| Tab bar, sidebar, toolbar Liquid Glass | P: HIG what's new (June 2026: tab bars and sidebars updated) | Updated terminology, art and sidebar icon colours | Tab bar minimises on scroll; glass on controls (B2, J3) | Adopted. Sidebar icon colour guidance not yet checked |
| Scroll edge effects | P: HIG what's new (June 2026: scroll views updated) | Scroll edge effects under bars | `scrollEdgeEffect` not used anywhere (0 matches) | Gap: check the Home, Guide and Sports scroll views |
| Sheets: button placement | P: HIG what's new (March 2026) | Updated placement rules for sheet buttons | Not audited | Open: audit all sheets |
| Generative AI guidance | P: HIG what's new (June 2026) | Let people refine results and give feedback during generation | Recap and query compiler show no refine or feedback control | Gap: check against the Assistant surfaces |
| Siri, Snippets, App Shortcuts schemas | P: HIG what's new (June 2026) | Siri revised for Siri AI; new Snippets page; App Shortcuts adopt app schemas | App Shortcuts with phrases exist (F3); Snippets and schema adoption not checked | Open |

## 2. Human Interface Guidelines pages that bear on Werk

| Page | Date in HIG what's new | Guidance that matters here | Werk today | Status |
|---|---|---|---|---|
| Live Activities (P) | 13 Oct 2026: limited-width layouts; 16 Dec 2025: macOS | On Mac, "Active Live Activities automatically appear in the Menu bar of a paired Mac", and clicking one launches iPhone Mirroring. Compact and minimal presentations must fit a 28 pt circle. End a Live Activity when the event ends; the Mac menu bar keeps it up to four hours | The matrix (B10) says the macOS path is "enabled for macOS 27.3". The HIG describes a Mac menu-bar view that comes from a paired iPhone, not a Mac-native activity. The Mac claim needs checking before it is kept | Correct B10 and C4. Check the limited-width compact view and the end-of-match dismissal |
| Gestures (P) | 28 Oct 2026: macOS touch input | Mac touch is secondary to keyboard and pointer. Keep layouts the same with touch. Do not make touch the only way to reach a control. Show a menu on hover as a touch equivalent. Give more than one way to act. Indicate when a gesture is unavailable | `.onHover`, `.help` and `focusable` are not used (0 matches). Macs have 2 keyboard command sites. Swipe actions are the main gesture | Gap: a macOS pointer and keyboard audit (keyboard shortcuts, menu commands, hover affordances, tooltips) |
| Pointing devices (P) | 28 Oct 2026 | Hidden controls revealed on hover, plus touch equivalents on Mac and iPad | Not audited | Open with the gesture audit |
| Widgets (P) | 13 Oct 2026: Apple HomeView; watchOS specs | HomeView guidance for widgets | Four widgets (Up Next, Matchday, Quick Tune, On now) and two control widgets (Spoiler, Resume) exist (B11). Not seen on a Home Screen | Open: check HomeView |
| Designing for iPhone Duo (P) | 9 Sep 2026: new page; Layout updated | Device poses, dynamic layouts across two displays, toolbars and tab bars on the vertical axis | Not checked. An `iPhone Duo` simulator is installed on iOS 27.3 (`xcrun simctl list devices`), so it can be run here | Open: run the app on the iPhone Duo simulator in both poses and check the layouts |
| App icons (P) | Jun 2026: Liquid Glass refined; 28 Oct 2026: format options | Icon Composer 2 (beta, June 2026) builds layered icons for iPhone, iPad, Mac and Watch | `Werk-icon.icon` is built from Icon Composer. Icon Composer 2 and the format options are not checked | Open: check the icon against the current format options |
| SF Symbols 8 (P: release page; S: counts) | 8 Jun 2026 (beta); S: more than 7 000 symbols | New symbols, plus variable colour and animation | 36 distinct symbol names in `systemImage` and `systemName` uses in the app's own Swift sources (dependency checkouts excluded) | Open: check every symbol name exists in the SF Symbols 8 set for each platform |
| Typography and Dynamic Type (P) | 16 Dec 2025: emphasised weights | Dynamic Type styles per platform | No `dynamicTypeSize` use. The `WerkFont` roles are read from tokens; whether they scale with Dynamic Type is unverified | Open: check the `WerkFont` roles scale |
| Color (P) | 16 Dec 2025: Liquid Glass | Glass colour rules | Appearance-adaptive tokens (B2) | Adopted, contrast check open |
| Sheets (P) | Mar 2026: button placement | Button placement | Not audited | Open |
| Menus (P) | Jun 2026: menu item icons | Icons on menu items | Not audited | Open |

## 3. What this means for the matrix

- **B10 and C4 (Live Activity on Mac)**: the HIG route is a menu-bar view of a paired iPhone's activity. The app's macOS 27.3 path may not be the route the HIG documents. Do not mark it met until the behaviour is observed.
- **C3 and D (NowPlaying)**: add a row. Werk has no Now Playing integration in its own code.
- **A3 and C4 (App Intents Testing)**: the framework is the route Apple now documents for testing intents. Run the six intents through it.
- **F7 and C4 (Evaluations)**: the Evaluations framework is the route for the Assistant.
- **J2, B2 (scroll edge effects, Sheets, menus)**: add audit rows.
- **Hardware-only `[!]` labels** (C3 HDR, DV, Atmos and 1080i; C4 PermissionKit): the owner's rule is that only operator decisions are `[!]`. Hardware gaps become `[~]` with a route.

## 4. Open operator decisions (not for an agent to settle)

1. Store archive: the personal team cannot provision Declared Age Range or iCloud. Choose a team that supports both, or drop both from the store target (Deviation 7).
2. PermissionKit: accept not wiring it, or find a fit (Deviation 1).
3. Palette: the owner prefers oxblood and green over black and bone for surfaces. No hex values were given. Ask before choosing them.
4. The Mac app's name: rename to "werk macOS" only after the full criteria review, polish and test, and only once the app is ready. It must not be renamed earlier.

## 5. Skills and references for the next pass

- Skills: `apple-design`, `axiom-design`, `axiom-swiftui`, `axiom-integration` (App Intents, widgets, Live Activities, Siri), `axiom-testing`, `axiom-build`, `axiom-shipping`, `axiom-macos`, `axiom-performance`, `axiom-data`.
- Apple primary pages: `developer.apple.com/ios/whats-new/`, `developer.apple.com/design/whats-new/`, `developer.apple.com/design/human-interface-guidelines/` (Live Activities, Gestures, Pointing devices, Widgets, App icons, Typography, Sheets, Scroll views, Sidebars), `developer.apple.com/documentation/swiftui/readabledocument`, WWDC26 sessions 269, 271, 292, 295, 298, 299, 312, 321, 322.
- Secondary (verify before use): blakecrosley.com "What's New in SwiftUI for iOS 27"; 9to5mac and memeburn on SF Symbols 8 and Icon Composer 2 betas; macfolio on macOS 27.3.
