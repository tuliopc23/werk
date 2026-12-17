import React from 'react';
import type { BaseItemDto } from '@/lib/jellyfin/types';
import { settings, useSetting } from '@/lib/settings';
import { isReplay } from './replay';

export { isReplay };

/**
 * The one spoiler switch: episodes not started are blurred, scores are
 * hidden, and sports replays keep their length and progress to themselves.
 */
export function useSpoilers() {
  const [hidden, setHidden] = useSetting(settings.interface.spoilers);
  return React.useMemo(
    () => ({
      hidden,
      setHidden,
      /** Whether this item's length and progress stay hidden. */
      hidesLength: (item: BaseItemDto | null | undefined) =>
        hidden && isReplay(item),
    }),
    [hidden, setHidden]
  );
}

/** The old separate score switch, carried over into the one switch once. */
export function useFoldedSpoilerSwitch() {
  const [, setHidden] = useSetting(settings.interface.spoilers);
  const [scores, setScores] = useSetting(settings.interface.sportsHideScores);
  React.useEffect(() => {
    if (!scores) return;
    setHidden(true);
    setScores(false);
  }, [scores, setHidden, setScores]);
}
