import React from 'react';
import { t } from '@lingui/core/macro';
import { toast } from 'sonner';
import { switchFeed } from '@/features/player/live';
import { FeedFailover, setFeedGroups } from './failover';

/**
 * One for the app: a switch closes the player and opens it again on the next
 * feed, and the run, with the feeds it has tried, must outlive that.
 */
const failover = new FeedFailover((to) => {
  if (!switchFeed(to)) return;
  toast.info(t`That feed failed. Trying the next one.`);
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
    if (live) failover.play(itemId);
    else failover.stop();
  }, [itemId, live]);
  React.useEffect(() => {
    if (live && started) failover.start();
  }, [live, started, itemId]);
  React.useEffect(() => {
    if (live && error) failover.fail(itemId);
  }, [live, error, itemId]);
}
