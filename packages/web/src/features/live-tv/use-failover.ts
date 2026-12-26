import React from 'react';
import { t } from '@lingui/core/macro';
import { toast } from 'sonner';
import { switchFeed } from '@/features/player/live';
import { settings, useSetting } from '@/lib/settings';
import { FeedFailover, setFeedGroups } from './failover';

let currentMode: 'auto' | 'offer' | 'off' = 'auto';

/**
 * One for the app: a switch closes the player and opens it again on the next
 * feed, and the run, with the feeds it has tried, must outlive that.
 */
const failover = new FeedFailover((to) => {
  if (currentMode === 'off') return false;
  if (currentMode === 'offer') {
    toast.info(t`This channel keeps freezing.`, {
      action: {
        label: t`Switch source`,
        onClick: () => {
          failover.commitSwitch(to);
          switchFeed(to);
        },
      },
      duration: 10_000,
    });
    return false;
  }
  if (!switchFeed(to)) return false;
  toast.info(t`That feed failed. Trying the next one.`);
  return true;
});
/** Set while the player is closed, until it opens again or is truly left. */
let leaving: ReturnType<typeof setTimeout> | null = null;
/** A player that stays closed this long was left, not reopened on a feed. */
const LEFT_MS = 1_500;

/**
 * A channel's feed that fails, or shows no picture in time, hands on to a
 * backup: another source of the same channel, or another channel showing the
 * same match. Each is tried once.
 */
export function useFeedFailover(
  itemId: string,
  error: string,
  started: boolean,
  live: boolean
) {
  const [mode] = useSetting(settings.playback.liveFailover);
  currentMode = mode;

  React.useEffect(() => {
    if (leaving) clearTimeout(leaving);
    leaving = null;
    return () => {
      failover.stop();
      // Leaving the player ends the run and the match's backups; switching
      // feeds reopens it before this fires.
      leaving = setTimeout(() => {
        leaving = null;
        failover.reset();
        setFeedGroups('match', []);
      }, LEFT_MS);
    };
  }, []);
  React.useEffect(() => {
    if (live && mode !== 'off') failover.play(itemId);
    else failover.stop();
  }, [itemId, live, mode]);
  React.useEffect(() => {
    if (live && started && mode !== 'off') failover.start();
  }, [live, started, itemId, mode]);
  React.useEffect(() => {
    if (live && error && mode !== 'off') failover.fail(itemId);
  }, [live, error, itemId, mode]);
}
