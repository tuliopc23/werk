/**
 * Who shows each competition, by region, for guides too thin to name the match.
 * Names are matched against channel names once both are normalised.
 */
type Map = Record<string, Record<string, readonly string[]>>;

const UK_FOOTBALL = [
  'sky sports premier league',
  'sky sports main event',
  'sky sports football',
  'tnt sports',
];
const MENA = ['bein sports'];

export const BROADCASTERS: Map = {
  'soccer/eng.1': {
    BR: ['espn', 'disney'],
    UK: UK_FOOTBALL,
    MENA,
    US: ['nbc sports', 'usa network', 'peacock'],
    EU: ['dazn', 'canal', 'sky sport premier league', 'movistar'],
  },
  'soccer/uefa.champions': {
    BR: ['tnt sports', 'sbt', 'space', 'max'],
    UK: ['tnt sports'],
    MENA,
    US: ['cbs sports', 'paramount'],
    EU: [
      'sky sport',
      'movistar liga de campeones',
      'canal',
      'dazn',
      'prime video',
    ],
  },
  'soccer/esp.1': {
    BR: ['espn', 'disney'],
    UK: ['premier sports', 'itv'],
    MENA,
    US: ['espn'],
    EU: ['movistar la liga', 'dazn la liga', 'dazn'],
  },
  'soccer/ita.1': {
    BR: ['espn', 'disney', 'cazetv'],
    UK: ['tnt sports'],
    MENA: ['abu dhabi sports', 'ssc'],
    US: ['cbs sports', 'paramount'],
    EU: ['dazn', 'sky sport calcio', 'sky sport'],
  },
  'soccer/ger.1': {
    BR: ['cazetv', 'sportv', 'goat'],
    UK: ['sky sports'],
    MENA,
    US: ['espn'],
    EU: ['sky sport bundesliga', 'dazn'],
  },
  'soccer/fra.1': {
    BR: ['cazetv', 'espn'],
    UK: ['ligue 1'],
    MENA,
    US: ['bein sports'],
    EU: ['ligue 1', 'dazn', 'canal'],
  },
  'soccer/bra.1': {
    BR: ['premiere', 'sportv', 'globo', 'cazetv', 'record', 'amazon'],
  },
  'soccer/bra.copa_do_brazil': {
    BR: ['sportv', 'premiere', 'globo', 'amazon'],
  },
  'soccer/conmebol.libertadores': {
    BR: ['espn', 'globo', 'disney', 'paramount'],
    US: ['bein sports'],
    EU: ['dazn'],
  },
  'basketball/nba': {
    BR: ['espn', 'prime video', 'sportv'],
    UK: ['tnt sports', 'sky sports'],
    MENA,
    US: ['espn', 'abc', 'nbc sports', 'nba tv', 'prime video'],
  },
  'racing/f1': {
    BR: ['globo', 'sportv', 'bandsports', 'band'],
    UK: ['sky sports f1'],
    MENA,
    US: ['espn', 'apple tv'],
    EU: ['dazn f1', 'sky sport f1', 'canal'],
  },
  'mma/ufc': {
    BR: ['combate', 'ufc fight pass'],
    UK: ['tnt sports'],
    MENA: ['starzplay'],
    US: ['espn', 'paramount', 'ufc'],
  },
};
