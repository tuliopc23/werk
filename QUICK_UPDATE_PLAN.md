# Quick Dependency Update Plan - AIOStreams

## Core Principle: Update from foundation UP, verify EACH step

## Dependency Tree (bottom to top):
```
core (native modules + foundation)
    → ui (React components, Tailwind)
    → frontend (React SPA, uses core+ui)
    → server (Express, uses core+fsmux)
    → web (Jellyfin web app, uses core+ui)
        → smart-tv (builds from web)
        → android (WebView of web)
        → desktop (WebView of web)
        → webos/tizen (thin build wrappers)
```

## Update Order (execute sequentially, verify after each)

### 1. @aiostreams/ui — LOWEST RISK
```bash
pnpm -F ui update
# Safe: radix deps, tailwind-merge, clsx, colord, embla-carousel
# NOT safe without thought: date-fns ^4 (breaking changes from v3)
pnpm -F ui typecheck
```

### 2. @aiostreams/core — MEDIUM RISK (native modules!)
```bash
pnpm -F core update --no-dev  # excludes dev deps only
# CRITICAL: These NATIVE modules MUST NOT be major-updated without rebuild:
#   bcrypt @6.0.0, better-sqlite3 @13.2.0, pg @8.23.1, redis @6.4.0
# Only patch within major series! NO ^6 → ^7 etc.
pnpm -F core typecheck
# If you MUST update native modules:
#   - Use same Node.js version that originally compiled them
#   - Run `pnpm exec npm rebuild` after version change
#   - Or pin and stay within minor versions
```

### 3. @aiostreams/frontend — MEDIUM RISK
```bash
pnpm -F frontend update
# Safe within v19: react ^19.3.1 stays v19 (v20 is RC, breaking)
# Safe: tanstack deps (react-query ^5.108, react-router ^1.171)
# NOT safe: tailwindcss ^3 → ^4 (complete API rewrite, separate migration)
# NOT safe: motion ^15 → ^16 (animate API changes)
pnpm -F frontend typecheck
pnpm -F frontend build
```

### 4. @aiostreams/server — MEDIUM RISK
```bash
pnpm -F server update
# express ^5.3.0 is major but stable within v5
# ws ^8.23.2 fine
pnpm -F server typecheck
pnpm -F server build
```

### 5. @aiostreams/web — MEDIUM-HIGH RISK (Jellyfin SDK)
```bash
pnpm -F web update
# CRITICAL: @jellyfin/sdk @1.0.2 must match your Jellyfin server version
# Lingui ^6.13.0 i18n framework - generally safe within v6
# tailwindcss ^3.4.19 stays ^3 (^4 is separate migration)
pnpm -F web typecheck
pnpm -F web build
```

### 6. Platform Packages (after web is verified)
```bash
# Smart TV - rebuild from updated web
pnpm -F smart-tv build

# Android - rebuild APK from updated web
# (outside pnpm - see android/README)

# Desktop - rebuild from updated web
# (outside pnpm - see desktop/README)

# webos/tizen - minimal, just rebuild
pnpm -F webos build
pnpm -F tizen build
```

## Platform Update Checklist (after web build passes)

| Platform | What to Verify | Command |
|----------|---------------|---------|
| **Smart TV** | LG WebOS IPK builds from new web dist | `pnpm -F smart-tv build:webos` |
| **Tizen** | Samsung Tizen .wgt builds from new web dist | `pnpm -F tizen build` |
| **webOS** | LG webOS build from new web dist | `pnpm -F webos build` |
| **Desktop** | Transparent WebView shows updated UI | Rebuild and run |
| **Android** | WebView renders updated UI correctly | Rebuild and test |

## Rollback
- `git checkout -- packages/` restores lockfile state
- `pnpm install` reinstalls from lockfile
- Each platform package is independent; failure in one doesn't cascade

## Critical Warnings

1. **DO NOT update native modules** (bcrypt, better-sqlite3, pg, redis) beyond patch within major
2. **DO NOT update tailwindcss** from ^3 to ^4 — it's a full config migration, not an update
3. **DO NOT update react** beyond ^19.x while v20 is in RC — breaking changes guaranteed
4. **@jellyfin/sdk** version MUST match your Jellyfin server version or streams fail

## Fast Verification After Each Step
```bash
# Typecheck the package you just updated
pnpm -F <package> typecheck

# Build it
pnpm -F <package> build

# Check deps didn't break
pnpm ls | grep -E "broken|error"
```