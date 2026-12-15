import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  FORCED_TIER_KEY,
  RECHECK_AFTER_MS,
  TIER_KEY,
  clearMeasuredTier,
  forcedTier,
  measuredTier,
  recordSlowSession,
  type TierStore,
} from './tier-record.js';

function memory(): TierStore & { values: Map<string, string> } {
  const values = new Map<string, string>();
  return {
    values,
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => void values.set(key, value),
    removeItem: (key) => void values.delete(key),
  };
}

const NOW = 1_000_000_000_000;
const VERSION = '0.22.0';

describe('measuredTier', () => {
  it('is nothing before any slow session', () => {
    assert.equal(measuredTier(VERSION, memory(), NOW), null);
  });

  it('is nothing after one slow session, which only demotes that session', () => {
    const store = memory();
    recordSlowSession(VERSION, 120, store, NOW);
    assert.equal(measuredTier(VERSION, store, NOW), null);
  });

  it('is constrained once two sessions in a row were slow', () => {
    const store = memory();
    recordSlowSession(VERSION, 120, store, NOW);
    recordSlowSession(VERSION, 130, store, NOW + 1000);
    assert.equal(measuredTier(VERSION, store, NOW + 2000), 'constrained');
  });

  it('measures the TV again after a week', () => {
    const store = memory();
    recordSlowSession(VERSION, 120, store, NOW);
    recordSlowSession(VERSION, 120, store, NOW);
    assert.equal(
      measuredTier(VERSION, store, NOW + RECHECK_AFTER_MS - 1),
      'constrained'
    );
    assert.equal(measuredTier(VERSION, store, NOW + RECHECK_AFTER_MS), null);
  });

  it('measures again after a new build, which may be lighter', () => {
    const store = memory();
    recordSlowSession(VERSION, 120, store, NOW);
    recordSlowSession(VERSION, 120, store, NOW);
    assert.equal(measuredTier('0.23.0', store, NOW), null);
  });

  it('reads a record that has no session count as one slow session', () => {
    const store = memory();
    store.setItem(
      TIER_KEY,
      JSON.stringify({ tier: 'constrained', appVersion: VERSION, at: NOW })
    );
    assert.equal(measuredTier(VERSION, store, NOW), null);
  });

  it('ignores a corrupt record', () => {
    const store = memory();
    store.setItem(TIER_KEY, '{not json');
    assert.equal(measuredTier(VERSION, store, NOW), null);
  });

  it('is nothing without storage', () => {
    assert.equal(measuredTier(VERSION, null, NOW), null);
  });
});

describe('recordSlowSession and clearMeasuredTier', () => {
  it('counts sessions up from the stored record', () => {
    const store = memory();
    recordSlowSession(VERSION, 120, store, NOW);
    recordSlowSession(VERSION, 120, store, NOW);
    recordSlowSession(VERSION, 120, store, NOW);
    const stored = JSON.parse(store.values.get(TIER_KEY) ?? 'null');
    assert.equal(stored.slowSessions, 3);
  });

  it('forgets the record once a session holds its frame rate', () => {
    const store = memory();
    recordSlowSession(VERSION, 120, store, NOW);
    recordSlowSession(VERSION, 120, store, NOW);
    clearMeasuredTier(store);
    assert.equal(measuredTier(VERSION, store, NOW), null);
  });
});

describe('forcedTier', () => {
  it('reads a tier forced for testing, and nothing else', () => {
    const store = memory();
    assert.equal(forcedTier(store), null);
    store.setItem(FORCED_TIER_KEY, 'constrained');
    assert.equal(forcedTier(store), 'constrained');
    store.setItem(FORCED_TIER_KEY, 'lite');
    assert.equal(forcedTier(store), 'lite');
    store.setItem(FORCED_TIER_KEY, 'full');
    assert.equal(forcedTier(store), null);
  });
});
