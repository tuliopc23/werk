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
  const rows = React.useMemo<HomeRow[]>(
    () => [
      { id: 'resume', title: t`Continue watching` },
      ...(mergeNextUp ? [] : [{ id: 'next-up', title: t`Next up` }]),
      ...(liveShown ? [{ id: 'live', title: t`Live TV` }] : []),
      ...(sports === 'home' ? [{ id: 'sports', title: t`Sports today` }] : []),
      { id: 'upcoming', title: t`Upcoming` },
      ...libraries.map((view) => ({
        id: viewRowId(view),
        title: view.Name ?? '',
        view,
      })),
    ],
    [mergeNextUp, liveShown, sports, libraries]
  );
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
