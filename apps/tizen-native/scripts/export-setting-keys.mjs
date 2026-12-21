#!/usr/bin/env node
/**
 * Writes crates/werk-core/tests/web-keys.json: every setting the web app
 * declares in packages/web/src/lib/settings/index.ts, with the key it is
 * stored under, where it lives (synced, device or local), its value type and
 * its default on a Samsung TV.
 *
 * The web's own module runs (Node strips its types), so nothing here is copied
 * by hand. A loader hook swaps its `./store` builders for recorders and the few
 * imports that need React or Lingui for stubs, the browser globals it reads are
 * those of a Tizen TV, and the exported `settings` tree is walked. Run it again
 * after the web's settings change, then `cargo test -p werk-core settings`.
 */
import fs from 'node:fs';
import { registerHooks } from 'node:module';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = fileURLToPath(import.meta.url);
const root = path.resolve(path.dirname(here), '..');
const web = path.resolve(root, '../../packages/web');
const out = path.join(root, 'crates/werk-core/tests/web-keys.json');

/* ---- The browser, as a Samsung TV's web view shows it. ---- */

globalThis.window = globalThis;
globalThis.location = { search: '', pathname: '/', href: 'http://tv/' };
globalThis.localStorage = {
  getItem: () => null,
  setItem() {},
  removeItem() {},
};
globalThis.document = {
  documentElement: { hasAttribute: (name) => name === 'data-tv' },
  addEventListener() {},
};
globalThis.matchMedia = () => ({ matches: false, addEventListener() {} });
// The shell bridge a TV's host installs; `tv` and `platform` steer some defaults.
globalThis.werkApp = { tv: true, platform: 'tizen' };
// The full build's art wash default; the legacy build's switches it off at read time.
globalThis.__LEGACY_TV__ = false;

/* ---- The recorders that stand in for `./store`. ---- */

const RECORDER = `
const defs = (globalThis.__werkSettings ??= []);
const text = (v) =>
  typeof v === 'boolean' || typeof v === 'number' || typeof v === 'string'
    ? String(v)
    : Array.isArray(v) && v.every((x) => typeof x === 'string')
      ? v.join(',')
      : JSON.stringify(v);

/** The least and most a validity check lets through, searched from a known good value. */
function bounds(valid, from) {
  const LIMIT = 1e12;
  const edge = (sign) => {
    let good = from;
    let step = 1;
    while (Math.abs(good + sign * step) <= LIMIT && valid(good + sign * step)) {
      good += sign * step;
      step *= 2;
    }
    if (Math.abs(good + sign * step) > LIMIT) return null;
    let bad = good + sign * step;
    while (Math.abs(bad - good) > 1) {
      const mid = Math.trunc((good + bad) / 2);
      if (valid(mid)) good = mid;
      else bad = mid;
    }
    return good;
  };
  return { min: edge(-1), max: edge(1) };
}

function make(kind, spec) {
  const setting = { kind, spec };
  defs.push(setting);
  return setting;
}

const spec = (key, type, def, extra = {}) => ({ key, type, default: def, ...extra });

export const synced = (key, parse) => {
  const d = parse(undefined);
  if (typeof d === 'boolean') return make('synced', spec(key, 'bool', text(d)));
  if (typeof d === 'number') return make('synced', spec(key, 'int', text(d)));
  if (Array.isArray(d) && d.every((x) => typeof x === 'string'))
    return make('synced', spec(key, 'list', d.join(',')));
  if (typeof d === 'string' || d === undefined)
    return make('synced', spec(key, 'text', d ?? ''));
  return make('synced', spec(key, 'json', ''));
};
export const syncedFlag = (key, fallback = false) =>
  make('synced', spec(key, 'bool', text(fallback)));
export const syncedChoice = (key, options, fallback) =>
  make(
    'synced',
    typeof fallback === 'number'
      ? spec(key, 'choice', text(fallback), { options: options.map(String) })
      : spec(key, 'enum', fallback, { options: [...options] })
  );
export const syncedColor = (key, fallback) =>
  make('synced', spec(key, 'color', fallback));
export const syncedNumber = (key, fallback, valid) =>
  make('synced', spec(key, 'int', text(fallback), bounds(valid, fallback)));
export const syncedList = (key, fallback) =>
  make('synced', spec(key, 'json', JSON.stringify(fallback)));
export const syncedText = (key) => make('synced', spec(key, 'text', ''));

export const device = (key, fallback, valid) => {
  const d = typeof fallback === 'function' ? fallback() : fallback;
  if (typeof d === 'boolean') return make('device', spec(key, 'bool', text(d)));
  if (typeof d === 'string')
    return make(
      'device',
      Array.isArray(valid)
        ? spec(key, 'enum', d, { options: [...valid] })
        : spec(key, 'text', d)
    );
  if (Array.isArray(valid))
    return make('device', spec(key, 'choice', text(d), { options: valid.map(String) }));
  return make(
    'device',
    spec(key, 'int', text(d), valid ? bounds(valid, d) : {})
  );
};
export const local = (setting) => {
  setting.kind = 'local';
  return setting;
};
export const deviceLists = (key) => make('local', spec(key, 'json', '{}'));

export const group = (members) => ({ group: true, members });
export const record = (keys, make) =>
  Object.fromEntries(keys.map((key) => [key, make(key)]));

export const SettingsLayer = null;
export const onSettingsChange = () => () => {};
export const signedIn = () => false;
export const syncPreferences = () => () => {};
export const useLayer = () => null;
export const useSetting = () => [];
export const useSettingsLayer = () => null;
`;

const RECORDER_URL = 'werk-settings-recorder:store';
const STUBS = {
  // Only what `lib/settings/index.ts` calls at load time.
  '@/lib/hosts/shell/bridge': 'export const appBridge = () => globalThis.werkApp;',
  '@/lib/versions': 'export const readQuickFilterSettings = () => ({ links: [], filters: [] });',
  '@/lib/badges': 'export const readBadgeSettings = () => ({ links: [], badges: [] });',
  '@/lib/home/layout': 'export const parseLayout = () => ({ order: [], pinned: [], hidden: [] }); export const formatLayout = () => undefined;',
};
const REAL = {
  '@/lib/storage': path.join(web, 'src/lib/storage.ts'),
  '@/lib/cache/store': path.join(web, 'src/lib/cache/store.ts'),
  '@aiostreams/core/src/sports/catalog': path.join(
    root,
    '../../packages/core/src/sports/catalog.ts'
  ),
  '@aiostreams/core/src/utils/http/header-presets': path.join(
    root,
    '../../packages/core/src/utils/http/header-presets.ts'
  ),
};
registerHooks({
  resolve(specifier, context, next) {
    if (
      specifier === './store' &&
      context.parentURL?.endsWith('/lib/settings/index.ts')
    )
      return { url: RECORDER_URL, shortCircuit: true };
    if (specifier in STUBS)
      return { url: `werk-settings-stub:${specifier}`, shortCircuit: true };
    if (specifier in REAL)
      return { url: pathToFileURL(REAL[specifier]).href, shortCircuit: true };
    return next(specifier, context);
  },
  load(url, context, next) {
    if (url === RECORDER_URL)
      return { format: 'module', source: RECORDER, shortCircuit: true };
    if (url.startsWith('werk-settings-stub:'))
      return {
        format: 'module',
        source: STUBS[url.slice('werk-settings-stub:'.length)],
        shortCircuit: true,
      };
    return next(url, context);
  },
});

/* ---- Walk the web's settings. ---- */

const { settings } = await import(
  pathToFileURL(path.join(web, 'src/lib/settings/index.ts')).href
);

/** Settings whose value the recorders cannot tell from the module's parse functions alone. */
const ART_PAGES = ['item', 'browse', 'other'];
const OVERRIDES = {
  // `id,+pinned,-hidden`; absent is the built-in home.
  homeRows: { type: 'text', default: '' },
  // Two lines, kept in this order; `none` is neither.
  posterText: { type: 'set', default: 'title,year', options: ['title', 'year'] },
  // `1` is every page, `none` no page.
  artBackground: {
    type: 'set',
    default: ART_PAGES.join(','),
    options: ART_PAGES,
    all: '1',
  },
  // A list of objects, kept as JSON.
  cssItems: { type: 'json', default: '' },
};

const keys = new Map();
const walk = (node, trail) => {
  for (const [name, value] of Object.entries(node)) {
    if (!value || typeof value !== 'object' || value.group) continue;
    if (value.spec) {
      const spec = { ...value.spec, ...OVERRIDES[value.spec.key] };
      if (keys.has(spec.key)) continue;
      const entry = { key: spec.key, kind: value.kind, type: spec.type };
      entry.default = spec.default;
      if (spec.options) entry.options = spec.options;
      if (spec.all !== undefined) entry.all = spec.all;
      if (spec.min != null) entry.min = spec.min;
      if (spec.max != null) entry.max = spec.max;
      entry.path = [...trail, name].join('.');
      keys.set(spec.key, entry);
    } else walk(value, [...trail, name]);
  }
};
walk(settings, []);

const file = {
  source: 'packages/web/src/lib/settings/index.ts',
  note: 'Generated by scripts/export-setting-keys.mjs; defaults are those of a Samsung TV.',
  keys: [...keys.values()],
};
fs.mkdirSync(path.dirname(out), { recursive: true });
// One setting a line, so a change to the web's settings reads as a small diff.
const { keys: list, ...rest } = file;
const lines = list.map((entry) => `    ${JSON.stringify(entry)}`).join(',\n');
const head = Object.entries(rest)
  .map(([k, v]) => `  ${JSON.stringify(k)}: ${JSON.stringify(v)},`)
  .join('\n');
fs.writeFileSync(out, `{\n${head}\n  "keys": [\n${lines}\n  ]\n}\n`);
console.log(`Wrote ${path.relative(root, out)} (${keys.size} settings)`);
