import { t } from '@lingui/core/macro';
import React from 'react';
import { toast } from 'sonner';
import { useLatest } from '@/hooks/use-latest';
import { useLive } from '@/lib/live-value';
import type { PlayerController } from '@/lib/playback/controller';
import {
  fadeShare,
  SLEEP_FADE_MS,
  SLEEP_OFF,
  sleepOnStart,
  sleepTimer,
} from '@/lib/playback/sleep-timer';

/** How often the fade steps the volume down. */
const FADE_STEP_MS = 250;

/**
 * Runs the sleep timer against this player: the sound fades over the last
 * seconds, then playback pauses and the volume goes back to where it was.
 * Mounted with the player wherever it shows, the mini player included.
 */
export function useSleepTimer(player: PlayerController) {
  const timer = useLive(sleepTimer);
  const latest = useLatest({ player });
  React.useEffect(() => {
    const now = sleepTimer.get();
    const kept = sleepOnStart(now);
    if (kept !== now) sleepTimer.set(kept);
  }, []);
  React.useEffect(() => {
    if (timer.kind !== 'at') return;
    let before: number | null = null;
    let wait = 0;
    const restore = () => {
      if (before === null) return;
      latest.current.player.fadeVolume(before);
      before = null;
    };
    const tick = () => {
      const { player } = latest.current;
      const left = timer.endsAt - Date.now();
      if (left <= 0) {
        if (!player.state.paused) player.setPaused(true);
        restore();
        sleepTimer.set(SLEEP_OFF);
        toast(t`Paused by the sleep timer`);
        return;
      }
      // A player in its own window keeps its own volume.
      // A muted player has nothing to fade.
      if (
        left <= SLEEP_FADE_MS &&
        !player.external &&
        !player.state.paused &&
        !player.state.muted
      ) {
        before ??= player.state.volume;
        player.fadeVolume(before * fadeShare(left));
      } else restore();
      wait = window.setTimeout(
        tick,
        left > SLEEP_FADE_MS ? left - SLEEP_FADE_MS : FADE_STEP_MS
      );
    };
    tick();
    return () => {
      window.clearTimeout(wait);
      restore();
    };
  }, [timer, latest]);
}
