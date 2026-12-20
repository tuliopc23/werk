import type { SourceInfo } from '@/lib/jellyfin/types';
import { iso6392ToIso6391 } from '@aiostreams/core/src/utils/languages';
import { firstInLanguages, languageCode } from '@/lib/languages';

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

/** Languages that say nothing about a track. */
const NO_LANGUAGE = new Set(['', 'und', 'unk', 'zxx']);

/**
 * The audio track the user's languages pick, wherever the server's default
 * sits: its place among the audio tracks and its codec. A dub the server
 * marked default must not be converted (or picked) over the track the user
 * asked for. Null when no named language matches any track.
 */
export function preferredAudio(
  source: SourceInfo,
  codes: readonly string[]
): { ordinal: number; codec: string | undefined } | null {
  const audio = (source.MediaStreams ?? []).filter((s) => s.Type === 'Audio');
  const named = audio.filter(
    (s) => !NO_LANGUAGE.has((s.Language ?? '').toLowerCase())
  );
  // Jellyfin's codes (`por`) and a tag (`pt-BR`) name the same language
  // without either helper alone seeing it, so match on the code too.
  const primary = (tag: string) => {
    const base = tag.toLowerCase().split(/[-_]/)[0];
    return iso6392ToIso6391(base) ?? base;
  };
  const picked =
    firstInLanguages([...codes], named, (s) => s.Language) ??
    codes
      .map((code) =>
        named.find(
          (s) =>
            languageCode(code) === languageCode(s.Language!) ||
            primary(code) === primary(s.Language!)
        )
      )
      .find(Boolean);
  if (!picked) return null;
  return {
    ordinal: audio.indexOf(picked),
    codec: picked.Codec?.toLowerCase() ?? undefined,
  };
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
