# SDK_VERIFIED — Stage 0 results (2026-12-17)

Toolchains: Xcode 27.3 (27C47), Swift 6.4.4, OpenJDK 21.0.13, Node 26.15.1, pnpm 11.28.13, rustc 1.100.1, Android SDK `platforms/android-37.2`, NDK 30.0.16248370.
Verified against local SDK `.swiftinterface` files / `android.jar` and upstream `Package.swift`. No unresolved blockers.

| # | Item | Verified symbol / result |
|---|------|--------------------------|
| 1 | Liquid Glass | `View.glassEffect(_ glass: Glass = .regular, in shape: some Shape = DefaultGlassEffectShape())`, `struct Glass`, `struct GlassEffectContainer<Content: View>` (SwiftUICore interface). |
| 2 | AetherEngine traits | `AetherEngine 7.83.1`, swift-tools 6.1. Traits: `TrueHDObjectAudio`, `DTSXObjectAudio`, `DualLayerDolbyVision`, `DolbyVisionFelCurves`, `DolbyVisionStillReshaping`; default `[]`. Enable via `.package(url:..., traits: [...])`. Needed for DV P7 FEL: `DualLayerDolbyVision`. |
| 3 | App Intents 27 | `AssistantIntent` / `AssistantEntity` protocols and `AssistantSchemas` exist. View annotations: `View.appEntityIdentifier(_ identifier: EntityIdentifier?)` and `View.appEntityUIElements(_:)` (`_AppIntents_SwiftUI`). `@AppEntity(...)` / `@AppIntent(...)` schema macros take traits (`#externalMacro`). |
| 4 | Foundation Models 27 | Present in iOS, tvOS, macOS, visionOS SDKs. `protocol LanguageModel`, `DynamicProfile`, `DynamicProfileBuilder`, `LanguageModelSession.AnyDynamicProfile`. tvOS 27.0 available; some members `@available(tvOS, unavailable)`, gate per member. |
| 5 | macOS 27.3 Live Activities | `ActivityConfiguration<Attributes>` is `@available(iOS 16.1, macOS 27.3, *)` with init `(for:content:dynamicIsland:)`. No separate menu-bar modifier exists; `Activity.request(attributes:contentState:...)` is unavailable on macOS, use `request(attributes:content:pushType:)`. |
| 6 | Android 17 | `android.app.appfunctions.AppFunctionManager` and `AppFunctionService` are in API 37.2. Jetpack `androidx.appfunctions:appfunctions:1.0.0` (stable) provides `@AppFunction`, `AppFunctionName`, `SuspendingAppFunction`; compiler artifact `appfunctions-compiler:1.0.0`. `Notification.ProgressStyle` (+ `Segment`, `Point`) and `Notification.Builder.setRequestPromotedOngoing(boolean)` / `FLAG_PROMOTED_ONGOING` exist in API 37.2. OEM behaviour on API 36 still needs on-device checks in Stage 2. |
