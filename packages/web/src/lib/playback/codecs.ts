import type { SourceInfo } from '@/lib/jellyfin/types';

/**
 * Audio a Samsung TV's own player decodes, as Nuvio's Tizen profile lists it.
 * Anything else needs converting before it plays (DTS and TrueHD on the 2018
 * sets and later, for instance).
 */
export const TV_AUDIO: readonly string[] = ['aac', 'mp3', 'ac3', 'eac3'];

/** The codec of the audio a version starts on, if it says. */
export function defaultAudioCodec(source: SourceInfo): string | undefined {
  const streams = source.MediaStreams ?? [];
  const audio =
    streams.find(
      (s) => s.Type === 'Audio' && s.Index === source.DefaultAudioStreamIndex
    ) ?? streams.find((s) => s.Type === 'Audio');
  return audio?.Codec?.toLowerCase() ?? undefined;
}

/**
 * The items `plays` takes first, the rest after, each group in its own order:
 * a stable split, so the addons' order is otherwise kept.
 */
export function directFirst<T>(
  items: readonly T[],
  plays: (item: T) => boolean
): T[] {
  const taken: T[] = [];
  const rest: T[] = [];
  for (const item of items) (plays(item) ? taken : rest).push(item);
  return [...taken, ...rest];
}
