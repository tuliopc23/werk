/** Buffering this long with nothing more arriving counts as the version failing. */
export const STALL_MS = 15_000;

/** A link gets this long to show a first frame while nothing arrives. */
export const START_MS = 30_000;

/** A player that can't say what it holds is given at least this long. */
export const UNMEASURED_STALL_MS = 45_000;

/** Waiting this long counts as failing even while the link still delivers. */
export const MAX_STALL_MS = 90_000;

/**
 * Follows one wait for the picture. Call it every `stepMs` with how much the
 * player holds, or null where it can't say; true once the wait counts as failed.
 */
export function stallWatch(quietLimitMs: number, initial: number | null) {
  let loaded = initial;
  let quietMs = 0;
  let waitedMs = 0;
  return (now: number | null, stepMs: number): boolean => {
    quietMs = now === loaded ? quietMs + stepMs : 0;
    waitedMs += stepMs;
    loaded = now;
    const limit =
      now === null ? Math.max(quietLimitMs, UNMEASURED_STALL_MS) : quietLimitMs;
    return quietMs >= limit || waitedMs >= MAX_STALL_MS;
  };
}
