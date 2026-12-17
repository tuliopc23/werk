// Bundles the vendored transcoder into the one file a Tizen service loads.
// Run it after changing anything in src/, then commit runtime/:
//   node converter/bundle.mjs
// esbuild is taken from the workspace's pnpm store, so no lockfile change is
// needed. Tizen 5.0 and 5.5 run this on Node 4.4.3, so the output is lowered
// to ES2015 and default arguments, destructuring and rest parameters are
// rewritten as well (esbuild keeps them otherwise).
import { existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = fileURLToPath(new URL('.', import.meta.url));
const repo = join(here, '..', '..', '..');
const store = join(repo, 'node_modules', '.pnpm');
const version = existsSync(store)
  ? readdirSync(store).find((name) => /^esbuild@\d/.test(name))
  : undefined;
if (!version) {
  console.error(
    'esbuild is not in node_modules/.pnpm; run pnpm install first.'
  );
  process.exit(1);
}
const { build } = await import(
  pathToFileURL(
    join(store, version, 'node_modules', 'esbuild', 'lib', 'main.js')
  ).href
);

await build({
  entryPoints: [join(here, 'src', 'audioTranscode.js')],
  outfile: join(here, 'runtime', 'audio-transcode.cjs'),
  bundle: true,
  platform: 'node',
  format: 'cjs',
  target: 'es2015',
  supported: {
    'default-argument': false,
    destructuring: false,
    'rest-argument': false,
  },
  banner: { js: '"use strict";' },
  logLevel: 'warning',
});
console.log(`Wrote runtime/audio-transcode.cjs (${version}).`);
