import type {
  Bout,
  Competition,
  Entrant,
  Fixture,
  GoalSummary,
  MatchDetail,
  MatchEvent,
  MatchEventKind,
  MatchStat,
  MatchStatus,
  StandingGroup,
  StandingRow,
  Team,
  TeamLineup,
} from './types.js';

/* ESPN's public answers are undocumented: every field is read as possibly missing. */
type J = Record<string, any>;
const obj = (v: unknown): J => (v && typeof v === 'object' ? (v as J) : {});
const arr = (v: unknown): J[] => (Array.isArray(v) ? v.map(obj) : []);
const str = (v: unknown): string | undefined =>
  typeof v === 'string' && v
    ? v
    : typeof v === 'number'
      ? String(v)
      : undefined;
const num = (v: unknown): number | undefined => {
  const n =
    typeof v === 'number' ? v : typeof v === 'string' && v ? Number(v) : NaN;
  return Number.isFinite(n) ? n : undefined;
};
const hex = (v: unknown) =>
  typeof v === 'string' && /^[0-9a-f]{6}$/i.test(v) ? `#${v}` : undefined;

const SITE = 'https://site.api.espn.com/apis/site/v2/sports';
const WEB = 'https://site.web.api.espn.com/apis/v2/sports';

export const espnUrl = {
  scoreboard: (c: Competition, dates: string) =>
    `${SITE}/${c.sport}/${c.league}/scoreboard?dates=${dates}&limit=500`,
  summary: (c: Competition, eventId: string) =>
    `${SITE}/${c.sport}/${c.league}/summary?event=${encodeURIComponent(eventId)}`,
  standings: (c: Competition) =>
    `${WEB}/${c.sport}/${c.league}/standings?level=3`,
  teams: (c: Competition) => `${SITE}/${c.sport}/${c.league}/teams?limit=100`,
  /** Soccer clubs play in many competitions, which `all` covers. */
  schedule: (c: Competition, teamId: string, fixtures: boolean) =>
    `${SITE}/${c.sport}/${c.sport === 'soccer' ? 'all' : c.league}/teams/${encodeURIComponent(teamId)}/schedule${fixtures ? '?fixture=true' : ''}`,
};

export function statusOf(status: unknown): MatchStatus {
  const type = obj(obj(status).type);
  const name = String(type.name ?? '');
  if (/POSTPONED|SUSPENDED|DELAYED/.test(name)) return 'postponed';
  if (/CANCEL|ABANDONED|FORFEIT/.test(name)) return 'cancelled';
  if (/HALFTIME/.test(name)) return 'halftime';
  if (type.state === 'in') return 'live';
  if (type.state === 'post') return 'finished';
  return 'scheduled';
}

export function teamOf(raw: unknown, form?: unknown): Team {
  const t = obj(raw);
  const name = str(t.displayName) ?? str(t.name) ?? '';
  const letters =
    typeof form === 'string' ? form.toUpperCase().replace(/[^WDL]/g, '') : '';
  return {
    id: str(t.id) ?? '',
    name,
    shortName: str(t.shortDisplayName) ?? name,
    abbr: str(t.abbreviation) ?? name.slice(0, 3).toUpperCase(),
    logo: str(t.logo) ?? str(arr(t.logos)[0]?.href),
    color: hex(t.color),
    altColor: hex(t.alternateColor),
    form: letters ? (letters.slice(-5).split('') as Team['form']) : undefined,
  };
}

const scoreOf = (v: unknown): string | undefined =>
  v && typeof v === 'object'
    ? (str(obj(v).displayValue) ?? str(obj(v).value))
    : str(v);

function entrantsOf(competitors: J[]): Entrant[] {
  return competitors
    .map((c, i) => ({
      name:
        str(obj(c.athlete).displayName) ??
        str(obj(c.team).displayName) ??
        str(obj(c.roster).displayName) ??
        '',
      flag: str(obj(obj(c.athlete).flag).href),
      order: num(c.order) ?? i + 1,
      winner: c.winner === true || undefined,
    }))
    .filter((e) => e.name)
    .sort((a, b) => a.order - b.order);
}

function fixtureOf(c: Competition, event: J, comp: J, id: string): Fixture {
  const competitors = arr(comp.competitors);
  const home = competitors.find((x) => x.homeAway === 'home');
  const away = competitors.find((x) => x.homeAway === 'away');
  const versus = !!(home?.team && away?.team);
  const status = obj(comp.status ?? event.status);
  const state = statusOf(status);
  const venue = obj(comp.venue);
  const started =
    state === 'live' || state === 'halftime' || state === 'finished';
  const broadcasts = new Set<string>();
  for (const b of arr(comp.broadcasts)) {
    for (const n of Array.isArray(b.names) ? b.names : [])
      if (str(n)) broadcasts.add(String(n));
    const media = str(obj(b.media).shortName);
    if (media) broadcasts.add(media);
  }
  for (const b of arr(comp.geoBroadcasts)) {
    const media = str(obj(b.media).shortName);
    if (media) broadcasts.add(media);
  }
  const goals: GoalSummary[] = arr(comp.details)
    .filter((d) => d.scoringPlay && !d.shootout && versus)
    .map((d) => ({
      side:
        str(obj(d.team).id) === str(obj(home!.team).id)
          ? ('home' as const)
          : ('away' as const),
      player:
        str(arr(d.athletesInvolved)[0]?.shortName) ??
        str(obj(obj(arr(d.participants)[0]).athlete).shortName) ??
        '',
      minute: str(obj(d.clock).displayValue) ?? '',
      note: d.ownGoal
        ? ('own-goal' as const)
        : d.penaltyKick
          ? ('penalty' as const)
          : undefined,
    }));
  const homeTeam = versus ? teamOf(home!.team, home!.form) : undefined;
  const awayTeam = versus ? teamOf(away!.team, away!.form) : undefined;
  return {
    id,
    eventId: str(event.id) ?? id,
    competition: c.key,
    start: str(comp.date) ?? str(event.date) ?? '',
    status: state,
    statusText: str(obj(status.type).shortDetail) ?? '',
    clock: state === 'live' ? str(status.displayClock) : undefined,
    title: versus
      ? `${homeTeam!.name} v ${awayTeam!.name}`
      : (str(event.name) ?? ''),
    subtitle: versus ? undefined : str(obj(comp.type).abbreviation),
    home: homeTeam,
    away: awayTeam,
    homeScore: versus && started ? scoreOf(home!.score) : undefined,
    awayScore: versus && started ? scoreOf(away!.score) : undefined,
    winner:
      home?.winner === true
        ? 'home'
        : away?.winner === true
          ? 'away'
          : undefined,
    venue: str(venue.fullName) ?? str(obj(event.circuit).fullName),
    city: str(obj(venue.address).city),
    broadcasts: [...broadcasts],
    goals,
    entrants: versus ? undefined : entrantsOf(competitors).slice(0, 3),
  };
}

export function parseScoreboard(c: Competition, data: unknown): Fixture[] {
  const out: Fixture[] = [];
  for (const event of arr(obj(data).events)) {
    const comps = arr(event.competitions);
    if (!event.id) continue;
    // A race weekend is several sessions; a fight card is one evening.
    if (c.sport === 'racing')
      comps.forEach((comp, i) =>
        out.push(fixtureOf(c, event, comp, `${event.id}-${comp.id ?? i}`))
      );
    else if (c.sport === 'mma') {
      const main = comps[comps.length - 1] ?? {};
      const fixture = fixtureOf(
        c,
        event,
        { ...main, date: event.date, status: event.status ?? main.status },
        String(event.id)
      );
      out.push({
        ...fixture,
        title: str(event.name) ?? fixture.title,
        subtitle: undefined,
      });
    } else if (c.sport === 'tennis') {
      out.push(
        fixtureOf(
          c,
          event,
          { date: event.date, status: event.status },
          String(event.id)
        )
      );
    } else if (comps[0])
      out.push(fixtureOf(c, event, comps[0], String(event.id)));
  }
  return out.sort((a, b) => a.start.localeCompare(b.start));
}

/** A team's schedule spans competitions, so each event names its own. */
export function parseSchedule(c: Competition, data: unknown): Fixture[] {
  const out: Fixture[] = [];
  for (const event of arr(obj(data).events)) {
    const comp = arr(event.competitions)[0];
    if (!event.id || !comp) continue;
    const slug = str(obj(event.league).slug);
    out.push(
      fixtureOf(
        {
          ...c,
          league: slug ?? c.league,
          key: `${c.sport}/${slug ?? c.league}`,
        },
        event,
        comp,
        String(event.id)
      )
    );
  }
  return out;
}

const KINDS: [RegExp, MatchEventKind][] = [
  [/own.?goal/, 'own_goal'],
  [/penalty.*(missed|saved)/, 'penalty_missed'],
  [/penalty.*(goal|scored)/, 'penalty_goal'],
  [/goal/, 'goal'],
  [/second.?yellow|yellow.?red/, 'second_yellow'],
  [/red.?card/, 'red_card'],
  [/yellow/, 'yellow_card'],
  [/substitution/, 'substitution'],
  [/var/, 'var'],
  [/half.?time/, 'halftime'],
  [/full.?time|end.?regular|final/, 'fulltime'],
  [/kickoff/, 'kickoff'],
];

export function parseSummary(
  c: Competition,
  eventId: string,
  data: unknown
): MatchDetail | null {
  const root = obj(data);
  const header = obj(root.header);
  const comp = arr(header.competitions)[0];
  if (!comp) return null;
  const competitors = arr(comp.competitors);
  const homeId = str(
    obj(competitors.find((x) => x.homeAway === 'home')?.team).id
  );
  const sideOf = (teamId: unknown) =>
    str(teamId) === homeId ? ('home' as const) : ('away' as const);
  const gameInfo = obj(root.gameInfo);
  const withForm = competitors.map((x) => ({
    ...x,
    form:
      x.form ??
      arr(
        arr(root.boxscore && obj(root.boxscore).form).find(
          (f) => str(obj(f.team).id) === str(obj(x.team).id)
        )?.events
      )
        .map((e) => e.gameResult)
        .join(''),
  }));
  const fixture = fixtureOf(
    c,
    { id: eventId, date: comp.date },
    {
      ...comp,
      venue: gameInfo.venue,
      competitors: withForm,
      broadcasts: comp.broadcasts ?? root.broadcasts,
    },
    eventId
  );

  const events: MatchEvent[] = [];
  for (const e of arr(root.keyEvents)) {
    const type = obj(e.type);
    const name = `${type.type ?? ''} ${type.text ?? ''}`.toLowerCase();
    let kind = KINDS.find(([pattern]) => pattern.test(name))?.[1];
    if (!kind) continue;
    if (kind !== 'own_goal' && e.scoringPlay && kind !== 'penalty_goal')
      kind = 'goal';
    events.push({
      kind,
      minute: str(obj(e.clock).displayValue) ?? '',
      side: str(obj(e.team).id) ? sideOf(obj(e.team).id) : undefined,
      players: arr(e.participants)
        .map((p) => str(obj(p.athlete).displayName) ?? '')
        .filter(Boolean),
      text: str(e.shortText),
    });
  }
  if (!fixture.goals.length)
    fixture.goals = events
      .filter(
        (e) =>
          (e.kind === 'goal' ||
            e.kind === 'own_goal' ||
            e.kind === 'penalty_goal') &&
          e.side
      )
      .map((e) => ({
        side: e.side!,
        player: e.players[0] ?? '',
        minute: e.minute,
        note:
          e.kind === 'own_goal'
            ? 'own-goal'
            : e.kind === 'penalty_goal'
              ? 'penalty'
              : undefined,
      }));

  const teams = arr(obj(root.boxscore).teams);
  const statsOf = (side: 'home' | 'away') =>
    arr(
      teams.find((t) => (t.homeAway ?? sideOf(obj(t.team).id)) === side)
        ?.statistics
    );
  const awayStats = new Map(statsOf('away').map((s) => [String(s.name), s]));
  const stats: MatchStat[] = [];
  for (const home of statsOf('home')) {
    const away = awayStats.get(String(home.name));
    const h = str(home.displayValue);
    const a = str(away?.displayValue);
    if (h === undefined || a === undefined) continue;
    const homeValue = num(h.replace('%', ''));
    const awayValue = num(a.replace('%', ''));
    if (
      homeValue === undefined ||
      awayValue === undefined ||
      (!homeValue && !awayValue)
    )
      continue;
    stats.push({
      key: String(home.name),
      label: str(home.label) ?? String(home.name),
      homeValue,
      awayValue,
      homeDisplay: h,
      awayDisplay: a,
    });
  }

  const lineups: TeamLineup[] = arr(root.rosters)
    .map((r) => ({
      side: r.homeAway === 'away' ? ('away' as const) : ('home' as const),
      formation: str(r.formation),
      players: arr(r.roster).map((p) => ({
        id: str(obj(p.athlete).id) ?? '',
        name:
          str(obj(p.athlete).shortName) ??
          str(obj(p.athlete).displayName) ??
          '',
        jersey: str(p.jersey),
        position: str(obj(p.position).abbreviation),
        formationPlace: num(p.formationPlace) || undefined,
        starter: p.starter === true,
        subbedIn: p.subbedIn === true,
        subbedOut: p.subbedOut === true,
      })),
    }))
    .filter((l) => l.players.length);

  return {
    fixture,
    events,
    stats,
    lineups,
    bouts: [],
    attendance: num(gameInfo.attendance) || undefined,
  };
}

/** A fight card's or race's detail, from its scoreboard entry. */
export function parseBouts(data: unknown, eventId: string): Bout[] {
  const event = arr(obj(data).events).find((e) => String(e.id) === eventId);
  return arr(event?.competitions)
    .map((comp) => ({
      label: str(obj(comp.type).abbreviation) ?? '',
      status: statusOf(comp.status),
      fighters: entrantsOf(arr(comp.competitors)).slice(0, 10),
    }))
    .reverse();
}

export function parseStandings(data: unknown): StandingGroup[] {
  const groups: StandingGroup[] = [];
  const visit = (node: J) => {
    const entries = arr(obj(node.standings).entries);
    if (entries.length) {
      const rows: StandingRow[] = entries.map((entry, i) => {
        const stats = new Map(arr(entry.stats).map((s) => [String(s.name), s]));
        const value = (name: string) => num(stats.get(name)?.value);
        const note = obj(entry.note);
        return {
          rank: value('rank') || value('playoffSeed') || i + 1,
          team: teamOf(entry.team),
          played: value('gamesPlayed'),
          wins: value('wins'),
          draws: value('ties'),
          losses: value('losses'),
          goalsFor: value('pointsFor'),
          goalsAgainst: value('pointsAgainst'),
          difference: str(stats.get('pointDifferential')?.displayValue),
          points: value('points'),
          percent: str(stats.get('winPercent')?.displayValue),
          zone: str(note.color)
            ? {
                label: str(note.description) ?? '',
                colorHex: String(note.color),
              }
            : undefined,
        };
      });
      groups.push({
        name: str(node.name) ?? '',
        rows: rows.sort((a, b) => a.rank - b.rank),
      });
    }
    arr(node.children).forEach(visit);
  };
  visit(obj(data));
  return groups;
}

export function parseTeams(data: unknown): Team[] {
  const league = arr(arr(obj(data).sports)[0]?.leagues)[0];
  return arr(league?.teams)
    .map((t) => teamOf(t.team))
    .filter((t) => t.id);
}
