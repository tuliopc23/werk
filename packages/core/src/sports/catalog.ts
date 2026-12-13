import type { Competition, SportKey } from './types.js';

const of = (
  sport: SportKey,
  league: string,
  name: string,
  espnLogo?: number | string
): Competition => ({
  key: `${sport}/${league}`,
  sport,
  league,
  name,
  ...(typeof espnLogo === 'number' && {
    logo: `https://a.espncdn.com/i/leaguelogos/soccer/500/${espnLogo}.png`,
    logoDark: `https://a.espncdn.com/i/leaguelogos/soccer/500-dark/${espnLogo}.png`,
  }),
  ...(typeof espnLogo === 'string' && {
    logo: `https://a.espncdn.com/i/teamlogos/leagues/500/${espnLogo}.png`,
  }),
});

export const COMPETITIONS: readonly Competition[] = [
  of('soccer', 'eng.1', 'Premier League', 23),
  of('soccer', 'uefa.champions', 'Champions League', 2),
  of('soccer', 'esp.1', 'La Liga', 15),
  of('soccer', 'ita.1', 'Serie A', 12),
  of('soccer', 'ger.1', 'Bundesliga', 10),
  of('soccer', 'fra.1', 'Ligue 1', 9),
  of('soccer', 'bra.1', 'Brasileirão', 85),
  of('soccer', 'conmebol.libertadores', 'Libertadores', 58),
  of('basketball', 'nba', 'NBA', 'nba'),
  of('racing', 'f1', 'Formula 1', 'f1'),
  of('mma', 'ufc', 'UFC', 'ufc'),
  of('soccer', 'uefa.europa', 'Europa League', 2310),
  of('soccer', 'uefa.europa.conf', 'Conference League', 20296),
  of('soccer', 'eng.fa', 'FA Cup', 40),
  of('soccer', 'eng.league_cup', 'League Cup', 41),
  of('soccer', 'esp.copa_del_rey', 'Copa del Rey', 80),
  of('soccer', 'bra.copa_do_brazil', 'Copa do Brasil', 528),
  of('soccer', 'por.1', 'Liga Portugal', 14),
  of('soccer', 'ned.1', 'Eredivisie', 11),
  of('soccer', 'arg.1', 'Liga Argentina', 745),
  of('soccer', 'usa.1', 'MLS', 19),
  of('soccer', 'mex.1', 'Liga MX', 22),
  of('soccer', 'fifa.world', 'World Cup', 4),
  of('soccer', 'uefa.euro', 'Euro', 74),
  of('soccer', 'conmebol.america', 'Copa América', 83),
  of('football', 'nfl', 'NFL', 'nfl'),
  of('hockey', 'nhl', 'NHL', 'nhl'),
  of('baseball', 'mlb', 'MLB', 'mlb'),
  of('tennis', 'atp', 'ATP Tour'),
  of('tennis', 'wta', 'WTA Tour'),
];

export const DEFAULT_COMPETITIONS: readonly string[] = COMPETITIONS.slice(
  0,
  11
).map((c) => c.key);

export const competition = (key: string): Competition | undefined =>
  COMPETITIONS.find((c) => c.key === key);
