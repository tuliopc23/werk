import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  fadeShare,
  SLEEP_FADE_MS,
  SLEEP_OFF,
  sleepIn,
  sleepLeftMs,
  sleepOnStart,
  sleepTimer,
  stopsAtEnd,
} from './sleep-timer';

test('runs for the minutes picked', () => {
  const timer = sleepIn(30, 1_000);
  assert.deepEqual(timer, {
    kind: 'at',
    endsAt: 1_000 + 30 * 60_000,
    minutes: 30,
  });
  assert.equal(sleepLeftMs(timer, 1_000 + 60_000), 29 * 60_000);
  assert.equal(sleepLeftMs(timer, 1_000 + 31 * 60_000), 0);
  assert.equal(sleepLeftMs({ kind: 'end' }), null);
});

test('lets go of a time that passed with no player to pause', () => {
  assert.deepEqual(sleepOnStart(sleepIn(1, 0), 120_000), SLEEP_OFF);
  const running = sleepIn(5, 0);
  assert.equal(sleepOnStart(running, 60_000), running);
  const atEnd = { kind: 'end' } as const;
  assert.equal(sleepOnStart(atEnd, 60_000), atEnd);
});

test('fades the sound over the last seconds only', () => {
  assert.equal(fadeShare(60_000), 1);
  assert.equal(fadeShare(SLEEP_FADE_MS), 1);
  assert.equal(fadeShare(SLEEP_FADE_MS / 2), 0.5);
  assert.equal(fadeShare(0), 0);
  assert.equal(fadeShare(-5), 0);
});

test('stopping at the end uses the timer up, once', () => {
  sleepTimer.set({ kind: 'end' });
  assert.equal(stopsAtEnd(), true);
  assert.equal(sleepTimer.get().kind, 'off');
  assert.equal(stopsAtEnd(), false);
  sleepTimer.set(sleepIn(10));
  assert.equal(stopsAtEnd(), false);
  sleepTimer.set(SLEEP_OFF);
});
