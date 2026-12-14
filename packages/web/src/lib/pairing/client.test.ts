import assert from 'node:assert/strict';
import { test } from 'node:test';
import { PairBox, type BoxStore } from './box';
import { handlePair } from './relay-http';
import type { PairPayload } from './protocol';

// The build names the relay; here every call goes to the handler in memory.
(globalThis as { __PAIR_RELAY__?: string }).__PAIR_RELAY__ =
  'https://relay.test';
(globalThis as { __WERK_URL__?: string | null }).__WERK_URL__ = null;

const boxes = new Map<string, PairBox>();
const seen: { method: string; body: string }[] = [];
function boxFor(id: string) {
  let box = boxes.get(id);
  if (!box) {
    const data = new Map<string, unknown>();
    const store: BoxStore = {
      get: async <T>(k: string) => data.get(k) as T | undefined,
      put: async (k, v) => void data.set(k, v),
      deleteAll: async () => data.clear(),
      setAlarm: async () => {},
    };
    boxes.set(id, (box = new PairBox(store)));
  }
  return box;
}
globalThis.fetch = async (input, init) => {
  const request = new Request(input as string, init);
  seen.push({ method: request.method, body: await request.clone().text() });
  return handlePair(request, boxFor);
};

const payload: PairPayload = {
  v: 1,
  base: 'https://media.example.com/jellyfin',
  name: 'Media',
  logo: null,
  username: 'ana',
  password: 'correct horse',
};

test('a phone hands a screen its sign-in once, sealed, and hears how it went', async () => {
  const client = await import('./client');
  const code = client.newPairCode();
  const controller = new AbortController();
  const states: string[] = [];

  assert.equal(await client.sendPairing(code, payload), 'sent');
  // Nothing the relay saw carries the password or the name.
  for (const { body } of seen) {
    assert.ok(!body.includes('correct horse'));
    assert.ok(!body.includes('ana'));
  }

  const received = await client.receivePairing(code, controller.signal);
  assert.ok(received);
  assert.deepEqual(received.payload, payload);
  // Read once: a second send under the same code is refused.
  assert.equal(await client.sendPairing(code, payload), 'used');

  await received.report(true);
  await client.followPairing(code, (s) => states.push(s), controller.signal);
  assert.equal(states.at(-1), 'signed-in');
});

test('a different code opens nothing', async () => {
  const client = await import('./client');
  const code = client.newPairCode();
  assert.equal(await client.sendPairing(code, payload), 'sent');
  const other = client.newPairCode();
  const controller = new AbortController();
  setTimeout(() => controller.abort(), 50);
  assert.equal(await client.receivePairing(other, controller.signal), null);
});

test('a held sign-in is used once, and only on its server', async () => {
  const client = await import('./client');
  const report = async () => {};
  client.holdSignIn('https://a.test', { username: 'u', password: 'p', report });
  assert.equal(client.takeSignIn('https://b.test'), null);
  assert.equal(client.takeSignIn('https://a.test')?.username, 'u');
  assert.equal(client.takeSignIn('https://a.test'), null);
});
