import { t } from '@lingui/core/macro';
import React from 'react';
import { needsGenre, useViews } from '@/lib/jellyfin/queries';
import { useFeature } from '@/lib/jellyfin/server-info';
import { settings, useSetting } from '@/lib/settings';
import { useLiveTvShown } from '@/features/live-tv/live-tv';
import type { BaseItemDto } from '@/lib/jellyfin/types';

export interface HomeRow {
  id: string;
  title: string;
  /** The library a `view:` row lists. */
  view?: BaseItemDto;
}

export const viewRowId = (view: BaseItemDto) => `view:${view.Id}`;

/** Libraries listed before what's live; the others come after what's coming up. */
const LEADING_LIBRARIES = 2;

/**
 * The rows home can show now, in their built-in order, which the user's
 * layout arranges. `keep` says whether a row in the layout but not on offer
 * may come back, so the editor keeps its place.
 */
export function useHomeRows() {
  const views = useViews();
  const [mergeNextUp] = useSetting(settings.interface.mergeNextUp);
  const [sports] = useSetting(settings.interface.sports);
  const liveShown = useLiveTvShown(true);
  const genreRequired = useFeature('genreRequired');
  const all = views.data?.Items;
  const libraries = React.useMemo(
    () => (all ?? []).filter((view) => !genreRequired || !needsGenre(view)),
    [all, genreRequired]
  );
  // What to pick up first, two libraries, what's on now, what's coming, then the rest.
  const rows = React.useMemo<HomeRow[]>(() => {
    const libraryRows = libraries.map((view) => ({
      id: viewRowId(view),
      title: view.Name ?? '',
      view,
    }));
    return [
      { id: 'resume', title: t`Continue watching` },
      ...(mergeNextUp ? [] : [{ id: 'next-up', title: t`Next up` }]),
      ...libraryRows.slice(0, LEADING_LIBRARIES),
      ...(liveShown || sports === 'home'
        ? [{ id: 'live', title: t`Live now` }]
        : []),
      { id: 'favourites', title: t`Favourites` },
      { id: 'upcoming', title: t`Upcoming` },
      ...libraryRows.slice(LEADING_LIBRARIES),
    ];
  }, [mergeNextUp, liveShown, sports, libraries]);
  // Until the libraries load, a library row in the layout may still be there.
  const keep = React.useCallback(
    (id: string) =>
      !id.startsWith('view:') ||
      !all ||
      all.some((view) => viewRowId(view) === id),
    [all]
  );
  return {
    rows,
    keep,
    loading: views.isLoading,
    noCatalogs: views.isSuccess && !all?.length,
  };
}
