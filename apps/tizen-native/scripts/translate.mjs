#!/usr/bin/env node
/**
 * Translates the TV app's text that the web's catalogs don't cover, with the
 * Claude CLI, into locales/<tag>.json. Only strings not translated yet are
 * sent, so running it again costs nothing when nothing changed. A translation
 * made on Weblate always wins over one of these.
 *
 *   just translate            every language the app offers
 *   just translate pt-BR de   some of them
 */
import { execFile } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const catalogs = path.join(root, 'locales/web');
const out = path.join(root, 'locales');
const BATCH = 120;
const AT_ONCE = 6;

/** Every `.rs` file of the crates that word the interface. */
function sources(dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const at = path.join(dir, e.name);
    if (e.isDirectory()) return e.name === 'tests' ? [] : sources(at);
    return e.name.endsWith('.rs') && e.name !== 'tests.rs' ? [at] : [];
  });
}

/** Whether a string literal reads as words a person would see. */
function prose(s) {
  if (!/^[A-Z]/.test(s) || !/[a-z]/.test(s)) return false;
  if (/[\\%_<>=]|\{|\}|:\/\/|^[A-Z][a-z]+[A-Z]\w*$|,(?=\S)/.test(s)) return false;
  // Font names, header names and the like.
  return !/^(Akzidenz|ABC |Content-|Accept|Authorization|MediaBrowser|XF86)/.test(s);
}

function strings() {
  const found = new Set();
  for (const crate of ['werk-ui/src', 'werk-app/src', 'werk-core/src/home']) {
    for (const file of sources(path.join(root, 'crates', crate))) {
      const code = fs.readFileSync(file, 'utf8').split('#[cfg(test)]')[0];
      for (const line of code.split('\n')) {
        if (/^\s*\/\//.test(line)) continue;
        for (const m of line.matchAll(/"((?:[^"\\]|\\.)*)"/g))
          if (prose(m[1])) found.add(m[1]);
      }
    }
  }
  return [...found].sort();
}

const read = (file) =>
  fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : {};

function claude(prompt) {
  // An empty folder, so no project's instructions join the request.
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), 'translate-'));
  return new Promise((resolve, reject) => {
    const child = execFile(
      'claude',
      ['-p', '--safe-mode', '--tools', '', '--no-session-persistence', '--model', 'sonnet'],
      { cwd, maxBuffer: 16 * 1024 * 1024, timeout: 600_000 },
      (error, stdout) => (error ? reject(error) : resolve(stdout))
    );
    child.stdin.end(prompt);
  });
}

async function batch(tag, name, list) {
  const answer = await claude(
    `Translate these user-interface strings of a TV media app (films, series, live TV, sports) from English to ${name} (${tag}). ` +
      'They are button labels, headings, setting names and short messages: keep them short and natural. ' +
      'Keep product names (Werk, Jellyfin, Trakt), codec names and placeholders unchanged. ' +
      'In Portuguese, the Play button stays "Play". ' +
      'Reply with only a JSON array of strings, the same length and order as the input.\n\n' +
      JSON.stringify(list)
  );
  const result = JSON.parse(answer.slice(answer.indexOf('['), answer.lastIndexOf(']') + 1));
  if (result.length !== list.length || result.some((s) => typeof s !== 'string'))
    throw new Error(`${tag}: ${result.length} answers for ${list.length} strings`);
  return Object.fromEntries(list.map((s, i) => [s, result[i]]));
}

const all = strings();
const NAMES = {
  de: 'German',
  es: 'Spanish',
  fr: 'French',
  it: 'Italian',
  'pt-BR': 'Brazilian Portuguese',
};
const languages = Object.entries(NAMES)
  .filter(([tag]) => process.argv.length < 3 || process.argv.includes(tag))
  .map(([tag, name]) => ({ tag, name }));
fs.mkdirSync(out, { recursive: true });

const jobs = [];
for (const { tag, name } of languages) {
  const web = read(path.join(catalogs, `${tag}.json`));
  const file = path.join(out, `${tag}.json`);
  const missing = all.filter((s) => !(s in web) && !(s in read(file)));
  for (let i = 0; i < missing.length; i += BATCH)
    jobs.push({ tag, name, file, list: missing.slice(i, i + BATCH) });
}
console.log(`${all.length} strings, ${languages.length} languages, ${jobs.length} requests`);

let failed = 0;
async function worker() {
  for (let job = jobs.shift(); job; job = jobs.shift()) {
    try {
      const added = await batch(job.tag, job.name, job.list);
      const merged = { ...read(job.file), ...added };
      const sorted = Object.fromEntries(Object.entries(merged).sort());
      fs.writeFileSync(job.file, JSON.stringify(sorted, null, 1) + '\n');
      console.log(`${job.tag}: ${job.list.length}, ${jobs.length} requests left`);
    } catch (error) {
      // A short answer usually means too much at once: ask for half.
      if (job.list.length > 10) {
        const half = Math.ceil(job.list.length / 2);
        jobs.push({ ...job, list: job.list.slice(0, half) }, { ...job, list: job.list.slice(half) });
        continue;
      }
      failed += 1;
      console.error(`${job.tag}: ${error.message.split('\n')[0]}`);
    }
  }
}
await Promise.all(Array.from({ length: AT_ONCE }, worker));
process.exitCode = failed ? 1 : 0;
