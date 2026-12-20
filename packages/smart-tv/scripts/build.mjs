// The manifests carry no version; package.json's is written in.
import { spawnSync } from 'node:child_process';
import {
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { zipSync } from 'fflate';

const root = fileURLToPath(new URL('..', import.meta.url));
const platform = process.argv[2];
// `--legacy` packages the build for 2020 TVs (webOS 5, Tizen 5.5).
const legacy = process.argv.includes('--legacy');
const web = legacy ? '../web/dist-legacy' : '../web/dist-standalone';
const { version } = JSON.parse(
  readFileSync(join(root, 'package.json'), 'utf8')
);
const out = join(root, 'out');

function run(command, args, options = {}) {
  const { status, error } = spawnSync(command, args, {
    cwd: root,
    stdio: 'inherit',
    ...options,
  });
  if (error) throw error;
  if (status !== 0) process.exit(status ?? 1);
}

// The TVs' players still take their subtitles from the page's libass, except
// the legacy build: Chromium 69 cannot run its wasm, so it is left out and
// styled subtitles fall back to plain text there.
if (process.argv.includes('--web'))
  run(
    'pnpm',
    ['-F', '@aiostreams/web', legacy ? 'build:legacy' : 'build:standalone'],
    {
      env: {
        ...process.env,
        LEAVE_OUT: legacy ? 'webgpu-player,wasm' : 'webgpu-player',
      },
      shell: process.platform === 'win32',
    }
  );

// `tags` are script elements to put in the head, before the page's own.
function stageApp(manifest, withVersion, tags = []) {
  const stage = join(out, platform);
  rmSync(stage, { recursive: true, force: true });
  cpSync(join(root, web), stage, {
    recursive: true,
    // TVs never play through WebGPU. Both draw ASS subtitles with libass, so
    // that stays, except on legacy where Chromium 69 cannot run it.
    filter: (path) =>
      !path.endsWith('webgpu-player') &&
      !(legacy && path.split(sep).includes('wasm')),
  });
  cpSync(join(root, platform), stage, { recursive: true });
  cpSync(join(root, 'boot.js'), join(stage, 'boot.js'));
  const file = join(stage, manifest);
  writeFileSync(file, withVersion(readFileSync(file, 'utf8')));
  const index = join(stage, 'index.html');
  const head = ['<script src="boot.js"></script>', ...tags].join('');
  writeFileSync(
    index,
    readFileSync(index, 'utf8').replace('<head>', `<head>${head}`)
  );
  return stage;
}

// The on-TV audio service that converts DTS and TrueHD (see converter/). The
// page starts it through the TV's wrt:service module, and that module is
// imported inline: a module script loaded from file:// is blocked.
function stageConverter(stage) {
  const converter = join(root, 'converter');
  const tizen = join(stage, 'services', 'tizen');
  mkdirSync(tizen, { recursive: true });
  cpSync(join(converter, 'audio-service.js'), join(tizen, 'audio-service.js'));
  cpSync(join(converter, 'runtime'), join(tizen, 'runtime'), {
    recursive: true,
  });
  cpSync(join(converter, 'dts'), join(tizen, 'runtime', 'dts'), {
    recursive: true,
  });
  // Node 4's TLS needs this CA bundle to reach the sources (see converter/NOTICE.md).
  cpSync(
    join(converter, 'plugin-ca.pem'),
    join(stage, 'services', 'plugin-ca.pem')
  );
}

function sign(stage, profile, legacy) {
  // The CLI resolves relative paths against its own folder. On Windows it is a
  // batch file, so it runs in a shell, which needs the paths quoted.
  const shell = process.platform === 'win32';
  const path = (p) => (shell ? `"${p}"` : p);
  const outdir = legacy ? join(out, 'tizen-legacy-pkg') : out;
  if (legacy) mkdirSync(outdir, { recursive: true });
  const args = ['package', '-t', 'wgt', '-s', profile, '-o', path(outdir)];
  run('tizen', [...args, '--', path(stage)], { shell });
  if (legacy) {
    const built = join(outdir, 'Werk.wgt');
    if (existsSync(built)) cpSync(built, join(out, 'Werk-legacy.wgt'));
  }
}

// Installers sign it for each TV with that TV's own certificate.
function writeUnsigned(stage, file) {
  const files = {};
  for (const name of readdirSync(stage, { recursive: true })) {
    const path = join(stage, name);
    if (statSync(path).isFile())
      files[name.split(sep).join('/')] = readFileSync(path);
  }
  writeFileSync(file, zipSync(files));
}

if (platform === 'webos') {
  const stage = stageApp('appinfo.json', (text) => {
    const { id, ...rest } = JSON.parse(text);
    return JSON.stringify({ id, version, ...rest }, null, 2);
  });
  const cli = dirname(
    createRequire(import.meta.url).resolve('@webos-tools/cli/package.json')
  );
  // A legacy package is kept apart, as both carry the same app ID and version.
  const outdir = legacy ? join(out, 'legacy') : out;
  run(process.execPath, [
    join(cli, 'bin/ares-package.js'),
    stage,
    join(root, 'webos-service'),
    '--outdir',
    outdir,
    '--no-minify',
  ]);
} else if (platform === 'tizen') {
  const stage = stageApp(
    'config.xml',
    (text) => text.replace('<widget ', `<widget version="${version}" `),
    [
      '<script src="$WEBAPIS/webapis/webapis.js"></script>',
      '<script type="module">import * as service from "wrt:service"; window.__werkWrtService = service;</script>',
    ]
  );
  stageConverter(stage);
  const profile = process.env.TIZEN_PROFILE;
  if (profile) sign(stage, profile, legacy);
  else writeUnsigned(stage, join(out, legacy ? 'Werk-legacy.wgt' : 'Werk.wgt'));
} else {
  console.error('Usage: node scripts/build.mjs <webos|tizen>');
  process.exit(1);
}
