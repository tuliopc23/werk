# Werk

Werk is our fork of [AIOStreams](https://github.com/Viren070/AIOStreams). The
stream engine and the server come from upstream; the app you use (packages/web,
the TV, Android and desktop shells, and the Cloudflare host) is ours.

Nothing here runs on GitHub Actions. Every check, build, deploy and release is
run on your machine with the scripts in `scripts/werk/`. They need Node 24 and
pnpm; each prints what else it needs.

## Branches

- `werk`: what is live on Cloudflare. Merge into it only when you mean to ship.
- `werk-polish` (or any other branch): work in progress. Pushing it deploys
  nothing.

The old workflow `.github/workflows/werk-deploy.yml` still deploys the web app
when `werk` is pushed, if Actions is switched on for the repository. With
Actions off, `scripts/werk/deploy-web.sh` is the only way it goes live.

## Merging upstream

```sh
git remote add upstream https://github.com/Viren070/AIOStreams.git   # once
git fetch upstream
git checkout werk-polish
git merge upstream/main
scripts/werk/check.sh
```

Conflicts usually land in the places we renamed or restyled:

- `packages/android` (package `club.werk.app`, library `werk_upscaler`)
- `packages/desktop` (app name Werk, Linux ID `club.werk.desktop`)
- `packages/smart-tv` (app IDs and `Werk.wgt`)
- `packages/web/src/styles/werk/` and components that carry `data-ui` hooks

Keep our side for names, icons and styles, and upstream's side for engine,
player and server code. Then run `pnpm -F @aiostreams/web i18n:extract` if new
messages came in, and `scripts/werk/check.sh`.

## Checks

```sh
scripts/werk/check.sh
```

Lint, types and tests for the web app, both builds (`dist-standalone` for
phones, desktop, Android TV and current TVs; `dist-legacy` for 2020 TVs), and a
check that no `oklch()` or `color-mix()` reached the CSS, which 2020 TVs can't
read. `pnpm test` at the root runs every package's tests.

## Building each device

Everything lands in `out/werk-release/`.

| Device | Command | Output |
| --- | --- | --- |
| LG and Samsung TVs | `scripts/werk/build-tv.sh` | `werk-webos-VER.ipk`, `werk-webos-legacy-VER.ipk`, `werk-tizen-VER.wgt`, `werk-tizen-legacy-VER.wgt` |
| Android phones and TV | `scripts/werk/build-android.sh VER` | `werk-android-<cpu>.apk` for arm64-v8a, armeabi-v7a and x86_64, plus `update.json` |
| Mac | `scripts/werk/build-mac.sh VER` (on the Mac) | `werk-desktop-macos-<arm64 or x86_64>.zip` |

Notes:

- TV version comes from `packages/smart-tv/package.json`.
- Tizen: set `TIZEN_PROFILE` to your Tizen Studio certificate profile to sign
  the `.wgt`. Without it the package is unsigned and the TV's installer (for
  example Tizen Brew or Studio) signs it for that TV.
- LG: install with `ares-install` from `@webos-tools/cli`, in Developer Mode.
- Android: needs JDK 21, the Android SDK and NDK (versions in
  `packages/android/gradle/libs.versions.toml`), Rust with `cargo-ndk` and
  `cargo-about`, and the release key in `ANDROID_KEYSTORE`,
  `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` and `ANDROID_KEY_PASSWORD`.
  Keep using the same key, or installed copies won't update.
- Mac: needs Rust and Xcode's command line tools. The app is signed ad hoc, so
  the first launch needs right-click > Open. It is built for the Mac's own CPU.
- iPhone and iPad use the web app from Safari (Share > Add to Home Screen).
- Windows and Linux desktop builds, and the desktop auto-update feed, are not
  scripted yet; the steps are in `.github/workflows/desktop-build.yml`.

## Putting it out

Web app (Cloudflare Worker `werk-web`, config in `wrangler.werk.jsonc`):

```sh
pnpm dlx wrangler@4 login     # once
scripts/werk/deploy-web.sh    # runs the checks, then asks before deploying
```

Installers to a GitHub release on `tuliopc23/werk`:

```sh
gh auth login                       # once
scripts/werk/release.sh v0.17.0     # everything in out/werk-release
scripts/werk/release.sh v0.17.0 out/werk-release/werk-tizen-0.17.0.wgt
```

It lists the files and asks before uploading. A new release is made as a
draft; publish it on GitHub when it looks right. Files with the same name are
replaced.

## Settings on your AIOStreams instance

These are server settings on the public instance you sign in to, set in its
configuration page. They don't live in this repository, and upstream updates
don't change them.

1. **Preload Streams** (Preloading section): Enable on, First stream only on,
   Preload Selector left empty (it then uses `slice(streams, 0, 2)`). The top
   result starts warming up on your debrid service while you choose, so Play
   starts sooner.
2. **Addon Fetching Strategy** (Addons): Dynamic, with this exit condition:

   ```
   count(cached(resolution(totalStreams, '2160p', '1080p'))) > 0 or totalTimeTaken > 4000
   ```

   Results come back as soon as one cached 1080p or 4K version is found, or
   after 4 seconds, instead of waiting for the slowest addon. If you'd rather
   always see every addon, use Groups instead: fast, cached sources (your
   debrid addons) in group 1, everything else in group 2 with the condition
   `count(cached(totalStreams)) < 3`, Group Behaviour Parallel.
3. **Timeout (ms)** on each addon: 5000 for debrid and cached sources, 8000
   for scrapers and torrent indexers. The instance's default is 7000, and it
   allows between its `MIN_TIMEOUT` and `MAX_TIMEOUT` (1000 to 50000 unless
   the host changed them).
4. **Pre-cache Next Episode** (Preloading section): on, so the next episode is ready when the
   credits roll.

## Design

The Werk skin uses Akzidenz-Grotesk Pro and ABC Diatype, kept in
`packages/web/src/styles/werk/fonts-premium/`. `WERK_UI_RULES.md` at the root
has the type, colour and component rules.
