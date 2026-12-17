import type { BaseItemDto } from '@/lib/jellyfin/types';

/* eslint-disable lingui/no-unlocalized-strings -- channel name markers, not text */

/** Words that tell feeds of one channel apart without making it another channel. */
const FEED_WORDS =
  /\b(?:f?hd|uhd|sd|hq|[48]k|\d{3,4}[pi]|hevc|h\.?26[45]|avc|\d{2}\s?fps|backup|alt(?:ernative)?|feed\s?\d*|mirror|source\s?\d*|server\s?\d*)\b/gi;

/** A bracketed part holding nothing but such words. */
const FEED_BRACKETS = /[([{]\s*[^)\]}]*[)\]}]/g;

/**
 * What a channel is called with its quality and feed markers left out, so
 * `ESPN HD [BR]` and `ESPN FHD (backup) [BR]` are one channel, while
 * `ESPN [US]` or `Sky Sports +1` stay apart.
 */
export function channelKey(name: string): string {
  const plain = name
    .normalize('NFKD')
    .replace(/[̀-ͯ]/g, '')
    .toLowerCase()
    .replace(/\+/g, ' plus ');
  const brackets = plain.replace(FEED_BRACKETS, (part) =>
    part.replace(FEED_WORDS, '').replace(/[^a-z0-9]/g, '') ? part : ' '
  );
  return brackets
    .replace(FEED_WORDS, ' ')
    .replace(/[^a-z0-9]+/g, ' ')
    .trim();
}

export interface Lineup {
  channels: BaseItemDto[];
  /** The other feeds of a channel shown once, by the one shown, best first. */
  backups: Map<string, BaseItemDto[]>;
  /** Channels left out as another's backup. */
  merged: number;
}

const favourite = (channel: BaseItemDto) => !!channel.UserData?.IsFavorite;

/**
 * Channels as the live page lists them: the group's favourites first, where
 * given, and feeds of one channel shown once, a favourite one in front.
 */
export function arrangeLineup(
  channels: readonly BaseItemDto[],
  opts: { favourites?: readonly BaseItemDto[]; merge: boolean }
): Lineup {
  const seen = new Set<string>();
  const ordered: BaseItemDto[] = [];
  for (const channel of [...(opts.favourites ?? []), ...channels]) {
    if (!channel.Id || seen.has(channel.Id)) continue;
    seen.add(channel.Id);
    ordered.push(channel);
  }
  if (!opts.merge) return { channels: ordered, backups: new Map(), merged: 0 };

  const byKey = new Map<string, BaseItemDto[]>();
  const keys: string[] = [];
  for (const channel of ordered) {
    const key = channelKey(channel.Name ?? '') || `id:${channel.Id}`;
    const feeds = byKey.get(key);
    if (feeds) feeds.push(channel);
    else {
      byKey.set(key, [channel]);
      keys.push(key);
    }
  }
  const out: BaseItemDto[] = [];
  const backups = new Map<string, BaseItemDto[]>();
  for (const key of keys) {
    const feeds = byKey.get(key)!;
    const main = feeds.find(favourite) ?? feeds[0];
    out.push(main);
    if (feeds.length > 1)
      backups.set(
        main.Id!,
        feeds.filter((c) => c !== main)
      );
  }
  return { channels: out, backups, merged: ordered.length - out.length };
}

/** The feed groups a lineup's backups make, its shown channel first. */
export const feedGroupsOf = (lineup: Lineup): string[][] =>
  [...lineup.backups].map(([id, rest]) => [id, ...rest.map((c) => c.Id!)]);

/** A channel shown, or one of its backups, has this number. */
export const hasNumber = (
  lineup: Lineup,
  channel: BaseItemDto,
  number: string
) =>
  channel.ChannelNumber === number ||
  !!lineup.backups.get(channel.Id!)?.some((c) => c.ChannelNumber === number);
