// The sleep timer: playback pauses after a set time, or stops at the end of
// what's playing. It lives outside the player, so it carries on from one
// episode to the next.

import { createLive } from '@/lib/live-value';

export type SleepTimer =
  | { kind: 'off' }
  /** Pauses at `endsAt`, a time in ms since the epoch, `minutes` after it was set. */
  | { kind: 'at'; endsAt: number; minutes: number }
  /** Stops when what's playing ends, instead of playing on. */
  | { kind: 'end' };

export const SLEEP_OFF: SleepTimer = { kind: 'off' };

/** The lengths offered, in minutes. */
export const SLEEP_MINUTES = [15, 30, 45, 60, 90] as const;

/** How long the sound fades before the pause, so it doesn't wake anyone. */
export const SLEEP_FADE_MS = 10_000;

export const sleepTimer = createLive<SleepTimer>(SLEEP_OFF);

export function sleepIn(minutes: number, now = Date.now()): SleepTimer {
  return { kind: 'at', endsAt: now + minutes * 60_000, minutes };
}

/** Time left on a running timer; null when none runs to a time. */
export function sleepLeftMs(
  timer: SleepTimer,
  now = Date.now()
): number | null {
  return timer.kind === 'at' ? Math.max(0, timer.endsAt - now) : null;
}

/**
 * What a player should do about the timer as it comes up: a time already
 * past when no player was there to pause is let go, rather than pausing the
 * next title the moment it starts.
 */
export function sleepOnStart(timer: SleepTimer, now = Date.now()): SleepTimer {
  return timer.kind === 'at' && timer.endsAt <= now ? SLEEP_OFF : timer;
}

/** The share of the volume to keep while the sound fades out before the pause. */
export function fadeShare(leftMs: number): number {
  if (leftMs >= SLEEP_FADE_MS) return 1;
  return Math.max(0, leftMs / SLEEP_FADE_MS);
}

/** At the end of a title: whether the timer stops it here, which uses it up. */
export function stopsAtEnd(): boolean {
  if (sleepTimer.get().kind !== 'end') return false;
  sleepTimer.set(SLEEP_OFF);
  return true;
}
