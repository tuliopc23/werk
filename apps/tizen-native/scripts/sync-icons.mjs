#!/usr/bin/env node
/**
 * Syncs crates/werk-ui/ui/icons/*.svg (including -fill.svg active variants)
 * from the exact same @material-symbols/svg-500/rounded source used by Track 1.
 * Preserves third-party rating brand logos (score-*.svg).
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const srcDir = path.join(root, '../../packages/ui/node_modules/@material-symbols/svg-500/rounded');
const outDir = path.join(root, 'crates/werk-ui/ui/icons');

const ICON_MAP = {
  'arrow-left': 'arrow_back',
  'arrow-right': 'arrow_forward',
  bell: 'notifications',
  calendar: 'calendar_month',
  captions: 'subtitles',
  check: 'check',
  'chevron-down': 'keyboard_arrow_down',
  'chevron-left': 'chevron_left',
  'chevron-right': 'chevron_right',
  'chevron-up': 'keyboard_arrow_up',
  close: 'close',
  discover: 'explore',
  eye: 'visibility',
  fit: 'fit_screen',
  gear: 'settings',
  heart: 'favorite',
  home: 'home',
  info: 'info',
  layers: 'layers',
  library: 'video_library',
  'list-plus': 'playlist_add',
  list: 'format_list_bulleted',
  live: 'live_tv',
  lock: 'lock',
  minus: 'remove',
  moon: 'bedtime',
  pause: 'pause',
  play: 'play_arrow',
  plus: 'add',
  retry: 'refresh',
  search: 'search',
  'skip-back': 'skip_previous',
  'skip-forward': 'skip_next',
  speaker: 'volume_up',
  speed: 'speed',
  sports: 'sports_soccer',
  star: 'star',
  trash: 'delete',
  warning: 'warning',
};

const ACTIVE_FILL_VARIANTS = [
  'home',
  'discover',
  'live',
  'sports',
  'library',
  'search',
  'calendar',
  'gear',
  'heart',
  'star',
  'play',
];

function copySvg(srcName, destName) {
  const srcPath = path.join(srcDir, `${srcName}.svg`);
  if (!fs.existsSync(srcPath)) {
    throw new Error(`Missing Material Symbol SVG: ${srcPath}`);
  }
  const svg = fs.readFileSync(srcPath, 'utf8');
  fs.writeFileSync(path.join(outDir, `${destName}.svg`), svg);
}

let count = 0;
for (const [target, materialName] of Object.entries(ICON_MAP)) {
  copySvg(materialName, target);
  count++;
}
for (const target of ACTIVE_FILL_VARIANTS) {
  const materialName = ICON_MAP[target];
  const fillFile = path.join(srcDir, `${materialName}-fill.svg`);
  copySvg(fs.existsSync(fillFile) ? `${materialName}-fill` : materialName, `${target}-fill`);
  count++;
}

console.log(`Synced ${count} Material Symbols Rounded (500) SVGs -> crates/werk-ui/ui/icons/`);
