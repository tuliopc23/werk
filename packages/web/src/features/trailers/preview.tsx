import React from 'react';
import { useReducedMotion } from 'motion/react';
import { cn } from '@aiostreams/ui/core/styling';
import { perfTier } from '@/lib/perf/tier';
import { currentHost } from '@/lib/hosts';
import { settings, useSetting, type TrailerSpot } from '@/lib/settings';
import { usePageShown } from '@/lib/page-shown';
import { usePlayback } from '@/lib/playback/session';
import { useParty } from '@/lib/party/party';
import { createLive, useLive } from '@/lib/live-value';
import { type Trailer } from '@/lib/playback/trailers';
import type { BaseItemDto } from '@/lib/jellyfin/types';

/** A trailer over the whole window hides the pages, as the player does. */
export const covering = createLive(false);

export const useTrailerCovers = () => useLive(covering);

const visibility = {
  subscribe(listener: () => void) {
    document.addEventListener('visibilitychange', listener);
    return () => document.removeEventListener('visibilitychange', listener);
  },
  get: () => document.visibilityState === 'visible',
};

const saveData = () =>
  !!(navigator as { connection?: { saveData?: boolean } }).connection?.saveData;

interface Probe {
  /** Where the trailer can play in a box of the page. */
  framed: boolean;
  /** Muting would mute the whole device. */
  ownVolume: boolean;
}

let probed: Probe | undefined;

export function probe(): Probe {
  if (probed) return probed;
  const host = currentHost();
  if (host.play) return (probed = { framed: false, ownVolume: false });
  if (!host.player) return (probed = { framed: true, ownVolume: false });
  const engine = host.player(() => {}, {});
  return (probed = {
    framed: !!engine.setFrame,
    ownVolume: !!engine.ownVolume,
  });
}

/** Whether trailers may start by themselves in `spot` at all, whatever is happening now. */
export function useTrailersAllowed(spot: TrailerSpot): boolean {
  const [on] = useSetting(settings.interface.trailer[spot]);
  const still = useReducedMotion();
  const constrained = useLive(perfTier) === 'constrained';
  // The 2020 TVs' builds keep trailers off: their one player is already
  // busy with the title, and a second stream over the cards stalls it.
  return (
    !__LEGACY_TV__ &&
    !constrained &&
    on &&
    !still &&
    !saveData() &&
    probe().framed
  );
}

/** Whether trailers may start by themselves in `spot` here and now. */
export function useTrailersOn(spot: TrailerSpot): boolean {
  const allowed = useTrailersAllowed(spot);
  const shown = usePageShown();
  const playback = usePlayback();
  const party = useParty();
  const visible = React.useSyncExternalStore(
    visibility.subscribe,
    visibility.get
  );
  return allowed && shown && visible && !playback && !party;
}

/**
 * The page's background over a trailer's box, faded out once it plays: the
 * page beneath is cut away at once, which would bare its edges.
 */
export function TrailerVeil({ shown }: { shown: boolean }) {
  return (
    <div
      className={cn(
        // A layer made as a fade starts can draw nothing for a frame.
        'absolute inset-0 bg-[--background] transition-opacity duration-500 will-change-[opacity]',
        shown && 'opacity-0'
      )}
    />
  );
}

/** Played out, failed or had nothing to play; or stopped as its spot moved or another began. */
export type TrailerEnd = 'over' | 'stopped';

export interface TrailerPreviewProps {
  item: BaseItemDto;
  /** The element whose box it fills, which must hold still. */
  spot: HTMLElement;
  /** Only what of the spot lies inside it shows. */
  within?: HTMLElement;
  radius?: number;
  /** Over the page, which draws nothing on it, as for a preview over other cards. */
  over?: boolean;
  /** Over the whole window with the player's controls, with sound. */
  full?: boolean;
  /** Fades out at its bottom and start into a background taken from artwork. */
  soft?: boolean;
  /** Whether the picture shows, so what covers it can fade. */
  onShown?: (shown: boolean, trailer: Trailer) => void;
  onEnded(end: TrailerEnd): void;
  onExitFull?: () => void;
}

/** The player it brings stays out of the app's first load. */
const Player = React.lazy(() =>
  import('./preview-player').then(
    (m) => ({ default: m.TrailerPlayer }),
    // Without its file there is just no trailer.
    () => ({ default: (_props: TrailerPreviewProps) => null })
  )
);

export function TrailerPreview(props: TrailerPreviewProps) {
  return (
    <React.Suspense fallback={null}>
      <Player {...props} />
    </React.Suspense>
  );
}
