import type { Fixture } from '@aiostreams/core/src/sports/types';

const LIVE = new Set<Fixture['status']>(['live', 'halftime']);
/** How long before kickoff the channel is worth opening. */
export const WATCH_EARLY_MS = 30 * 60_000;

export const isOver = (f: Fixture) =>
  f.status === 'finished' ||
  f.status === 'cancelled' ||
  f.status === 'postponed';

/** Live now, or kicking off within half an hour: Watch opens a channel. */
export const watchSoon = (f: Fixture, now = Date.now()) =>
  LIVE.has(f.status) ||
  (f.status === 'scheduled' && Date.parse(f.start) - now <= WATCH_EARLY_MS);

const byStart = (a: Fixture, b: Fixture) => a.start.localeCompare(b.start);

/**
 * The one match to lead with. The user's own team comes first: its live
 * match, else its next one, else its latest result. Without one, the
 * earliest live match, else the next to kick off. A finished match of a
 * team they don't follow never leads.
 */
export function leadMatch(
  fixtures: readonly Fixture[],
  follows: (f: Fixture) => boolean
): Fixture | undefined {
  const live = fixtures.filter((f) => LIVE.has(f.status)).sort(byStart);
  const next = fixtures.filter((f) => f.status === 'scheduled').sort(byStart);
  const mine = (list: Fixture[]) => list.find(follows);
  const latest = fixtures
    .filter((f) => f.status === 'finished' && follows(f))
    .sort(byStart)
    .at(-1);
  return mine(live) ?? mine(next) ?? latest ?? live[0] ?? next[0];
}

/** Whether a match has a followed team on either side. */
export const followsMatch =
  (has: (id: string) => boolean) =>
  (f: Fixture): boolean =>
    [f.home?.id, f.away?.id].some(
      (side) => !!side && has(`${f.competition}/${side}`)
    );

/**
 * Today's matches for home's "Live now" row: those on now and those still to
 * come, each with the user's own teams first, then by kickoff.
 */
export function liveNowMatches(
  fixtures: readonly Fixture[],
  follows: (f: Fixture) => boolean
): { now: Fixture[]; later: Fixture[] } {
  const order = (a: Fixture, b: Fixture) =>
    Number(follows(b)) - Number(follows(a)) || byStart(a, b);
  return {
    now: fixtures.filter((f) => LIVE.has(f.status)).sort(order),
    later: fixtures.filter((f) => f.status === 'scheduled').sort(order),
  };
}
