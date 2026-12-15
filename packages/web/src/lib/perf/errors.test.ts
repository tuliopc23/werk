import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { caughtErrors, noteError, redact } from './errors.js';

describe('redact', () => {
  it('cuts the query string, where a session token sits', () => {
    assert.equal(
      redact(
        'GET https://media.test/Videos/1/stream?api_key=SECRET&Static=true failed'
      ),
      'GET https://media.test/Videos/1/stream?… failed'
    );
  });

  it('leaves text without a link alone', () => {
    assert.equal(
      redact('the TV cannot play this format'),
      'the TV cannot play this format'
    );
  });

  it('keeps a link that has no query', () => {
    assert.equal(
      redact('at https://media.test/a/b'),
      'at https://media.test/a/b'
    );
  });

  it('caps a long message', () => {
    assert.equal(redact('x'.repeat(1000)).length, 300);
  });
});

describe('noteError', () => {
  it('keeps the newest twenty, newest first', () => {
    for (let i = 0; i < 25; i++) noteError(`error ${i}`, i);
    const kept = caughtErrors.get();
    assert.equal(kept.length, 20);
    assert.equal(kept[0].message, 'error 24');
    assert.equal(kept[19].message, 'error 5');
  });

  it('stores the redacted text', () => {
    noteError('fetch https://media.test/x?api_key=SECRET', 1000);
    assert.equal(caughtErrors.get()[0].message, 'fetch https://media.test/x?…');
    assert.equal(caughtErrors.get()[0].at, 1000);
  });
});
