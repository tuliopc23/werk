import type { SourceInfo } from '@/lib/jellyfin/types';

/**
 * Audio a Samsung TV's own player decodes, as Nuvio's Tizen profile lists it.
 * Anything else needs converting before it plays (DTS and TrueHD on the 2018
 * sets and later, for instance).
 */
export const TV_AUDIO: readonly string[] = ['aac', 'mp3', 'ac3', 'eac3'];

/**
 * Audio a TV can play once the packaged service converts it to AC-3 (see
 * hosts/tizen/audio-convert.ts). Without the service it stays unplayable.
 */
export const CONVERTED_AUDIO: readonly string[] = ['dts', 'truehd'];

/** The audio stream a version starts on: its default, else its first. */
function defaultAudio(source: SourceInfo) {
  const streams = source.MediaStreams ?? [];
  return (
    streams.find(
      (s) => s.Type === 'Audio' && s.Index === source.DefaultAudioStreamIndex
    ) ?? streams.find((s) => s.Type === 'Audio')
  );
}

/** The codec of the audio a version starts on, if it says. */
export function defaultAudioCodec(source: SourceInfo): string | undefined {
  return defaultAudio(source)?.Codec?.toLowerCase() ?? undefined;
}

/**
 * The position of the audio a version starts on among its audio tracks, which
 * is the track number the service reads it by. Null when there is none.
 */
export function defaultAudioOrdinal(source: SourceInfo): number | null {
  const audio = (source.MediaStreams ?? []).filter((s) => s.Type === 'Audio');
  const picked = defaultAudio(source);
  const at = picked ? audio.indexOf(picked) : -1;
  return at >= 0 ? at : null;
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
