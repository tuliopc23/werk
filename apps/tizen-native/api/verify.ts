// Calls every read in `openapi.json` on a real server and checks each answer
// against the spec.
//
//   WERK_SERVER=http://host/jellyfin WERK_USER=… WERK_PASSWORD=… \
//     packages/web/node_modules/.bin/tsx apps/tizen-native/api/verify.ts
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const spec = JSON.parse(readFileSync(join(here, 'openapi.json'), 'utf8'));
const base = process.env.WERK_SERVER!;
const client = 'MediaBrowser Client="Werk", Device="verify", DeviceId="verify", Version="1"';

type Schema = any;

function check(value: unknown, s: Schema, at: string, out: Set<string>) {
  if (!s) return;
  if (s.$ref) return check(value, spec.components.schemas[s.$ref.split('/').at(-1)], at, out);
  if (value === null || value === undefined) return;
  if (s.anyOf) {
    const tries = s.anyOf.map((one: Schema) => {
      const found = new Set<string>();
      check(value, one, at, found);
      return found;
    });
    if (tries.every((t: Set<string>) => t.size)) tries[0].forEach((p: string) => out.add(p));
    return;
  }
  const actual = Array.isArray(value) ? 'array' : typeof value;
  if (s.type && s.type !== actual) return void out.add(`${at}: ${actual}, spec says ${s.type}`);
  if (actual === 'array') (value as unknown[]).forEach((v) => check(v, s.items, `${at}[]`, out));
  if (actual === 'object') {
    const object = value as Record<string, unknown>;
    for (const name of s.required ?? [])
      if (object[name] === undefined) out.add(`${at}.${name}: required, not sent`);
    for (const [name, v] of Object.entries(object)) {
      const child = s.properties?.[name] ?? s.additionalProperties;
      if (child) check(v, child, `${at}.${name}`, out);
    }
  }
}

let token = '';
let userId = '';
async function call(method: string, path: string, query: Record<string, string> = {}, body?: unknown) {
  const url = new URL(base + path);
  for (const [k, v] of Object.entries(query)) url.searchParams.set(k, v);
  const res = await fetch(url, {
    method: method.toUpperCase(),
    headers: {
      Authorization: token ? `${client}, Token="${token}"` : client,
      ...(body ? { 'Content-Type': 'application/json' } : {}),
    },
    body: body ? JSON.stringify(body) : undefined,
  });
  const text = await res.text();
  return { status: res.status, json: res.ok && text ? JSON.parse(text) : undefined };
}

const signedIn = await call('post', '/Users/AuthenticateByName', {}, {
  Username: process.env.WERK_USER,
  Pw: process.env.WERK_PASSWORD,
});
if (!signedIn.json) throw new Error(`sign-in: ${signedIn.status}`);
token = signedIn.json.AccessToken;
userId = signedIn.json.User.Id;

const first = async (query: Record<string, string>) =>
  (await call('get', '/Items', { userId, Recursive: 'true', Limit: '1', ...query })).json?.Items?.[0];
const movie = await first({ IncludeItemTypes: 'Movie' });
const series = await first({ IncludeItemTypes: 'Series' });
const session = (await call('get', '/Sessions')).json?.[0];
const playlists = await first({ IncludeItemTypes: 'Playlist' });

const fill: Record<string, string | undefined> = {
  itemId: movie?.Id,
  seriesId: series?.Id,
  playlist: playlists?.Id,
  sessionId: session?.Id,
  target: userId,
  key: 'soccer/eng.1',
};
const extra: Record<string, Record<string, string>> = {
  '/Search/Hints': { searchTerm: 'a' },
  '/Items': { Recursive: 'true', Limit: '30', IncludeItemTypes: 'Movie,Series', Fields: 'Overview,Genres,People,Chapters,MediaSources' },
  '/Shows/NextUp': { Limit: '10' },
  '/Werk/Sports/Hub': { leagues: 'soccer/eng.1', date: '20261222', tz: 'UTC' },
};
const reads = new Set([
  'post /Items/{itemId}/PlaybackInfo',
  'post /LiveTv/Programs',
]);

let checked = 0;
const skipped: string[] = [];
const wrong: string[] = [];
for (const [path, methods] of Object.entries<any>(spec.paths)) {
  for (const [method, op] of Object.entries<any>(methods)) {
    const schema = op.responses['200'].content?.['application/json']?.schema;
    if (op.tags[0] !== 'jellyfin' || !schema) continue;
    if (method !== 'get' && !reads.has(`${method} ${path}`)) continue;
    let missing = false;
    const real = path.replace(/\{([^}]*)\}/g, (_, name) => {
      if (!fill[name]) missing = true;
      return fill[name] ?? '';
    });
    if (missing) {
      skipped.push(`${method} ${path}: nothing on this server to ask about`);
      continue;
    }
    const answer = await call(method, real, { userId, ...extra[path] }, method === 'post' ? { UserId: userId } : undefined);
    if (answer.json === undefined) {
      skipped.push(`${method} ${path}: ${answer.status}`);
      continue;
    }
    checked++;
    const found = new Set<string>();
    check(answer.json, schema, '$', found);
    for (const problem of found) wrong.push(`${method} ${path} ${problem}`);
  }
}
console.log(`checked ${checked}, skipped ${skipped.length}, wrong ${wrong.length}`);
for (const line of [...skipped, ...wrong.slice(0, 60)]) console.log(line);
process.exitCode = wrong.length ? 1 : 0;
