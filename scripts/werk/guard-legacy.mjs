// Static guards for the legacy (Chromium 69) build, run by check.sh after
// the builds. A 2020 TV cannot be in CI, so anything it cannot parse must
// fail here instead: selectors left in the CSS, and post-Chrome-69 APIs used
// in source with no shim or polyfill behind them.
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const root = new URL('../..', import.meta.url).pathname;
const legacyDir = join(root, 'packages/web/dist-legacy');
const srcDir = join(root, 'packages/web/src');

const failures = [];
const warnings = [];

function files(dir, ext) {
  const out = [];
  for (const name of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, name.name);
    if (name.isDirectory()) out.push(...files(path, ext));
    else if (name.name.endsWith(ext)) out.push(path);
  }
  return out;
}

function read(path) {
  return readFileSync(path, 'utf8');
}

// Unescaped pseudo-classes Chromium 69 cannot parse. Escaped class names
// (`\:focus-visible\]`) carry a backslash before the colon and are allowed.
const badPseudo = /(?<!\\):focus-visible|(?<!\\):has\(|(?<!\\):is\(/;
for (const css of files(join(legacyDir, 'static/css'), '.css')) {
  const text = read(css);
  const found = text.match(badPseudo);
  if (found) failures.push(`${css}: leftover ${found[0]} in legacy CSS`);
  if (/overflow\s*:\s*clip/.test(text))
    failures.push(`${css}: overflow: clip left in legacy CSS`);
  for (const fn of ['min', 'max', 'clamp']) {
    // Not `minmax(`: a maths function starts a fresh name.
    const count = (text.match(new RegExp(`(?<![\\w-])${fn}\\(`,'g')) ?? [])
      .length;
    if (count)
      warnings.push(
        `${css}: ${count} leftover ${fn}( in legacy CSS (declaration dropped on the TV)`
      );
  }
}

// APIs past Chrome 69 with no shim above them. `.at(` and
// `Intl.RelativeTimeFormat` are allowed: the legacy polyfill covers the
// first and compat.js shims the second. Test files never ship.
const banned = [
  'structuredClone',
  'Object.hasOwn',
  'AbortSignal.any',
  'findLastIndex',
  '.findLast(',
  '.toSorted(',
  '.toReversed(',
  '.toSpliced(',
];
for (const file of files(srcDir, '.ts').concat(files(srcDir, '.tsx'))) {
  if (file.endsWith('.test.ts') || file.endsWith('.test.tsx')) continue;
  const text = read(file);
  for (const api of banned)
    if (text.includes(api))
      failures.push(`${file}: ${api} has no legacy shim or polyfill`);
}

// compat.js is served untransformed, so its syntax must stay ES2017:
// no optional chaining, nullish coalescing, logical assignment, dynamic
// import or modules.
const compat = read(join(root, 'packages/web/compat/compat.js'));
for (const token of ['?.', '??', '||=', '&&=', '??=', 'import(', 'export '])
  if (compat.includes(token))
    failures.push(`compat.js: ${token} is past ES2017 and ships untransformed`);

for (const warning of warnings) console.warn(`guard-legacy: ${warning}`);
if (failures.length) {
  for (const failure of failures) console.error(`guard-legacy: ${failure}`);
  process.exit(1);
}
console.log('guard-legacy: ok');
