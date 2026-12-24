#!/usr/bin/env node
/**
 * Writes ui/theme.slint's colours, M3E tonal surface ramp, shapes, and motion
 * constants from packages/web/src/styles/werk/tokens.css, the web app's source of truth.
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const css = fs.readFileSync(
  path.join(root, '../../packages/web/src/styles/werk/tokens.css'),
  'utf8'
);

function block(marker) {
  const at = css.indexOf(marker);
  if (at < 0) throw new Error(`tokens.css has no ${marker}`);
  const open = css.indexOf('{', at);
  const body = css.slice(open + 1, css.indexOf('}', open));
  return Object.fromEntries(
    [...body.matchAll(/--([a-z0-9-]+)\s*:\s*([^;]+);/gi)].map((m) => [m[1], m[2].trim()])
  );
}

const base = block(':root {');
const dark = block('/* Dark: warm carbon. */');
const light = block('/* Light: a warm paper');

/** Slint reads #rrggbb and #rrggbbaa. */
function colour(value) {
  if (value.startsWith('#')) return value;
  const rgba = /^rgba\(\s*(\d+),\s*(\d+),\s*(\d+),\s*([\d.]+)\s*\)$/.exec(value);
  if (!rgba) throw new Error(`Unsupported colour ${value}`);
  const hex = (n) => Math.round(n).toString(16).padStart(2, '0');
  return `#${hex(+rgba[1])}${hex(+rgba[2])}${hex(+rgba[3])}${hex(+rgba[4] * 255)}`;
}

const themed = [
  ['canvas', 'werk-canvas'],
  ['surface', 'werk-surface'],
  ['raised', 'werk-raised'],
  ['hairline', 'werk-hairline'],
  ['ink', 'werk-ink'],
  ['ink-2', 'werk-ink-2'],
  ['ink-3', 'werk-ink-3'],
  ['muted', 'muted'],
  ['border', 'border'],
  ['subtle', 'subtle'],
  ['subtle-highlight', 'subtle-highlight'],
  ['ring', 'ring'],
  // M3 Expressive 5-step tonal surface ramp & container pairs
  ['surface-dim', 'mtrl-sys-color-surface-dim'],
  ['surface-bright', 'mtrl-sys-color-surface-bright'],
  ['surface-container-lowest', 'mtrl-sys-color-surface-container-lowest'],
  ['surface-container-low', 'mtrl-sys-color-surface-container-low'],
  ['surface-container', 'mtrl-sys-color-surface-container'],
  ['surface-container-high', 'mtrl-sys-color-surface-container-high'],
  ['surface-container-highest', 'mtrl-sys-color-surface-container-highest'],
  ['outline', 'mtrl-sys-color-outline'],
  ['outline-variant', 'mtrl-sys-color-outline-variant'],
  ['primary', 'mtrl-sys-color-primary'],
  ['on-primary', 'mtrl-sys-color-on-primary'],
  ['primary-container', 'mtrl-sys-color-primary-container'],
  ['on-primary-container', 'mtrl-sys-color-on-primary-container'],
  ['secondary', 'mtrl-sys-color-secondary'],
  ['on-secondary', 'mtrl-sys-color-on-secondary'],
  ['secondary-container', 'mtrl-sys-color-secondary-container'],
  ['on-secondary-container', 'mtrl-sys-color-on-secondary-container'],
  ['tertiary', 'mtrl-sys-color-tertiary'],
  ['on-tertiary', 'mtrl-sys-color-on-tertiary'],
  ['tertiary-container', 'mtrl-sys-color-tertiary-container'],
  ['on-tertiary-container', 'mtrl-sys-color-on-tertiary-container'],
  ['error-container', 'mtrl-sys-color-error-container'],
  ['on-error-container', 'mtrl-sys-color-on-error-container'],
  ['success', 'mtrl-sys-color-success'],
  ['on-success', 'mtrl-sys-color-on-success'],
  ['success-container', 'mtrl-sys-color-success-container'],
  ['on-success-container', 'mtrl-sys-color-on-success-container'],
];
const fixed = [
  ['signal', 'werk-signal'],
  ['on-signal', 'werk-on-signal'],
  ['ok', 'werk-ok'],
  ['warn', 'werk-warn'],
  ['error', 'werk-error'],
];
const need = (map, key) => {
  if (!map[key]) throw new Error(`tokens.css has no --${key}`);
  return colour(map[key]);
};

/** The TV type scale at the 1280x720 logical size, in the web's TV-mode values (rem 16px). */
const type = [
  ['text-caption', '12px'],
  ['text-label', '13px'],
  ['text-small', '14px'],
  ['text-body', '16px'],
  ['text-card-title', '16.32px'],
  ['text-card-info', '13.6px'],
  ['text-row-title', '28.16px'],
  ['text-hero-title', '48px'],
  ['text-rank', '56px'],
  ['text-rank-compact', '46.4px'],
];

/** M3 Expressive shape scale & segmented group corner helpers. */
const shapes = [
  ['radius-xs', '4px'],
  ['radius-sm', '8px'],
  ['radius-md', '12px'],
  ['radius-lg', '16px'],
  ['radius-xl', '28px'],
  ['radius-group-outer', '20px'],
  ['radius-group-inner', '6px'],
  ['radius-pressed', '10px'],
  ['radius-pill-pressed', '12px'],
  ['radius-full', '9999px'],
];

/** M3 Expressive motion durations (always gated by `Perf.light ? 0ms : ...` at call sites). */
const motion = [
  ['motion-effects-fast', '150ms'],
  ['motion-effects-default', '220ms'],
  ['motion-spatial-fast', '350ms'],
  ['motion-spatial-default', '420ms'],
];

/** Overlays drawn over pictures; the same in both themes, as the web's. */
const overlays = [
  ['scrim', '#00000033'],
  ['scrim-strong', '#0000008c'],
  ['shadow', '#000000b0'],
  ['shadow-mid', '#00000080'],
  ['shadow-soft', '#00000066'],
  ['glass-edge', '#ffffff1f'],
  ['glass-focus', '#ffffff33'],
  ['glass-frost', '#2c2c2a99'],
  ['glass-liquid', '#45454266'],
  ['glass-strong', '#f3f2ee3d'],
  ['glass-smoke', '#171716bd'],
  ['glass-smoke-strong', '#48484699'],
  ['glass-paper', '#ffffffa8'],
  ['glass-paper-strong', '#ffffffe6'],
  ['glass-row', '#f3f2ee0d'],
  ['glass-clear', '#ffffff00'],
  ['glass-glint-faint', '#ffffff0a'],
  ['glass-glint-soft', '#ffffff14'],
  ['glass-glint', '#ffffff1f'],
  ['glass-glint-strong', '#ffffff4d'],
  ['glass-glint-bright', '#ffffff80'],
  ['glass-sheen', '#ffffff2e'],
  ['glass-sheen-low', '#ffffff05'],
  ['glass-paper-edge', '#14141324'],
  ['track-dark', '#14141333'],
  ['track-light', '#f3f2ee33'],
  ['paper-edge-top', '#ffffff'],
];

const out = `// Generated by scripts/sync-tokens.mjs from the web app's tokens.css; edit that.

export global Theme {
    in property <bool> light;
    // The chosen preset's accent and dark background.
    in property <color> accent: #e64415;
    in property <color> base: #141413;
    // A code is read dark on light in either theme.
    out property <color> qr-paper: #f3f3f3;
    // Over the video, whatever the theme.
    out property <color> over-video: #f3f2ee;
    out property <color> over-video-dim: #f3f2ee99;
    out property <color> video-ink: #141413;
    out property <color> video-panel: #1b1b19e6;
    out property <color> video-scrim: #00000099;
    out property <color> video-track: #ffffff40;

${fixed.map(([name, key]) => `    out property <color> ${name}: ${name === 'signal' ? 'accent' : need(base, key)};`).join('\n')}

${themed
  .map(([name, key]) => `    out property <color> ${name}: light ? ${need(light, key)} : ${name === 'canvas' ? 'root.base' : need(dark, key)};`)
  .join('\n')}

${overlays.map(([name, value]) => `    out property <color> ${name}: ${value};`).join('\n')}

${type.map(([name, value]) => `    out property <length> ${name}: ${value};`).join('\n')}

${shapes.map(([name, value]) => `    out property <length> ${name}: ${value};`).join('\n')}

${motion.map(([name, value]) => `    out property <duration> ${name}: ${value};`).join('\n')}
}
`;
fs.writeFileSync(path.join(root, 'crates/werk-ui/ui/theme.slint'), out);
console.log('Wrote crates/werk-ui/ui/theme.slint');
