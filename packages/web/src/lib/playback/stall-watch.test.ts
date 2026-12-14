import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  MAX_STALL_MS,
  STALL_MS,
  START_MS,
  UNMEASURED_STALL_MS,
  stallWatch,
} from './stall-watch.js';

/** Seconds until the watch gives up, fed by `loaded` once a second. */
function givesUpAfter(
  limit: number,
  loaded: (second: number) => number | null
): number {
  const watch = stallWatch(limit, loaded(0));
  for (let second = 1; second <= MAX_STALL_MS / 1000; second++)
    if (watch(loaded(second), 1000)) return second;
  return Infinity;
}

describe('stallWatch', () => {
  it('gives up once nothing more arrives for the limit', () => {
    assert.equal(
      givesUpAfter(STALL_MS, () => 0),
      STALL_MS / 1000
    );
  });

  it('gives a link its start time', () => {
    assert.equal(
      givesUpAfter(START_MS, () => 0),
      START_MS / 1000
    );
  });

  it('waits longer for a player that cannot say what it holds', () => {
    assert.equal(
      givesUpAfter(STALL_MS, () => null),
      UNMEASURED_STALL_MS / 1000
    );
  });

  it('keeps waiting while data arrives, up to the longest wait', () => {
    assert.equal(
      givesUpAfter(STALL_MS, (s) => s * 100),
      MAX_STALL_MS / 1000
    );
  });

  it('starts the quiet time again when more arrives', () => {
    assert.equal(
      givesUpAfter(STALL_MS, (s) => (s < 10 ? 0 : 500)),
      10 + STALL_MS / 1000
    );
  });
});
