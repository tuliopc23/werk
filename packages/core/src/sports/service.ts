import { COMPETITIONS, competition } from './catalog.js';
import {
  espnUrl,
  parseBouts,
  parseSchedule,
  parseScoreboard,
  parseStandings,
  parseSummary,
  parseTeams,
} from './espn.js';
import type { GetJson } from './fetcher.js';
import type {
  Competition,
  Fixture,
  Hub,
  MatchDetail,
  StandingGroup,
  Team,
  TeamDetail,
} from './types.js';

const DAY = 86_400_000;
/** Leagues with games every day, too many to read by the month. */
const DAILY = new Set(['basketball', 'baseball', 'hockey']);

/** `tz` is what `Date.getTimezoneOffset` gives: minutes behind UTC. */
export const dayOf = (iso: string, tz: number): string => {
  const at = Date.parse(iso);
  return Number.isFinite(at)
    ? new Date(at - tz * 60_000).toISOString().slice(0, 10)
    : '';
};
const shift = (day: string, by: number) =>
  new Date(Date.parse(`${day}T12:00:00Z`) + by * DAY)
    .toISOString()
    .slice(0, 10);
const compact = (day: string) => day.replace(/-/g, '');

export interface SportsService {
  hub(keys: string[], date: string, tz: number): Promise<Hub>;
  matches(key: string, month: string): Promise<Fixture[]>;
  standings(key: string): Promise<StandingGroup[]>;
  teams(key: string): Promise<Team[]>;
  team(key: string, teamId: string): Promise<TeamDetail>;
  match(
    key: string,
    eventId: string,
    date?: string
  ): Promise<MatchDetail | null>;
}

function known(key: string): Competition {
  const found = competition(key);
  if (found) return found;
  // A club's schedule names competitions the directory lacks.
  const [sport, league] = key.split('/');
  if (
    !COMPETITIONS.some((c) => c.sport === sport) ||
    !/^[a-z0-9._-]+$/i.test(league ?? '')
  )
    throw new Error('Unknown competition');
  return {
    key,
    sport: sport as Competition['sport'],
    league,
    name: league,
    region: 'World',
  };
}

export function sportsService(getJson: GetJson): SportsService {
  /** Fixtures around a day, live ones read often. */
  async function around(c: Competition, date: string): Promise<Fixture[]> {
    const near = Math.abs(Date.parse(date) - Date.now()) < 2 * DAY;
    const ttl = near ? 30 : 600;
    const spans = DAILY.has(c.sport)
      ? [-2, -1, 0, 1].map((by) => compact(shift(date, by)))
      : [
          ...new Set(
            [-5, 0, 1].map((by) => compact(shift(date, by)).slice(0, 6))
          ),
        ];
    const found = await Promise.all(
      spans.map(async (span) =>
        parseScoreboard(c, await getJson(espnUrl.scoreboard(c, span), ttl))
      )
    );
    return [...new Map(found.flat().map((f) => [f.id, f])).values()];
  }

  const month = async (c: Competition, value: string) =>
    parseScoreboard(
      c,
      await getJson(
        espnUrl.scoreboard(c, compact(value)),
        value === new Date().toISOString().slice(0, 7) ? 30 : 600
      )
    );

  const standings = async (key: string) =>
    parseStandings(await getJson(espnUrl.standings(known(key)), 900));

  /*
   * ESPN's team list refuses browsers, so the clubs come from the table, then
   * this month's matches, and only then from the list.
   */
  async function teams(key: string): Promise<Team[]> {
    const c = known(key);
    const listed = (await standings(key).catch(() => [])).flatMap((g) =>
      g.rows.map((r) => r.team)
    );
    const playing = listed.length
      ? listed
      : (
          await month(c, new Date().toISOString().slice(0, 7)).catch(() => [])
        ).flatMap((f) => (f.home && f.away ? [f.home, f.away] : []));
    if (!playing.length)
      return parseTeams(await getJson(espnUrl.teams(c), 86_400));
    return [...new Map(playing.map((t) => [t.id, t])).values()].sort((a, b) =>
      a.name.localeCompare(b.name)
    );
  }

  return {
    async hub(keys, date, tz) {
      let partial = false;
      const read = await Promise.all(
        keys.map(async (key) => {
          try {
            const c = known(key);
            return { competition: c, all: await around(c, date) };
          } catch {
            partial = true;
            return null;
          }
        })
      );
      const groups = [];
      const latest: Fixture[] = [];
      let live = 0;
      for (const entry of read) {
        if (!entry) continue;
        const fixtures = entry.all.filter((f) => dayOf(f.start, tz) === date);
        live += fixtures.filter(
          (f) => f.status === 'live' || f.status === 'halftime'
        ).length;
        if (fixtures.length)
          groups.push({ competition: entry.competition, fixtures });
        latest.push(
          ...entry.all.filter(
            (f) => f.status === 'finished' && dayOf(f.start, tz) < date
          )
        );
      }
      latest.sort((a, b) => b.start.localeCompare(a.start));
      return { date, groups, latest: latest.slice(0, 12), live, partial };
    },
    async matches(key, value) {
      return month(known(key), value);
    },
    standings,
    teams,
    async team(key, teamId) {
      const c = known(key);
      const [next, past, tables, clubs] = await Promise.all([
        c.sport === 'soccer'
          ? getJson(espnUrl.schedule(c, teamId, true), 600)
          : Promise.resolve(null),
        getJson(espnUrl.schedule(c, teamId, false), 600),
        standings(key).catch(() => []),
        teams(key).catch(() => []),
      ]);
      const all = [
        ...new Map(
          [...parseSchedule(c, past), ...parseSchedule(c, next)].map((f) => [
            f.id,
            f,
          ])
        ).values(),
      ];
      const rows =
        tables.find((g) => g.rows.some((r) => r.team.id === teamId))?.rows ??
        [];
      const at = rows.findIndex((r) => r.team.id === teamId);
      const from = Math.max(0, Math.min(at - 1, rows.length - 3));
      const team = clubs.find((t) => t.id === teamId) ??
        all.flatMap((f) => [f.home, f.away]).find((t) => t?.id === teamId) ?? {
          id: teamId,
          name: '',
          shortName: '',
          abbr: '',
        };
      return {
        team,
        upcoming: all
          .filter((f) => f.status !== 'finished' && f.status !== 'cancelled')
          .sort((a, b) => a.start.localeCompare(b.start))
          .slice(0, 10),
        results: all
          .filter((f) => f.status === 'finished')
          .sort((a, b) => b.start.localeCompare(a.start))
          .slice(0, 8),
        standings: at < 0 ? [] : rows.slice(from, from + 3),
      };
    },
    async match(key, eventId, date) {
      const c = known(key);
      if (c.sport === 'racing' || c.sport === 'mma' || c.sport === 'tennis') {
        const span = compact(
          date ?? new Date().toISOString().slice(0, 10)
        ).slice(0, 6);
        const board = await getJson(espnUrl.scoreboard(c, span), 30);
        const [event] = eventId.split('-');
        const fixtures = parseScoreboard(c, board);
        const fixture =
          fixtures.find((f) => f.id === eventId) ??
          fixtures.find((f) => f.eventId === event);
        return fixture
          ? {
              fixture,
              events: [],
              stats: [],
              lineups: [],
              bouts: parseBouts(board, event),
            }
          : null;
      }
      return parseSummary(
        c,
        eventId,
        await getJson(espnUrl.summary(c, eventId), 20)
      );
    },
  };
}
