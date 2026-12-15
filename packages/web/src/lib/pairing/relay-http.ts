/* eslint-disable lingui/no-unlocalized-strings -- an HTTP API, not app text */
import { MAX_SEALED, PAIR_ID } from './protocol';
import type { PairBox } from './box';

/*
 * The relay's HTTP side, apart from where boxes live so it can be tested:
 *   PUT  /v1/:id         {"sealed": "..."}  leave it (201), once (409)
 *   GET  /v1/:id         take it, once      200 {"sealed"} or 204
 *   POST /v1/:id/result  {"ok": true}       the screen says how sign-in went
 *   GET  /v1/:id/status                     {"state": PairState}
 * Nothing needs a cookie or a key: the id is unguessable and the bytes sealed.
 */

const CORS = {
  'Access-Control-Allow-Origin': '*',
  'Access-Control-Allow-Methods': 'GET, PUT, POST, OPTIONS',
  'Access-Control-Allow-Headers': 'Content-Type',
  'Access-Control-Max-Age': '86400',
};

function reply(status: number, body?: unknown): Response {
  return new Response(body === undefined ? null : JSON.stringify(body), {
    status,
    headers: {
      ...CORS,
      'Cache-Control': 'no-store',
      ...(body === undefined ? {} : { 'Content-Type': 'application/json' }),
    },
  });
}

export const tooMany = () => reply(429, { error: 'too many requests' });

async function readJson(request: Request): Promise<unknown> {
  // Turn a large body away before reading it.
  const declared = Number(request.headers.get('content-length') ?? '0');
  if (declared > MAX_SEALED + 64) return null;
  const text = await request.text();
  if (text.length > MAX_SEALED + 64) return null;
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}

export async function handlePair(
  request: Request,
  boxFor: (id: string) => PairBox
): Promise<Response> {
  if (request.method === 'OPTIONS') return reply(204);
  const match = /^\/v1\/([^/]+)(\/status|\/result)?\/?$/.exec(
    new URL(request.url).pathname
  );
  if (!match || !PAIR_ID.test(match[1]))
    return reply(404, { error: 'not found' });
  const box = boxFor(match[1]);
  const action = `${request.method} ${match[2] ?? ''}`;
  switch (action) {
    case 'PUT ': {
      const body = (await readJson(request)) as { sealed?: unknown } | null;
      if (typeof body?.sealed !== 'string')
        return reply(400, { error: 'sealed is required' });
      const result = await box.put(body.sealed);
      if (result === 'stored') return reply(201, { state: 'waiting' });
      return reply(result === 'taken' ? 409 : 413, { error: result });
    }
    case 'GET ': {
      const sealed = await box.take();
      return sealed ? reply(200, { sealed }) : reply(204);
    }
    case 'POST /result': {
      const body = (await readJson(request)) as { ok?: unknown } | null;
      if (typeof body?.ok !== 'boolean')
        return reply(400, { error: 'ok is required' });
      return (await box.finish(body.ok))
        ? reply(200, { state: await box.state() })
        : reply(409, { error: 'nothing taken' });
    }
    case 'GET /status':
      return reply(200, { state: await box.state() });
    default:
      return reply(405, { error: 'method not allowed' });
  }
}
