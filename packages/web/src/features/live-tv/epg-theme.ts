import type { BaseItemDto } from '@/lib/jellyfin/types';

export type EpgTone = 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9;

export interface ChannelMeta {
  /** Cleaned display name without noisy quality/feed suffixes or prefix codes. */
  name: string;
  /** Extracted feed/quality badges (e.g. '4K', 'FHD', 'RAW', 'MULTI'). */
  badges: string[];
  /** Optional short region/country prefix (e.g. 'UK', 'FR', 'BR', 'TR'). */
  region?: string;
}

const GENRE_RULES: Array<[RegExp, EpgTone]> = [
  [
    /\b(sport|sports|football|soccer|futebol|nba|nfl|f1|formula|ufc|tennis|golf|espn|sky sport|dazn|premier|champions|match|race|racing)\b/i,
    0,
  ],
  [
    /\b(news|notícia|noticia|jornal|info|cnn|bbc news|sky news|bloomberg|cnbc|al jazeera|24h)\b/i,
    1,
  ],
  [
    /\b(movie|movies|film|films|cinema|filme|filmes|hbo|telecine|tcm|amc|showtime|starz)\b/i,
    2,
  ],
  [
    /\b(series|série|serie|drama|thriller|crime|mystery|comedy|comédia|sitcom|fx|syfy|alibi)\b/i,
    3,
  ],
  [
    /\b(kids|children|cartoon|animation|infantil|cbbc|disney|nick|boomerang|family|família)\b/i,
    4,
  ],
  [
    /\b(doc|documentary|documentário|nature|science|history|discovery|nat geo|arte|animal)\b/i,
    5,
  ],
  [/\b(music|música|mtv|concert|arts|culture|opera|jazz|hits)\b/i, 6],
  [
    /\b(reality|talk|variety|lifestyle|food|cooking|bake|travel|home|entertainment)\b/i,
    7,
  ],
  [/\b(live|event|ppv|box office|special)\b/i, 8],
];

const REGION_RE = /^(?:\[|\(|)?\s*([A-Z]{2})\s*(?:\]|\)|:|\|)\s+/;
const QUALITY_RE =
  /\b(4K|UHD|FHD|HD|SD|RAW|HEVC|H\.?265|MULTI|HDR|DOLBY|50FPS|60FPS|1080P|720P)\b/gi;
const NOISE_SUFFIX_RE = /\s*(?:[-|/:]+)\s*$/;

function hashString(input: string): number {
  let h = 2166136261;
  for (let i = 0; i < input.length; i++) {
    h ^= input.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return Math.abs(h);
}

/**
 * Picks a deterministic EPG color tone (`0..9`).
 * Prefers programme genres/title keywords so related shows group visually,
 * falling back to a stable channel-name hash so every channel keeps its own identity.
 */
export function epgToneOf(
  programme?: BaseItemDto | null,
  channel?: BaseItemDto | null
): EpgTone {
  const haystack = [
    ...(programme?.Genres ?? []),
    programme?.Name ?? '',
    channel?.Name ?? '',
  ]
    .filter(Boolean)
    .join(' ');
  for (const [pattern, tone] of GENRE_RULES) {
    if (pattern.test(haystack)) return tone;
  }
  const seed = channel?.Name || programme?.Name || '';
  return (hashString(seed) % 10) as EpgTone;
}

/** Returns a stable channel-only color tone for logo monogram tiles. */
export function channelToneOf(channel?: BaseItemDto | null): EpgTone {
  const seed = channel?.Name || channel?.Id || '';
  return (hashString(seed) % 10) as EpgTone;
}

/** Splits raw IPTV channel names into a clean title, optional region code, and feed badges. */
export function splitChannelMeta(rawName?: string | null): ChannelMeta {
  const original = (rawName ?? '').trim();
  if (!original) return { name: '', badges: [] };

  let working = original;
  let region: string | undefined;
  const regionMatch = REGION_RE.exec(working);
  if (regionMatch) {
    region = regionMatch[1];
    working = working.slice(regionMatch[0].length);
  }

  const seen = new Set<string>();
  const badges: string[] = [];
  working = working.replace(QUALITY_RE, (token) => {
    const normalized = token.toUpperCase().replace(/^H\.?265$/, 'HEVC');
    if (!seen.has(normalized) && badges.length < 3) {
      seen.add(normalized);
      badges.push(normalized);
    }
    return '';
  });

  working = working
    .replace(/[()[\]]/g, ' ')
    .replace(/\s{2,}/g, ' ')
    .replace(NOISE_SUFFIX_RE, '')
    .trim();

  return {
    name: working || original,
    badges,
    region,
  };
}

/** Compact 2–3 character monogram for channels without a usable logo. */
export function channelMonogram(rawName?: string | null): string {
  const { name } = splitChannelMeta(rawName);
  const words = name
    .replace(/[^A-Za-z0-9\s]/g, ' ')
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (!words.length) return 'TV';
  if (words.length === 1) return words[0].slice(0, 3).toUpperCase();
  return (
    words[0][0] +
    (words[1][0] ?? '') +
    (words[2]?.[0] ?? '')
  ).toUpperCase();
}
