# AIOStreams Dependency Update Plan

## Overview
Strategy to update dependencies across all platforms (web, mac/desktop, android, smart-tv, tizen, webos) while maintaining build compatibility and avoiding breakage.

## Dependency Hierarchy & Update Order

### Phase 1: Low-Risk Foundation (Start Here)
**Target: `@aiostreams/ui` package**
- **Why first**: UI kit has no native modules, peer deps only
- **Safe updates**: `@radix-ui/*` components, `tailwind-merge`, `clsx`, `colord`
- **Risk**: Low - purely React components and Tailwind utilities
- **Command**: `pnpm -F ui update`
- **Verify**: `pnpm -F ui typecheck`

**Dependencies to update safely:**
- `@radix-ui/react-*` → latest 1.x within v1 series
- `tailwind-merge` → latest ~3.x (currently ~3.7.3)
- `tailwindcss-animate` → latest ~1.x (currently ~1.0.7)
- `class-variance-authority` → latest
- `clsx` → latest
- `date-fns` ^4.x → careful, v4 has breaking changes from v3

### Phase 2: Core Engine
**Target: `@aiostreams/core` package**
- **Why second**: Foundation for all other packages, but has native modules
- **Critical native deps**: `better-sqlite3`, `pg`, `bcrypt`, `redis` — **DO NOT update without rebuild plan**
- **Safe updates**: `zod` ^4.x (within v4), `p-limit`, `fuzzball`, `expr-eval-fork`, `openid-client`
- **Risk**: Medium - native modules require native rebuilds
- **Command**: `pnpm -F core update --no-dev`
- **Verify**: Build core, then test dependent packages

**Critical native module handling:**
```
DO NOT update these without:
1. Node.js version matching the native module's compiled version
2. Rebuild strategy (node-gyp or prebuilt binaries)
3. Test on target platforms (macOS for desktop, Linux for android)

If you must update native modules:
- Use `npx npm rebuild` after version change
- Or pin to versions with prebuilt binaries for your platform
- Consider `better-sqlite3` ^10.x vs ^13.x — major version jumps break ABI
```

### Phase 3: Server & Shared Deps
**Target: `@aiostreams/server` package**
- **Depends on**: core, `@aiostreams/fsmux`, `@aiostreams/fsmux-fuse`, `@aiostreams/seanime-extensions`
- **Safe updates**: `express` ^5.x (major but stable), `express-rate-limit`, `multer`, `ws`
- **Risk**: Medium - Express v5 has API changes from v4
- **Command**: `pnpm -F server update`

### Phase 4: Frontend Application
**Target: `@aiostreams/frontend` package**
- **Depends on**: core, ui
- **Major version risks**:
  - `react` ^19.3.1 → v19 is current; v20 is RC, stick with v19 for now
  - `tailwindcss` ^3.4.19 → ^4 has completely different config; plan separate migration
  - `motion` ^15.0.3 → within v15 safe, v16 changes animate API
- **Safe updates**: `@tanstack/*` packages (react-query ^5.108.x, react-router ^1.171.x)
- **Command**: `pnpm -F frontend update`

### Phase 5: Web App (Jellyfin Integration)
**Target: `@aiostreams/web` package**
- **Depends on**: core, ui, `@jellyfin/sdk` ^1.0.2, lingui packages
- **Critical**: `@jellyfin/sdk` version must match your Jellymin server version
- **Lingui** ^6.13.0 → i18n framework, updates are generally safe within v6
- **Risk**: Medium - Jellyfin SDK compatibility is platform-specific
- **Command**: `pnpm -F web update`

### Phase 6: Platform-Specific Updates

**Smart TV (`@aiostreams/smart-tv`)**
- Only has dev deps: `@webos-tools/cli`, `fflate`
- No runtime deps to update
- Build commands reference `@aiostreams/web` build output

**Tizen (`@aiostreams/tizen`)**
- Minimal deps, mostly build scripts
- No package.json runtime deps to update

**webOS (`@aiostreams/webos`)**
- Minimal deps, only build script
- No runtime deps to update

**Desktop (Cargo workspace - outside pnpm)**
- Serves web standalone build
- No Node.js deps to update directly
- Ensure web build is compatible first

**Android (Gradle project - outside pnpm)**
- Serves web standalone build in WebView
- No Node.js deps to update directly  
- Ensure web build is compatible first

## Update Execution Plan

```bash
# Step 0: Current state snapshot
pnpm ls --depth=0 > before-update.txt

# Step 1: Update UI kit (lowest risk)
pnpm -F ui update
pnpm -F ui typecheck

# Step 2: Update core (foundation, handle native with care)
pnpm -F core update --no-dev  # excludes dev deps
# For native modules, consider:
# - better-sqlite3: only patch within ^13.x series
# - pg: only patch within ^8.x series  
# - bcrypt: only patch within ^6.x series
# - redis: only patch within ^6.x series
pnpm -F core typecheck

# Step 3: Update server
pnpm -F server update

# Step 4: Update frontend
pnpm -F frontend update

# Step 5: Update web app
pnpm -F web update

# Step 6: Verify all platforms build
pnpm -F frontend typecheck
pnpm -F server typecheck  
pnpm -F web typecheck

# Step 7: Test builds
pnpm -F frontend build
pnpm -F server build
pnpm -F web build

# Step 8: Platform-specific builds
# Smart TV build references web output - verify it still works
# Desktop serves web standalone - verify compatibility
# Android WebView serves web standalone - verify compatibility
```

## Compatibility Matrix

| Package | Safe Update Range | Breakage Risk | Platform Impact |
|---------|------------------|---------------|-----------------|
| `@aiostreams/ui` deps | patch within major | Low | All platforms |
| `@aiostreams/core` (non-native) | patch within major | Medium | All platforms |
| `@aiostreams/core` native | patch only, no major | High | Server, web |
| `@aiostreams/frontend` react | ^19.x only (no v20) | Medium | Web, smart-tv, android |
| `@aiostreams/frontend` tailwindcss | ^3 → ^4 is migration | High | Web only |
| `@aiostreams/web` @jellyfin/sdk | match Jellyfin server | High | Web, smart-tv |
| `@aiostreams/ui` peer deps | match frontend deps | Medium | frontend, web |

## Platform-Specific Considerations

### Web (SPA)
- Most flexibility for updates
- rsbuild handles module resolution
- Test with `pnpm -F web build`

### Desktop (Windows/Linux/macOS)
- WebView2/GTK/WKWebView embeds the web build
- **Update order**: core → ui → frontend → web → then rebuild desktop app
- Ensure web build output path hasn't changed

### Smart TV (webos/tizen)
- Packages build from `@aiostreams/web` standalone output
- **Update order**: Update web first, then rebuild smart-tv packages
- `@webos-tools/cli` in smart-tv dev deps may need update for new WebOS versions

### Android
- WebView serves standalone web build
- **Update order**: Same as desktop - update web, then rebuild android app
- Android Gradle may need version bump for new compile JDK

## Rollback Strategy

1. **Before any update**: `git status` and commit
2. **After each package update**: `pnpm ls <pkg>` to verify version tree
3. **If breakage occurs**: `pnpm install` restores lockfile state
4. **Platform rollback**: Each platform package is independent; update one at a time

## Warning Signs to Stop

- `Cannot find module` errors after update
- Native module load failures (`dlopen` errors for better-sqlite3/pg/bcrypt)
- Tailwind CSS config invalid errors
- React component type errors (JSX doesn't type-check)
- `@jellyfin/sdk` compatibility warnings

## Recommended Starting Point

Run first:
```bash
pnpm -F ui update          # UI kit - safest start
pnpm -F ui typecheck

pnpm -F core update --no-dev  # core engine (no dev deps)
# Manually review native module versions before proceeding
```

Then proceed progressively. The key insight: **update from foundation upward** (core → ui → frontend → web → platforms), verifying each step before moving to the next.

---
*Plan generated for AIOStreams v2.39.2, Node >=24, pnpm >=11*