#!/usr/bin/env node
/**
 * Compiles the web app's catalogs (packages/web/src/locales/*.po, English-source
 * msgids with ICU messages) for the native app:
 *
 *   tizen-host/res/locales/<tag>.json
 *       { "<msgid>": "<msgstr>" } of the translated entries that differ from the
 *       English. An entry with a msgctxt is keyed "<msgctxt>\u0004<msgid>". Read by
 *       werk_core::i18n::Locale, which also formats the ICU messages.
 *   tizen-host/res/locales/locales.json
 *       The languages and which of them the app offers, as the web decides it.
 *   crates/werk-ui/lang/<tag>/LC_MESSAGES/werk-ui.po
 *       The same entries without ICU messages (no `{` in the msgid), for Slint's
 *       bundled translations (`@tr("English")`; `@tr("context" => "English")`
 *       matches msgctxt). The domain is the crate's name, which Slint expects.
 *
 * A fuzzy entry or an empty msgstr is not translated. Pseudo-locales are the
 * web's development tests and have no catalog here.
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const localesDir = path.join(root, '../../packages/web/src/locales');
const jsonDir = path.join(root, 'tizen-host/res/locales');
const slintDir = path.join(root, 'crates/werk-ui/lang');
const SLINT_DOMAIN = 'werk-ui';

/** packages/web/lingui.config.ts: the language the app is written in and the test languages. */
const SOURCE = 'en-GB';
const PSEUDO = { 'en-XA': 'Pseudo (accented)', 'ar-XB': 'Pseudo (right to left)' };
/** packages/web/rsbuild.config.ts: the share of the template a language needs before it is offered. */
const MIN_TRANSLATED = 0.5;
/** packages/web/src/lib/i18n.ts. */
const RTL = new Set(['ar', 'ckb', 'dv', 'fa', 'he', 'ks', 'ps', 'sd', 'ug', 'ur', 'yi']);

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

function quote(text) {
  return `"${text
    .replace(/\\/g, '\\\\')
    .replace(/"/g, '\\"')
    .replace(/\n/g, '\\n')
    .replace(/\t/g, '\\t')
    .replace(/\r/g, '\\r')}"`;
}

const languageOf = (tag) => tag.split('-')[0].toLowerCase();

/** A language's name in itself, as the web's list shows it. */
function localeName(tag) {
  if (PSEUDO[tag]) return PSEUDO[tag];
  const name = new Intl.DisplayNames([tag], { type: 'language' }).of(tag) ?? tag;
  return name.charAt(0).toLocaleUpperCase(tag) + name.slice(1);
}

/** Writes `content` unless the file already holds it, so builds see no change. */
function writeIfChanged(file, content) {
  if (fs.existsSync(file) && fs.readFileSync(file, 'utf8') === content) return;
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, content);
}

const template = parsePo(fs.readFileSync(path.join(localesDir, 'messages.pot'), 'utf8'), 'messages.pot')
  .filter((entry) => entry.id !== '' || entry.ctx);
const templateKeys = new Set(template.map(keyOf));

const tags = fs
  .readdirSync(localesDir)
  .filter((name) => name.endsWith('.po'))
  .map((name) => name.slice(0, -'.po'.length))
  .sort();

const index = [];
const kept = new Set();
const keptSlint = new Set();

for (const tag of tags) {
  const pseudo = tag in PSEUDO;
  const entries = parsePo(fs.readFileSync(path.join(localesDir, `${tag}.po`), 'utf8'), `${tag}.po`).filter(
    (entry) => entry.id !== '' || entry.ctx
  );
  const translated = entries.filter((entry) => entry.str !== '' && !entry.fuzzy);
  const count = translated.filter((entry) => templateKeys.has(keyOf(entry))).length;
  const offered = !pseudo && count >= templateKeys.size * MIN_TRANSLATED;

  index.push({
    tag,
    name: localeName(tag),
    rtl: RTL.has(languageOf(tag)),
    pseudo,
    offered,
    translated: count,
    total: templateKeys.size,
    // What `slint::select_bundled_translation` takes: empty selects the English the app is written in.
    slint: tag === SOURCE ? '' : tag,
  });
  if (pseudo) continue;

  // What differs from the English: the rest is the msgid itself.
  const differing = translated.filter((entry) => entry.str !== entry.id);

  const json = {};
  for (const entry of differing) json[keyOf(entry)] = entry.str;
  writeIfChanged(path.join(jsonDir, `${tag}.json`), `${JSON.stringify(json, null, 1)}\n`);
  kept.add(`${tag}.json`);

  const plain = differing.filter((entry) => !entry.id.includes('{') && !entry.str.includes('{'));
  if (tag === SOURCE || plain.length === 0) continue;
  const lines = [
    'msgid ""',
    'msgstr ""',
    quote('Content-Type: text/plain; charset=UTF-8\n'),
    quote(`Language: ${tag}\n`),
    '',
  ];
  for (const entry of plain) {
    if (entry.ctx) lines.push(`msgctxt ${quote(entry.ctx)}`);
    lines.push(`msgid ${quote(entry.id)}`, `msgstr ${quote(entry.str)}`, '');
  }
  writeIfChanged(path.join(slintDir, tag, 'LC_MESSAGES', `${SLINT_DOMAIN}.po`), lines.join('\n'));
  keptSlint.add(tag);
}

writeIfChanged(
  path.join(jsonDir, 'locales.json'),
  `${JSON.stringify({ source: SOURCE, locales: index }, null, 1)}\n`
);
kept.add('locales.json');

// Languages the web no longer has.
for (const name of fs.existsSync(jsonDir) ? fs.readdirSync(jsonDir) : []) {
  if (name.endsWith('.json') && !kept.has(name)) fs.rmSync(path.join(jsonDir, name));
}
for (const name of fs.existsSync(slintDir) ? fs.readdirSync(slintDir) : []) {
  if (!keptSlint.has(name)) fs.rmSync(path.join(slintDir, name), { recursive: true });
}

const offeredTags = index.filter((l) => l.offered).map((l) => l.tag);
console.log(`Locales: ${index.length} catalogs, ${offeredTags.length} offered (${offeredTags.join(', ')}).`);
