/**
 * What a TV's measured tier remembers between launches. One slow session only
 * demotes that session: the tier sticks once two sessions in a row were slow,
 * and even then the TV is measured again after a week. A session that holds
 * its frame rate clears the record. Mirrors the boot check in index.html.
 */

export const TIER_KEY = 'werk-tv-tier';
/** Set by hand on a TV to test a tier: 'lite' or 'constrained'. */
export const FORCED_TIER_KEY = 'werk-debug-tv-tier';
export const CONFIRMING_SLOW_SESSIONS = 2;
export const RECHECK_AFTER_MS = 7 * 24 * 60 * 60 * 1000;

export interface TierStore {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export interface TierRecord {
  tier: 'constrained';
  appVersion: string;
  lostMs: number;
  at: number;
  slowSessions: number;
}

function readRecord(
  storage: TierStore | null | undefined,
  appVersion: string
): TierRecord | null {
  try {
    const stored = JSON.parse(storage?.getItem(TIER_KEY) || 'null');
    // A new build may be lighter, so it is measured again.
    return stored?.tier === 'constrained' && stored.appVersion === appVersion
      ? (stored as TierRecord)
      : null;
  } catch {
    return null;
  }
}

/** This build's stored measure, slow or not yet confirmed, for the diagnostics page. */
export function storedRecord(
  appVersion: string,
  storage: TierStore | null | undefined
): TierRecord | null {
  return readRecord(storage, appVersion);
}

/** 'constrained' when this build was measured slow in confirming sessions recently. */
export function measuredTier(
  appVersion: string,
  storage: TierStore | null | undefined,
  now: number = Date.now()
): 'constrained' | null {
  const stored = readRecord(storage, appVersion);
  if (!stored) return null;
  // Records written before sessions were counted read as one slow session.
  const slowSessions = Number(stored.slowSessions) || 1;
  return slowSessions >= CONFIRMING_SLOW_SESSIONS &&
    now - Number(stored.at || 0) < RECHECK_AFTER_MS
    ? 'constrained'
    : null;
}

export function recordSlowSession(
  appVersion: string,
  lostMs: number,
  storage: TierStore | null | undefined,
  now: number = Date.now()
): void {
  const previous = readRecord(storage, appVersion);
  const slowSessions =
    (Number(previous?.slowSessions) || (previous ? 1 : 0)) + 1;
  try {
    storage?.setItem(
      TIER_KEY,
      JSON.stringify({
        tier: 'constrained',
        appVersion,
        lostMs,
        at: now,
        slowSessions,
      } satisfies TierRecord)
    );
  } catch {
    // Without storage the TV is measured again next launch.
  }
}

export function clearMeasuredTier(storage: TierStore | null | undefined): void {
  try {
    storage?.removeItem(TIER_KEY);
  } catch {
    // Nothing stored means nothing to clear.
  }
}

/** The tier a person forced for testing, if any. */
export function forcedTier(
  storage: TierStore | null | undefined
): 'lite' | 'constrained' | null {
  try {
    const value = storage?.getItem(FORCED_TIER_KEY);
    return value === 'lite' || value === 'constrained' ? value : null;
  } catch {
    return null;
  }
}
