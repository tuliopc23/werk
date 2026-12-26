import type { Competition, SportKey } from './types.js';

const of = (
  sport: SportKey,
  league: string,
  name: string,
  region: string,
  espnLogo?: number | string,
  popular = false
): Competition => ({
  key: `${sport}/${league}`,
  sport,
  league,
  name,
  region,
  ...(popular && { popular: true }),
  ...(typeof espnLogo === 'number' && {
    logo: `https://a.espncdn.com/i/leaguelogos/soccer/500/${espnLogo}.png`,
    logoDark: `https://a.espncdn.com/i/leaguelogos/soccer/500-dark/${espnLogo}.png`,
  }),
  ...(typeof espnLogo === 'string' && {
    logo: `https://a.espncdn.com/i/teamlogos/leagues/500/${espnLogo}.png`,
  }),
});

export const COMPETITIONS: readonly Competition[] = [
  of('soccer', 'eng.1', 'Premier League', 'England', 23, true),
  of('soccer', 'uefa.champions', 'Champions League', 'Europe', 2, true),
  of('soccer', 'esp.1', 'La Liga', 'Spain', 15, true),
  of('soccer', 'ita.1', 'Serie A', 'Italy', 12, true),
  of('soccer', 'ger.1', 'Bundesliga', 'Germany', 10, true),
  of('soccer', 'fra.1', 'Ligue 1', 'France', 9, true),
  of('soccer', 'bra.1', 'Brasileirão', 'Brazil', 85, true),
  of('soccer', 'conmebol.libertadores', 'Libertadores', 'South America', 58, true),
  of('basketball', 'nba', 'NBA', 'United States', 'nba', true),
  of('racing', 'f1', 'Formula 1', 'World', 'f1', true),
  of('mma', 'ufc', 'UFC', 'World', 'ufc', true),
  of('soccer', 'uefa.europa', 'Europa League', 'Europe', 2310, true),
  of('soccer', 'uefa.europa.conf', 'Conference League', 'Europe', 20296),
  of('soccer', 'eng.fa', 'FA Cup', 'England', 40, true),
  of('soccer', 'eng.league_cup', 'League Cup', 'England', 41),
  of('soccer', 'esp.copa_del_rey', 'Copa del Rey', 'Spain', 80),
  of('soccer', 'bra.copa_do_brazil', 'Copa do Brasil', 'Brazil', 528),
  of('soccer', 'por.1', 'Liga Portugal', 'Portugal', 14),
  of('soccer', 'ned.1', 'Eredivisie', 'Netherlands', 11),
  of('soccer', 'arg.1', 'Liga Argentina', 'Argentina', 745),
  of('soccer', 'usa.1', 'MLS', 'United States', 19),
  of('soccer', 'mex.1', 'Liga MX', 'Mexico', 22),
  of('soccer', 'fifa.world', 'World Cup', 'World', 4, true),
  of('soccer', 'uefa.euro', 'Euro', 'Europe', 74),
  of('soccer', 'conmebol.america', 'Copa América', 'South America', 83),
  of('rugby', '270559', 'Top 14', 'France', undefined, true),
  of('rugby', '180659', 'Six Nations', 'Europe', undefined, true),
  of('rugby', '267979', 'Premiership Rugby', 'England', undefined, true),
  of('football', 'nfl', 'NFL', 'United States', 'nfl', true),
  of('hockey', 'nhl', 'NHL', 'United States', 'nhl', true),
  of('baseball', 'mlb', 'MLB', 'United States', 'mlb', true),
  of('tennis', 'atp', 'ATP Tour', 'World', undefined, true),
  of('tennis', 'wta', 'WTA Tour', 'World', undefined, true),
];

export const DEFAULT_COMPETITIONS: readonly string[] = COMPETITIONS.slice(
  0,
  11
).map((c) => c.key);

export const competition = (key: string): Competition | undefined =>
  COMPETITIONS.find((c) => c.key === key);

export const competitionsForSport = (sport: SportKey): readonly Competition[] =>
  COMPETITIONS.filter((c) => c.sport === sport);
