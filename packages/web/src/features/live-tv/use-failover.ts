import React from 'react';
import { t } from '@lingui/core/macro';
import { toast } from 'sonner';
import { switchFeed } from '@/features/player/live';
import { FeedFailover } from './failover';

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
  const failover = React.useMemo(
    () =>
      new FeedFailover((to) => {
        if (!switchFeed(to)) return;
        toast.info(t`That feed failed. Trying the next one.`);
      }),
    []
  );
  React.useEffect(() => {
    if (live) failover.play(itemId);
    else failover.stop();
  }, [failover, itemId, live]);
  React.useEffect(() => () => failover.stop(), [failover]);
  React.useEffect(() => {
    if (live && started) failover.start();
  }, [failover, live, started, itemId]);
  React.useEffect(() => {
    if (live && error) failover.fail(itemId);
  }, [failover, live, error, itemId]);
}
