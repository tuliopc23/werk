#!/usr/bin/env node
/**
 * Bans raw #hex color literals and hardcoded font-size literals in Slint screen/component files.
 * Exempts theme.slint (the generated token file) and splash.slint (which embeds the brand logo vector artwork).
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const uiDir = path.resolve(__dirname, '../crates/werk-ui/ui');
const EXEMPT = new Set(['theme.slint', 'splash.slint']);

function walk(dir, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full, out);
    else if (entry.name.endsWith('.slint')) out.push(full);
  }
  return out;
}

let violations = 0;
for (const file of walk(uiDir)) {
  const base = path.basename(file);
  if (EXEMPT.has(base)) continue;
  const lines = fs.readFileSync(file, 'utf8').split('\n');
  lines.forEach((line, idx) => {
    const code = line.replace(/\/\/.*$/, '');
    if (/#[0-9a-fA-F]{3,8}\b/.test(code)) {
      console.error(`${path.relative(uiDir, file)}:${idx + 1}: raw hex color banned; use Theme.*`);
      violations++;
    }
    if (/font-size\s*:\s*[\d.]+px/.test(code)) {
      console.error(`${path.relative(uiDir, file)}:${idx + 1}: hardcoded font-size banned; use Theme.text-*`);
      violations++;
    }
  });
}

if (violations > 0) {
  console.error(`\nToken lint failed with ${violations} violation(s).`);
  process.exit(1);
}
console.log('Slint token lint passed (0 violations).');
