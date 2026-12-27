import React from 'react';
import { t } from '@lingui/core/macro';
import type { SourceInfo } from '@/lib/jellyfin/types';
import { settings } from '@/lib/settings';
import { appLog } from '@/lib/hosts/shell/bridge';
import { useLatest } from '@/hooks/use-latest';
import type { PlayerState } from './controller';
import { STALL_MS, START_MS, stallWatch } from './stall-watch';

const STALL_CHECK_MS = 1000;

/** Playing this long after a reopen, the next stall may reopen again. */
const HEALTHY_MS = 60_000;

/** Versions that failed for this title, until one plays. */
const failed = new Map<string, Set<string>>();

export function noteFailed(itemId: string, source: SourceInfo): void {
  const set = failed.get(itemId) ?? new Set();
  set.add(source.Id!);
  failed.set(itemId, set);
}

export function noteStarted(itemId: string): void {
  failed.delete(itemId);
}

/** The versions after `source` in the list that haven't failed here, to fail over to. */
export function nextVersions(
  itemId: string,
  versions: SourceInfo[],
  source: SourceInfo
): SourceInfo[] {
  const tried = failed.get(itemId);
  const at = versions.findIndex((v) => v.Id === source.Id);
  return versions
    .slice(at + 1)
    .filter((v) => v.Id !== source.Id && !tried?.has(v.Id!));
}

export interface Retry {
  label: string;
  run(): void;
}

export interface FailoverActions {
  positionMs(): number;
  /**
   * How much the player holds, which grows while a slow link still delivers;
   * null for a player that doesn't say.
   */
  loadedMs(): number | null;
  /** Opens the version again from `positionMs`. */
  load(positionMs: number): void;
  /** Shows `error`, offering `retry`. */
  failed(error: string, retry: Retry): void;
  /** Takes back a failure a stall showed, as the stream moves again. */
  cleared(): void;
  next(positionMs: number): Promise<boolean>;
}

export interface Failover {
  /** The version failed to play, offering `retry` when failover can't help. */
  failed(error: string, retry?: Retry): void;
}

/** Counts the wait while the page is in front, and reports one that fails. */
function useWatch(
  active: boolean,
  quietLimitMs: number,
  loadedMs: () => number | null,
  failed: () => void
) {
  const latest = useLatest({ loadedMs, failed });
  React.useEffect(() => {
    if (!active) return;
    let over = stallWatch(quietLimitMs, latest.current.loadedMs());
    const timer = setInterval(() => {
      // A browser holds back loading in a hidden tab, which is no fault of the link.
      if (document.hidden) return;
      // A big file can take longer than the limit to fill up again; opening
      // it anew would throw away what has arrived and start over.
      if (!over(latest.current.loadedMs(), STALL_CHECK_MS)) return;
      clearInterval(timer);
      latest.current.failed();
    }, STALL_CHECK_MS);
    return () => clearInterval(timer);
  }, [active, quietLimitMs, latest]);
}

/**
 * Keeps a version playing: one that fails or stalls once it has played is
 * opened again from where it stopped, and the next version plays when that
 * fails too or a version never starts. With failover off, or none left, the
 * failure shows with a way to try again.
 */
export function useFailover(
  enabled: boolean,
  startMs: number,
  state: Pick<
    PlayerState,
    'started' | 'waiting' | 'paused' | 'error' | 'blocked'
  >,
  actions: FailoverActions,
  /** False for a player in its own window, which is watched there. */
  watchStart = true
): Failover {
  const latest = useLatest({ enabled, state, actions });
  const [failover] = React.useState(() => {
    let reopened = false;
    let resumeAt = startMs;
    let stalled = false;
    const failed = (error: string, retry?: Retry) => {
      const { enabled, state, actions } = latest.current;
      const at = state.started ? actions.positionMs() : resumeAt;
      const load = () => {
        resumeAt = at;
        actions.load(at);
      };
      const fail = () =>
        actions.failed(error, retry ?? { label: t`Try again`, run: load });
      if (!enabled || !settings.failover.enabled.read()) return fail();
      if (state.started && !reopened) {
        reopened = true;
        appLog('info', `failover: opening the version again: ${error}`);
        return load();
      }
      void actions.next(at).then((moved) => moved || fail());
    };
    return {
      failed,
      stall() {
        stalled = true;
        failed(
          t({
            comment: 'Follows "Playback failed:"',
            message: 'the stream stalled',
          })
        );
      },
      neverStarted() {
        failed(
          t({
            comment: 'Follows "Playback failed:"',
            message: 'the stream did not start',
          })
        );
      },
      healthy() {
        reopened = false;
      },
      moving() {
        if (!stalled) return;
        stalled = false;
        if (latest.current.state.error) latest.current.actions.cleared();
      },
    };
  });

  const { started, waiting, paused, error, blocked } = state;
  const loadedMs = () => latest.current.actions.loadedMs();
  useWatch(
    enabled && started && waiting && !paused && !error,
    STALL_MS,
    loadedMs,
    failover.stall
  );
  useWatch(
    enabled && watchStart && !started && !paused && !error && !blocked,
    START_MS,
    loadedMs,
    failover.neverStarted
  );
  const healthy = enabled && started && !waiting && !paused && !error;
  React.useEffect(() => {
    if (!healthy) return;
    const timer = setTimeout(failover.healthy, HEALTHY_MS);
    return () => clearTimeout(timer);
  }, [failover, healthy]);
  React.useEffect(() => {
    if (!waiting) failover.moving();
  }, [failover, waiting]);

  return failover;
}
