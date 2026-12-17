import { createLive, type Live } from '@/lib/live-value';
import { createFramePaceMonitor, type FramePace } from './frame-pace';
import {
  clearMeasuredTier,
  forcedTier,
  recordSlowSession,
  storedRecord,
  type TierRecord,
  type TierStore,
} from './tier-record';

/**
 * full: a browser or phone, nothing measured. lite: a TV, which starts with
 * the lite skin. constrained: a TV measured slow, which also drops the rest of
 * the effects. Mirrored to `html[data-perf]` (absent for full).
 */
export type PerfTier = 'full' | 'lite' | 'constrained';

const APP_VERSION = String(__APP_VERSION__ ?? '');

function tierOf(value: string | undefined): PerfTier {
  return value === 'constrained'
    ? 'constrained'
    : value === 'lite'
      ? 'lite'
      : 'full';
}

const tier = createLive<PerfTier>(
  tierOf(document.documentElement.dataset.perf)
);

export const perfTier: Live<PerfTier> = tier;

/** Whether the lite skin or stronger applies. */
export const lowPerf = (): boolean => tier.get() !== 'full';

function apply(next: PerfTier): void {
  tier.set(next);
  const root = document.documentElement;
  if (next === 'full') delete root.dataset.perf;
  else root.dataset.perf = next;
}

function localStore(): TierStore | null {
  try {
    return globalThis.localStorage;
  } catch {
    return null;
  }
}

let pace: FramePace | null = null;
let suspended = false;

/**
 * Starts measuring a TV that begins in the lite tier. Called once at boot on
 * TVs. A tier forced for testing is applied as it is, with no measuring.
 */
export function startFramePace(storage: TierStore | null = localStore()): void {
  if (pace || tier.get() !== 'lite') return;
  const forced = forcedTier(storage);
  if (forced) {
    apply(forced);
    return;
  }
  pace = createFramePaceMonitor({
    onSlow(lostMs) {
      apply('constrained');
      recordSlowSession(APP_VERSION, lostMs, storage);
    },
    onSteady() {
      clearMeasuredTier(storage);
    },
    shouldSample: () => !suspended && !document.hidden,
  });
}

/** Called on every key press, from the input dispatcher. */
export function notePace(): void {
  pace?.noteKey();
}

/** The stored measure for this build, for the diagnostics page. */
export function lastMeasure(): TierRecord | null {
  return storedRecord(APP_VERSION, localStore());
}

/** Pauses measuring while the TV's own player is working, so playback is not billed. */
export function setPaceSuspended(on: boolean): void {
  suspended = on;
}
