import assert from 'node:assert/strict';
import test from 'node:test';
import {
  DEFAULT_WERK_API_URL,
  getWerkSyncSession,
  werkSyncFetch,
  type WerkSyncSession,
} from './client';

test('Guest Mode returns null when no Werk Sync session is stored', () => {
  assert.equal(getWerkSyncSession(), null);
});

test('werkSyncFetch refreshes access token once on 401 and retries', async () => {
  const origFetch = globalThis.fetch;
  let bootstrapCalls = 0;
  let refreshCalls = 0;
  globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
    const url = String(input);
    if (url.endsWith('/v1/auth/refresh')) {
      refreshCalls += 1;
      return new Response(
        JSON.stringify({
          accessToken: 'fresh-jwt',
          refreshToken: 'fresh-refresh',
          deviceId: 'dev-1',
          expiresAt: '2026-12-31T00:00:00Z',
        }),
        { status: 200, headers: { 'Content-Type': 'application/json' } },
      );
    }
    if (url.endsWith('/v1/bootstrap?profile=full')) {
      bootstrapCalls += 1;
      const auth = new Headers(init?.headers).get('Authorization');
      if (bootstrapCalls === 1) {
        assert.equal(auth, 'Bearer old-jwt');
        return new Response('Unauthorized', { status: 401 });
      }
      assert.equal(auth, 'Bearer fresh-jwt');
      return new Response(JSON.stringify({ ok: true }), {
        status: 200,
        headers: { 'Content-Type': 'application/json' },
      });
    }
    return new Response('Not found', { status: 404 });
  }) as typeof fetch;

  try {
    const session: WerkSyncSession = {
      apiUrl: DEFAULT_WERK_API_URL,
      accessToken: 'old-jwt',
      refreshToken: 'old-refresh',
      deviceId: 'dev-1',
      vaultCursor: 0,
    };
    const out = await werkSyncFetch<{ ok: boolean }>(
      '/v1/bootstrap?profile=full',
      { method: 'GET' },
      session,
    );
    assert.equal(out.ok, true);
    assert.equal(refreshCalls, 1);
    assert.equal(bootstrapCalls, 2);
  } finally {
    globalThis.fetch = origFetch;
  }
});
