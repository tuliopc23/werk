import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Fixture } from '@aiostreams/core/src/sports/types';
import {
  followsMatch,
  leadMatch,
  liveNowMatches,
  watchSoon,
  WATCH_EARLY_MS,
} from './lead';

const match = (
  id: string,
  status: Fixture['status'],
  start: string,
  home = `h${id}`,
  away = `a${id}`
): Fixture => ({
  id,
  eventId: id,
  competition: 'eng.1',
  start,
  status,
  statusText: '',
  title: id,
  home: { id: home, name: home, shortName: home } as Fixture['home'],
  away: { id: away, name: away, shortName: away } as Fixture['away'],
  broadcasts: [],
  goals: [],
});

const mine = followsMatch((id) => id === 'eng.1/arsenal');

test('your team leads, live before next before latest result', () => {
  const done = match('1', 'finished', '2026-12-14T12:00:00Z', 'arsenal');
  const next = match('2', 'scheduled', '2026-12-14T20:00:00Z', 'x', 'arsenal');
  const other = match('3', 'live', '2026-12-14T15:00:00Z');
  assert.equal(leadMatch([done, next, other], mine)?.id, '2');
  const live = match('4', 'halftime', '2026-12-14T14:00:00Z', 'arsenal');
  assert.equal(leadMatch([done, next, other, live], mine)?.id, '4');
  assert.equal(leadMatch([done, other], mine)?.id, '1');
});

test('without your team, the earliest live match, then the next one', () => {
  const later = match('1', 'live', '2026-12-14T16:00:00Z');
  const earlier = match('2', 'live', '2026-12-14T15:00:00Z');
  const next = match('3', 'scheduled', '2026-12-14T18:00:00Z');
  assert.equal(leadMatch([later, earlier, next], mine)?.id, '2');
  assert.equal(leadMatch([next], mine)?.id, '3');
  assert.equal(
    leadMatch([match('4', 'finished', '2026-12-14T12:00:00Z')], mine),
    undefined
  );
});

test('Watch opens a channel when live or close to kickoff', () => {
  const now = Date.parse('2026-12-14T19:45:00Z');
  const at = (ms: number) => new Date(now + ms).toISOString();
  assert.ok(watchSoon(match('1', 'live', at(-60_000)), now));
  assert.ok(watchSoon(match('2', 'scheduled', at(WATCH_EARLY_MS)), now));
  assert.ok(!watchSoon(match('3', 'scheduled', at(WATCH_EARLY_MS + 1)), now));
  assert.ok(!watchSoon(match('4', 'finished', at(-3_600_000)), now));
});

test('Live now: matches on now and still to come, your team first', () => {
  const live = match('1', 'live', '2026-12-14T15:00:00Z');
  const mineLive = match('2', 'halftime', '2026-12-14T16:00:00Z', 'arsenal');
  const soon = match('3', 'scheduled', '2026-12-14T18:00:00Z');
  const mineLater = match('4', 'scheduled', '2026-12-14T21:00:00Z', 'arsenal');
  const done = match('5', 'finished', '2026-12-14T12:00:00Z', 'arsenal');
  const off = match('6', 'postponed', '2026-12-14T19:00:00Z');
  const { now, later } = liveNowMatches(
    [soon, done, live, mineLater, off, mineLive],
    mine
  );
  assert.deepEqual(
    now.map((f) => f.id),
    ['2', '1']
  );
  assert.deepEqual(
    later.map((f) => f.id),
    ['4', '3']
  );
});
