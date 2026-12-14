import assert from 'node:assert/strict';
import { test } from 'node:test';
import { PairBox, type BoxStore } from './box';
import { MAX_SEALED, PAIR_TTL_MS } from './protocol';

function memoryStore() {
  const data = new Map<string, unknown>();
  let alarm: number | null = null;
  const store: BoxStore = {
    get: async <T>(key: string) => data.get(key) as T | undefined,
    put: async (key, value) => void data.set(key, structuredClone(value)),
    deleteAll: async () => {
      data.clear();
      alarm = null;
    },
    setAlarm: async (at) => void (alarm = at),
  };
  return { store, data, alarm: () => alarm };
}

test('what is left is taken once, then the screen reports', async () => {
  let now = 1_000;
  const { store, alarm } = memoryStore();
  const box = new PairBox(store, () => now);
  assert.equal(await box.state(), 'empty');
  assert.equal(await box.take(), null);
  assert.equal(await box.put('sealed'), 'stored');
  assert.equal(alarm(), now + PAIR_TTL_MS);
  assert.equal(await box.state(), 'waiting');
  assert.equal(await box.put('other'), 'taken', 'a code is filled once');
  assert.equal(await box.take(), 'sealed');
  assert.equal(await box.take(), null, 'and read once');
  assert.equal(await box.state(), 'taken');
  assert.equal(await box.finish(true), true);
  assert.equal(await box.state(), 'signed-in');
  now += 1;
  assert.equal(await box.put('again'), 'taken', 'not refilled after use');
});

test('nothing is kept once taken', async () => {
  const { store, data } = memoryStore();
  const box = new PairBox(store);
  await box.put('secret-bytes');
  await box.take();
  assert.doesNotMatch(JSON.stringify([...data.values()]), /secret-bytes/);
});

test('a report before anything was taken is refused', async () => {
  const box = new PairBox(memoryStore().store);
  assert.equal(await box.finish(true), false);
  await box.put('sealed');
  assert.equal(await box.finish(false), false);
  assert.equal(await box.state(), 'waiting');
});

test('it expires after five minutes, even unread', async () => {
  let now = 0;
  const { store, data } = memoryStore();
  const box = new PairBox(store, () => now);
  await box.put('sealed');
  now = PAIR_TTL_MS;
  assert.equal(await box.take(), null);
  assert.equal(await box.state(), 'empty');
  assert.equal(data.size, 0);
  assert.equal(await box.put('new'), 'stored', 'a fresh start after expiry');
  await box.expire();
  assert.equal(await box.state(), 'empty');
});

test('oversized or empty payloads are refused', async () => {
  const box = new PairBox(memoryStore().store);
  assert.equal(await box.put(''), 'too-large');
  assert.equal(await box.put('x'.repeat(MAX_SEALED + 1)), 'too-large');
  assert.equal(await box.state(), 'empty');
});
