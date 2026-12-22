#!/usr/bin/env node
/**
 * Compiles the web app's catalogs (packages/web/src/locales/*.po) into
 * locales/web/<tag>.json for the languages the TV app carries: English message
 * to translation, built into the app by werk_core::i18n::current.
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const localesDir = path.join(root, '../../packages/web/src/locales');
const jsonDir = path.join(root, 'locales/web');
/** The languages the TV app carries, to keep it small. */
const KEPT = ['de', 'es', 'fr', 'it', 'pt-BR'];

const CONTEXT_SEPARATOR = '\u0004';

const UNESCAPES = { n: '\n', t: '\t', r: '\r', '"': '"', '\\': '\\' };

/** The text of one `"..."` line of a PO file. */
function unquote(line) {
  const text = line.trim();
  if (!text.startsWith('"') || !text.endsWith('"') || text.length < 2) {
    throw new Error(`Not a quoted string: ${line}`);
  }
  return text.slice(1, -1).replace(/\\(.)/g, (_, c) => UNESCAPES[c] ?? `\\${c}`);
}

/**
 * Entries of a PO file: { ctx, id, str, fuzzy }. The header is the entry with
 * an empty id. Obsolete (`#~`) and previous (`#|`) lines are ignored.
 */
function parsePo(text, file) {
  const entries = [];
  let cur = null;
  let field = null;
  let fuzzy = false;
  const flush = () => {
    if (cur && cur.id !== null) entries.push({ ctx: cur.ctx, id: cur.id, str: cur.str ?? '', fuzzy: cur.fuzzy });
    cur = null;
    field = null;
  };
  const open = () => (cur ??= { ctx: null, id: null, str: null, fuzzy });
  text.split(/\r?\n/).forEach((raw, index) => {
    const line = raw.trim();
    const where = `${file}:${index + 1}`;
    if (line === '') {
      flush();
      fuzzy = false;
    } else if (line.startsWith('#~') || line.startsWith('#|')) {
      // Obsolete or previous: not part of the catalog.
    } else if (line.startsWith('#')) {
      if (cur && cur.str !== null) {
        flush();
        fuzzy = false;
      }
      if (line.startsWith('#,') && /\bfuzzy\b/.test(line)) fuzzy = true;
    } else if (line.startsWith('msgctxt')) {
      if (cur && cur.str !== null) flush();
      open().ctx = unquote(line.slice('msgctxt'.length));
      field = 'ctx';
    } else if (line.startsWith('msgid_plural')) {
      throw new Error(`${where}: plural msgids are not supported`);
    } else if (line.startsWith('msgid')) {
      if (cur && cur.str !== null) {
        flush();
      }
      open().id = unquote(line.slice('msgid'.length));
      cur.fuzzy = fuzzy;
      field = 'id';
    } else if (line.startsWith('msgstr[')) {
      throw new Error(`${where}: plural msgstr is not supported`);
    } else if (line.startsWith('msgstr')) {
      if (!cur) throw new Error(`${where}: msgstr without msgid`);
      cur.str = unquote(line.slice('msgstr'.length));
      field = 'str';
    } else if (line.startsWith('"')) {
      if (!cur || !field) throw new Error(`${where}: stray string`);
      cur[field] += unquote(line);
    } else {
      throw new Error(`${where}: unexpected line: ${line}`);
    }
  });
  flush();
  return entries;
}

const keyOf = (entry) => (entry.ctx ? `${entry.ctx}${CONTEXT_SEPARATOR}${entry.id}` : entry.id);

fs.mkdirSync(jsonDir, { recursive: true });
for (const tag of KEPT) {
  const file = `${tag}.po`;
  const entries = parsePo(fs.readFileSync(path.join(localesDir, file), 'utf8'), file);
  const json = {};
  for (const entry of entries) {
    // A fuzzy or empty one is not translated; the rest is the English itself.
    if ((entry.id === '' && !entry.ctx) || entry.str === '' || entry.fuzzy) continue;
    if (entry.str !== entry.id) json[keyOf(entry)] = entry.str;
  }
  fs.writeFileSync(path.join(jsonDir, `${tag}.json`), `${JSON.stringify(json, null, 1)}\n`);
}
console.log(`Locales: ${KEPT.join(', ')}.`);
