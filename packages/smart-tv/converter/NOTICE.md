# Notices for the audio converter

The converter in this folder comes from [NuvioMedia/NuvioTVSmart](https://github.com/NuvioMedia/NuvioTVSmart), commit `0c3b97b480928dcb4e867b6382e422bed35ee56e`, licensed GPL-3.0 (full text in `licenses/NuvioTVSmart-GPL-3.0.txt`). The files keep those terms. The decoder in `dts/` is FFmpeg 5.1.4 with the ffmpeg.wasm bindings (LGPL-2.1 or later, MIT), built by Nuvio. Its licence texts are in `dts/`, and `dts/README.md` pins the upstream sources.

## Taken unchanged from Nuvio

- `src/audioTranscodeMatroska.js`, `src/audioTranscodeClock.js`, `src/audioTranscodeUnits.js`, `src/bitmapSubtitles.js` (from `services/webos/src/`)
- `runtime/node-runtime-compat.cjs` (from `services/tizen/runtime/`)
- `plugin-ca.pem` (from `services/plugin-ca.pem`)
- `dts/worker.js`, `dts/ffmpeg-core.js`, `dts/ffmpeg-core.wasm`, `dts/README.md`, `dts/COPYING.LGPLv2.1`, `dts/ffmpeg-wasm.LICENSE` (from `services/webos/runtime/dts/`)

## Changed

- `src/audioTranscode.js`: `Array#includes` becomes `indexOf`. Tizen 5.0 and 5.5 run Node 4.4.3, which has no `Array#includes`.
- `src/audioTranscodeSource.js`, `ac3RateFor`: a frame must leave 2 bytes spare in its block, for the Void element the writer needs. Nuvio's rule allowed a frame that filled the block exactly, which then failed with `slot-overflow` on 768 kb/s DTS cores (1031-byte blocks). Those now take 224 kb/s, as Nuvio's README states.
- `audio-service.js`: Werk's own loopback service entry, with the routes and loopback guard of Nuvio's Tizen host. The subtitle routes are left out. Written in ES5 for Node 4.
- `runtime/audio-transcode.cjs`: generated from `src/audioTranscode.js` by `bundle.mjs` (esbuild, ES2015 target, with default arguments, destructuring and rest parameters lowered as Nuvio's packager does). Regenerate it after any change to `src/`.
- `bundle.mjs` and `package.json`: Werk's own.

Werk is AGPL-3.0. The GPL-3.0 files above are included under their own terms.
