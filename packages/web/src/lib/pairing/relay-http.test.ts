import assert from 'node:assert/strict';
import { test } from 'node:test';
import { PairBox, type BoxStore } from './box';
import { handlePair } from './relay-http';

const ID = 'AAAAAAAAAAAAAAAAAAAAAA';

function relay() {
  const boxes = new Map<string, PairBox>();
  const boxFor = (id: string) => {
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
  };
  return (method: string, path: string, body?: unknown) =>
    handlePair(
      new Request(`https://relay.test${path}`, {
        method,
        body: body === undefined ? undefined : JSON.stringify(body),
      }),
      boxFor
    );
}

test('a phone leaves it, the screen takes it once and reports back', async () => {
  const call = relay();
  assert.equal((await call('GET', `/v1/${ID}`)).status, 204);
  assert.deepEqual(await (await call('GET', `/v1/${ID}/status`)).json(), {
    state: 'empty',
  });
  assert.equal((await call('PUT', `/v1/${ID}`, { sealed: 'abc' })).status, 201);
  assert.equal((await call('PUT', `/v1/${ID}`, { sealed: 'xyz' })).status, 409);
  const taken = await call('GET', `/v1/${ID}`);
  assert.equal(taken.status, 200);
  assert.deepEqual(await taken.json(), { sealed: 'abc' });
  assert.equal(taken.headers.get('Cache-Control'), 'no-store');
  assert.equal((await call('GET', `/v1/${ID}`)).status, 204);
  assert.equal(
    (await call('POST', `/v1/${ID}/result`, { ok: true })).status,
    200
  );
  assert.deepEqual(await (await call('GET', `/v1/${ID}/status`)).json(), {
    state: 'signed-in',
  });
});

test('bad ids, bodies and methods are refused', async () => {
  const call = relay();
  assert.equal((await call('GET', '/v1/short')).status, 404);
  assert.equal((await call('GET', '/elsewhere')).status, 404);
  assert.equal((await call('PUT', `/v1/${ID}`, { other: 1 })).status, 400);
  assert.equal((await call('PUT', `/v1/${ID}`, 'not json')).status, 400);
  assert.equal(
    (await call('PUT', `/v1/${ID}`, { sealed: 'x'.repeat(5000) })).status,
    400
  );
  assert.equal(
    (await call('POST', `/v1/${ID}/result`, { ok: 'yes' })).status,
    400
  );
  assert.equal((await call('DELETE', `/v1/${ID}`)).status, 405);
  const preflight = await call('OPTIONS', `/v1/${ID}`);
  assert.equal(preflight.status, 204);
  assert.equal(preflight.headers.get('Access-Control-Allow-Origin'), '*');
});
