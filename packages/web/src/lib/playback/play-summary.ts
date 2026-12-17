import { languageToIso6392B } from '@aiostreams/core/src/utils/languages';
import { firstInLanguages } from '@/lib/languages';
import type { SourceInfo } from '@/lib/jellyfin/types';

/* eslint-disable lingui/no-unlocalized-strings -- picture formats, named alike in every language */

/*
 * What Play is about to open, said on the button before it is pressed: how
 * much is left, and the picture and sound of the version it goes to.
 */

/** Time left to watch, or 0 when the runtime isn't known or it's nearly over. */
export function timeLeftMs(resumeMs: number, runtimeMs: number): number {
  if (!resumeMs || !runtimeMs || resumeMs >= runtimeMs) return 0;
  const left = runtimeMs - resumeMs;
  return left >= 60_000 ? left : 0;
}

const RESOLUTIONS: Record<string, string> = {
  '2160p': '4K',
  '4k': '4K',
  '1440p': '1440p',
  '1080p': '1080p',
  '720p': '720p',
  '576p': '576p',
  '480p': '480p',
};

function heightLabel(height: number | null | undefined): string | undefined {
  if (!height) return undefined;
  if (height >= 1600) return '4K';
  if (height >= 1300) return '1440p';
  if (height >= 900) return '1080p';
  if (height >= 650) return '720p';
  return `${height}p`;
}

/** The version's picture, as in `4K HDR` or `1080p`; undefined when it doesn't say. */
export function versionPicture(source: SourceInfo): string | undefined {
  const tags = source.aiostreams;
  const video = source.MediaStreams?.find((s) => s.Type === 'Video');
  const resolution =
    (tags?.resolution && RESOLUTIONS[tags.resolution.toLowerCase()]) ??
    heightLabel(video?.Height);
  const visual = (tags?.visualTags ?? []).map((v) => v.toUpperCase());
  const range = visual.some((v) => v === 'DV' || v.startsWith('DOLBY'))
    ? 'Dolby Vision'
    : visual.some((v) => v.startsWith('HDR')) ||
        (video?.VideoRange && video.VideoRange !== 'SDR')
      ? 'HDR'
      : undefined;
  if (!resolution) return range;
  return range ? `${resolution} ${range}` : resolution;
}

/** Labels for several languages or none, which say nothing about the sound. */
const NOT_ONE_LANGUAGE = new Set(['unknown', 'original', 'dubbed']);

/**
 * The language the version plays in with the user's audio languages (`codes`,
 * as `audioCodes` gives them): a code from the file's own tracks, else a
 * language its addon named. Undefined when neither says.
 */
export function versionAudio(
  source: SourceInfo,
  codes: string[]
): string | undefined {
  const tracks = (source.MediaStreams ?? []).filter(
    (s) =>
      s.Type === 'Audio' &&
      s.Language &&
      !/^(und|mul|zxx|mis)$/i.test(s.Language)
  );
  if (tracks.length) {
    const picked =
      firstInLanguages(codes, tracks, (s) => s.Language) ??
      tracks.find((s) => s.Index === source.DefaultAudioStreamIndex) ??
      tracks[0];
    return picked.Language ?? undefined;
  }
  const named = (source.aiostreams?.languages ?? []).filter(
    (l) => !NOT_ONE_LANGUAGE.has(l.toLowerCase())
  );
  if (!named.length) return undefined;
  const coded = named.map((name) => ({
    name,
    code: languageToIso6392B(name) ?? name,
  }));
  return (firstInLanguages(codes, coded, (l) => l.code) ?? coded[0]).name;
}
