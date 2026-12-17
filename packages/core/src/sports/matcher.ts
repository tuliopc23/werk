import { BROADCASTERS } from './broadcasters.js';
import type {
  Fixture,
  MatchOptions,
  MatchedStream,
  StreamSource,
} from './types.js';

export interface Channel {
  id: string;
  name: string;
  group?: string;
  favourite?: boolean;
}

export interface GuideEntry {
  channelId: string;
  title: string;
  start: number;
  end: number;
}

const SUPERSCRIPTS: Record<string, string> = {
  '⁴': '4',
  '⁸': '8',
  ᴷ: 'k',
  ᴴ: 'h',
  ᴰ: 'd',
  ᶠ: 'f',
  ᵁ: 'u',
  ˢ: 's',
  ᴿ: 'r',
  ᴬ: 'a',
  ᵂ: 'w',
  '⁰': '0',
  '⁵': '5',
  '⁶': '6',
};

export function normalize(text: string): string {
  return text
    .replace(
      /[⁰⁴⁵⁶⁸ᴬᴰᴴᴷᴿᵁᵂᶠˢ]+/g,
      (run) => ` ${[...run].map((c) => SUPERSCRIPTS[c] ?? c).join('')} `
    )
    .normalize('NFKD')
    .replace(/[̀-ͯ]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, ' ')
    .trim();
}

const has = (haystack: string, needle: string) =>
  !!needle && ` ${haystack} `.includes(` ${needle} `);

const NOISE = new Set([
  'fc',
  'afc',
  'cf',
  'sc',
  'ac',
  'as',
  'ca',
  'cd',
  'ec',
  'se',
  'sv',
  'club',
  'clube',
  'de',
  'the',
]);
const ALIASES: Record<string, string[]> = {
  'manchester united': ['man united', 'man utd'],
  'manchester city': ['man city'],
  'tottenham hotspur': ['tottenham', 'spurs'],
  'wolverhampton wanderers': ['wolves'],
  'nottingham forest': ['nottm forest'],
  'newcastle united': ['newcastle'],
  'west ham united': ['west ham'],
  'brighton hove albion': ['brighton'],
  'paris saint germain': ['psg', 'paris sg'],
  'olympique marseille': ['marseille', 'om'],
  'olympique lyonnais': ['lyon'],
  internazionale: ['inter milan', 'inter'],
  'ac milan': ['milan'],
  'atletico madrid': ['atletico de madrid', 'atl madrid'],
  'athletic club': ['athletic bilbao'],
  barcelona: ['barca'],
  'bayern munich': ['bayern', 'bayern munchen'],
  'borussia dortmund': ['dortmund', 'bvb'],
  'borussia monchengladbach': ['gladbach', 'monchengladbach'],
  'bayer leverkusen': ['leverkusen'],
  'sporting cp': ['sporting lisbon'],
  'atletico mg': ['atletico mineiro', 'galo'],
  'athletico pr': ['athletico paranaense'],
  'red bull bragantino': ['bragantino'],
  'sao paulo': ['spfc'],
  'vasco da gama': ['vasco'],
};

export function teamTokens(...names: (string | undefined)[]): string[] {
  const out = new Set<string>();
  for (const name of names) {
    if (!name) continue;
    const full = normalize(name);
    const bare = full
      .split(' ')
      .filter((w) => !NOISE.has(w))
      .join(' ');
    for (const value of [full, bare]) {
      if (value.length >= 3) out.add(value);
      for (const alias of ALIASES[value] ?? []) out.add(alias);
    }
  }
  return [...out];
}

const LANGUAGES: Record<string, string> = {
  br: 'pt',
  pt: 'pt',
  uk: 'en',
  us: 'en',
  au: 'en',
  ca: 'en',
  es: 'es',
  mx: 'es',
  latam: 'es',
  fr: 'fr',
  de: 'de',
  it: 'it',
  nl: 'nl',
  pl: 'pl',
  tr: 'tr',
};
const PREFIX =
  /^\s*[|[(]?\s*(UK|US|AR|BR|PT|ES|MX|FR|DE|IT|NL|PL|TR|AU|CA|LATAM|S8|LC)\s*[\])|:\-–]+\s*/i;
const QUALITY: [RegExp, string, number][] = [
  [/\b8k\b/, '8K', 95],
  [/\b(4k|uhd|2160p?)\b/, '4K', 90],
  [/\b(fhd|1080p?)\b/, 'FHD', 80],
  [/\b(hd|720p?)\b/, 'HD', 65],
  [/\bsd\b/, 'SD', 40],
  [/\blq\b/, 'LQ', 25],
];

export function readChannel(name: string) {
  const prefix = PREFIX.exec(name)?.[1]?.toLowerCase();
  const text = normalize(name.replace(PREFIX, ''));
  const found = QUALITY.find(([pattern]) => pattern.test(text));
  const badges = found ? [found[1]] : [];
  let rank = found?.[2] ?? 55;
  if (/\b(50|60) ?fps\b/.test(text)) {
    rank += 5;
    badges.push('50fps');
  }
  if (/\b(hevc|raw)\b/.test(text)) {
    rank += 3;
    badges.push(/\braw\b/.test(text) ? 'RAW' : 'HEVC');
  }
  const clean = name
    .replace(PREFIX, '')
    .replace(
      /[⁰⁴⁵⁶⁸ᴬᴰᴴᴷᴿᵁᵂᶠˢ]+|\b(8k|4k|uhd|fhd|hd|sd|lq|hevc|raw|h265|50fps|60fps)\b/gi,
      ''
    )
    .replace(/[\s|:\-–]+$/g, '')
    .replace(/\s{2,}/g, ' ')
    .trim();
  return {
    text,
    clean: clean || name,
    badge: prefix?.toUpperCase(),
    region: prefix,
    language: prefix ? LANGUAGES[prefix] : undefined,
    badges,
    rank,
    quality: found?.[1],
  };
}

const SPORTY =
  /\b(sports?|espn|sky|bein|dazn|premiere|sportv|cazetv|combate|arena|football|futbol|futebol|soccer|calcio|f1|formula|nba|ufc|ppv|event|eventos|match|liga|league|canal|movistar|globo|band|tnt|max)\b/;

/** Channels whose guide is worth reading for a match. */
export const sporty = (c: Channel) =>
  SPORTY.test(normalize(`${c.name} ${c.group ?? ''}`));

const WANTED_RANK = { ANY: 0, HD: 60, FHD: 75, '4K': 88 };
const BEFORE = 30 * 60_000;
const AFTER = 150 * 60_000;

export function matchChannels(
  fixture: Fixture,
  competitionName: string,
  channels: Channel[],
  guide: GuideEntry[],
  searched: ReadonlySet<string>,
  options: MatchOptions
): MatchedStream[] {
  const kickoff = Date.parse(fixture.start);
  const home = fixture.home
    ? teamTokens(fixture.home.name, fixture.home.shortName)
    : [];
  const away = fixture.away
    ? teamTokens(fixture.away.name, fixture.away.shortName)
    : [];
  const versus = !!(home.length && away.length);
  // Without two clubs, the event's own name and the competition's stand in.
  const names = versus
    ? []
    : [normalize(fixture.title), normalize(competitionName)].filter(Boolean);
  const both = (text: string) =>
    versus
      ? home.some((t) => has(text, t)) && away.some((t) => has(text, t))
      : names.some((n) => has(text, n));

  const inGuide = new Map<string, string>();
  for (const p of guide) {
    if (p.end <= kickoff - BEFORE || p.start >= kickoff + AFTER) continue;
    if (both(normalize(p.title)) && !inGuide.has(p.channelId))
      inGuide.set(p.channelId, p.title);
  }

  const official = fixture.broadcasts
    .map(normalize)
    .filter((n) => n.length > 2);
  const regional = BROADCASTERS[fixture.competition] ?? {};
  const mapped = (
    options.regions.length ? options.regions : Object.keys(regional)
  ).flatMap((r) => regional[r.toUpperCase()] ?? []);

  const out: MatchedStream[] = [];
  for (const channel of channels) {
    const read = readChannel(channel.name);
    const all = normalize(`${channel.name} ${channel.group ?? ''}`);
    let base = 0;
    let source: StreamSource | undefined;
    const programme = inGuide.get(channel.id);
    if (programme) [base, source] = [92, 'guide'];
    else if (both(read.text)) [base, source] = [versus ? 88 : 80, 'event'];
    else if (
      versus &&
      /\b(vs|v|x)\b/.test(read.text) &&
      has(all, normalize(competitionName)) &&
      [...home, ...away].some((t) => has(read.text, t))
    )
      [base, source] = [72, 'event'];
    else if (searched.has(channel.id)) [base, source] = [82, 'search'];
    else if (options.useBroadcasters) {
      if (official.some((n) => has(read.text, n)))
        [base, source] = [74, 'broadcaster'];
      else if (mapped.some((n) => has(read.text, n)))
        [base, source] = [62, 'broadcaster'];
    }
    if (!source) continue;
    const low = read.quality === 'SD' || read.quality === 'LQ';
    const score =
      base +
      (read.language && options.languages.includes(read.language) ? 8 : 0) +
      (read.region &&
      options.regions.some((r) => r.toLowerCase() === read.region)
        ? 5
        : 0) +
      read.rank / 20 +
      (channel.favourite ? 6 : 0) -
      (low ? 6 : 0);
    const confidence = Math.round(Math.min(100, Math.max(0, score)));
    if (confidence < 55) continue;
    // A feed made for this match shows whatever its language or quality.
    if (source === 'broadcaster' && read.rank < WANTED_RANK[options.minQuality])
      continue;
    out.push({
      channelId: channel.id,
      channelName: read.clean,
      rawName: channel.name,
      badge: read.badge,
      language: read.language,
      qualityBadges: read.badges,
      qualityRank: read.rank,
      source,
      programme,
      confidence,
    });
  }
  return out
    .sort(
      (a, b) =>
        b.confidence - a.confidence ||
        b.qualityRank - a.qualityRank ||
        a.channelName.localeCompare(b.channelName)
    )
    .slice(0, 40);
}
