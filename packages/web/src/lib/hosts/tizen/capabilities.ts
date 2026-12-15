import { currentHost } from '@/lib/hosts';
import { TV_AUDIO } from '@/lib/playback/codecs';

/** Tizen's major version, from the host's system report (`5.5` reads as 5). */
export function tizenMajor(): number {
  const version = currentHost().system?.().version ?? '';
  return Number.parseInt(version, 10) || 0;
}

/**
 * Whether the TV's own player plays this audio codec without conversion.
 * Only a Samsung TV's player is judged: any other device reads as yes, and so
 * does a version whose codec is not known.
 */
export function audioDirect(codec: string | undefined): boolean {
  const host = currentHost();
  if (!codec || host.name !== 'tizen' || !host.player) return true;
  return TV_AUDIO.includes(codec);
}
