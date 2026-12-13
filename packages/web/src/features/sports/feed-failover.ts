import React from 'react';
import { toast } from 'sonner';
import { t } from '@lingui/core/macro';
import { matchFeeds } from '@/features/live-tv/live-tv';
import type { Zap } from '@/features/player/live';

/** How long a feed may take to show a picture. */
const STALL_MS = 15_000;

/** A match's feed that fails or never starts hands on to the next one, once each. */
export function useFeedFailover(
  itemId: string,
  error: string,
  started: boolean,
  zap: Zap | undefined
) {
  const [stalled, setStalled] = React.useState('');
  React.useEffect(() => {
    if (started) return;
    const timer = window.setTimeout(() => setStalled(itemId), STALL_MS);
    return () => window.clearTimeout(timer);
  }, [itemId, started]);

  const failed = !!error || (!started && stalled === itemId);
  React.useEffect(() => {
    if (!failed || !matchFeeds.has(itemId) || !zap?.step) return;
    matchFeeds.delete(itemId);
    const at = zap.lineup.findIndex((c) => c.Id === itemId);
    const next = zap.lineup.slice(at + 1).find((c) => matchFeeds.has(c.Id!));
    if (!next) return;
    toast.info(t`That feed failed. Trying the next one.`);
    zap.play(next);
  }, [itemId, failed, zap]);
}
