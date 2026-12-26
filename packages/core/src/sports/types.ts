export type SportKey =
  | 'soccer'
  | 'rugby'
  | 'basketball'
  | 'football'
  | 'hockey'
  | 'baseball'
  | 'racing'
  | 'tennis'
  | 'mma';

export type MatchStatus =
  'scheduled' | 'live' | 'halftime' | 'finished' | 'postponed' | 'cancelled';

export interface Competition {
  /** `sport/league`, as ESPN names them. */
  key: string;
  sport: SportKey;
  league: string;
  name: string;
  region: string;
  popular?: boolean;
  logo?: string;
  logoDark?: string;
}

export interface Team {
  id: string;
  name: string;
  shortName: string;
  abbr: string;
  logo?: string;
  color?: string;
  altColor?: string;
  form?: ('W' | 'D' | 'L')[];
}

export interface GoalSummary {
  side: 'home' | 'away';
  player: string;
  minute: string;
  note?: 'penalty' | 'own-goal';
}

/** A driver or fighter, where a fixture has no two clubs. */
export interface Entrant {
  name: string;
  flag?: string;
  order: number;
  winner?: boolean;
}

export interface Fixture {
  id: string;
  eventId: string;
  competition: string;
  start: string;
  status: MatchStatus;
  statusText: string;
  clock?: string;
  title: string;
  subtitle?: string;
  home?: Team;
  away?: Team;
  homeScore?: string;
  awayScore?: string;
  winner?: 'home' | 'away';
  venue?: string;
  city?: string;
  broadcasts: string[];
  goals: GoalSummary[];
  entrants?: Entrant[];
}

export type MatchEventKind =
  | 'kickoff'
  | 'goal'
  | 'own_goal'
  | 'penalty_goal'
  | 'penalty_missed'
  | 'yellow_card'
  | 'second_yellow'
  | 'red_card'
  | 'substitution'
  | 'var'
  | 'halftime'
  | 'fulltime';

export interface MatchEvent {
  kind: MatchEventKind;
  minute: string;
  side?: 'home' | 'away';
  players: string[];
  text?: string;
}

export interface MatchStat {
  key: string;
  label: string;
  homeValue: number;
  awayValue: number;
  homeDisplay: string;
  awayDisplay: string;
}

export interface LineupPlayer {
  id: string;
  name: string;
  jersey?: string;
  position?: string;
  formationPlace?: number;
  starter: boolean;
  subbedIn: boolean;
  subbedOut: boolean;
}

export interface TeamLineup {
  side: 'home' | 'away';
  formation?: string;
  players: LineupPlayer[];
}

export interface Bout {
  label: string;
  status: MatchStatus;
  fighters: Entrant[];
}

export interface MatchDetail {
  fixture: Fixture;
  events: MatchEvent[];
  stats: MatchStat[];
  lineups: TeamLineup[];
  bouts: Bout[];
  attendance?: number;
}

export interface StandingRow {
  rank: number;
  team: Team;
  played?: number;
  wins?: number;
  draws?: number;
  losses?: number;
  goalsFor?: number;
  goalsAgainst?: number;
  difference?: string;
  points?: number;
  percent?: string;
  zone?: { label: string; colorHex: string };
}

export interface StandingGroup {
  name: string;
  rows: StandingRow[];
}

export interface TeamDetail {
  team: Team;
  upcoming: Fixture[];
  results: Fixture[];
  standings: StandingRow[];
}

export interface HubGroup {
  competition: Competition;
  fixtures: Fixture[];
}

export interface Hub {
  date: string;
  groups: HubGroup[];
  /** Finished in the days before. */
  latest: Fixture[];
  live: number;
  /** Set when a league could not be read. */
  partial: boolean;
}

export type StreamSource = 'guide' | 'event' | 'broadcaster' | 'search';

export interface MatchedStream {
  channelId: string;
  channelName: string;
  rawName: string;
  badge?: string;
  language?: string;
  qualityBadges: string[];
  qualityRank: number;
  source: StreamSource;
  programme?: string;
  confidence: number;
}

export type MinQuality = '4K' | 'FHD' | 'HD' | 'ANY';

export interface MatchOptions {
  languages: string[];
  regions: string[];
  useBroadcasters: boolean;
  minQuality: MinQuality;
}
