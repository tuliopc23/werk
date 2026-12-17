import { currentHost } from '@/lib/hosts';
import { CONVERTED_AUDIO, TV_AUDIO } from '@/lib/playback/codecs';
import { audioServiceReady } from './audio-convert';

/** Tizen's major version, from the host's system report (`5.5` reads as 5). */
export function tizenMajor(): number {
  const version = currentHost().system?.().version ?? '';
  return Number.parseInt(version, 10) || 0;
}

/**
 * Whether the TV's own player plays this audio codec. A codec it can't play
 * still plays when the packaged service converts it, once that service answers.
 * Only a Samsung TV's player is judged: any other device reads as yes, and so
 * does a version whose codec is not known.
 */
export function audioDirect(codec: string | undefined): boolean {
  const host = currentHost();
  if (!codec || host.name !== 'tizen' || !host.player) return true;
  if (TV_AUDIO.includes(codec)) return true;
  return CONVERTED_AUDIO.includes(codec) && audioServiceReady();
}
