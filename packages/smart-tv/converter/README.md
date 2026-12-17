# Audio converter (Samsung TVs)

A 2020 Samsung TV's own player can't decode DTS or TrueHD. This folder holds the on-TV service that converts that audio to AC-3, and the page code (`packages/web/src/lib/hosts/tizen/audio-convert.ts`) that drives it. `NOTICE.md` lists where each file comes from.

## How it runs

- `audio-service.js` is the Tizen service (`WerkTvClub.AudioService`, declared in `tizen/config.xml`). It listens on `127.0.0.1:2715` and answers only the TV's own page.
- The page starts the service through `wrt:service` or the TV's app control, then opens a session for a version's default audio track.
- The service rewrites the Matroska file, with AC-3 in place of the DTS or TrueHD blocks. AVPlay plays that file.
- A worker (`runtime/dts/worker.js`) decodes the source and encodes AC-3 for each generation the service starts.

If the service doesn't answer, nothing here runs, and DTS and TrueHD versions keep their current treatment.

## Build

- `node converter/bundle.mjs` regenerates `runtime/audio-transcode.cjs` from `src/`. It takes esbuild from the pnpm store, so the lockfile doesn't change.
- `node scripts/build.mjs tizen` (and `--legacy`) in `packages/smart-tv` stages the service into `services/tizen/` and `services/plugin-ca.pem` in the package.

## Checked by hand

- With the packaged files on a Mac, the service answers `/ping`, creates a session for a 40 s DTS 768 kb/s stereo file, and the worker finishes with `ret 0`. The output is AC-3 at 224 kb/s, decodes cleanly under `ffmpeg -xerror`, and matches the source's levels.
- The page client, run against that service and the packaged `worker.js`, converts the same file with no failures, and `prepare` works.
- Not checked: AVPlay opening the rewritten file, seeks on a TV, and the service starting on a TV. The `wrt:service` bridge is the open question (see the B0 smoke test).
