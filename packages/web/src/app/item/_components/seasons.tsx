import { createWerkIcon } from '@aiostreams/ui/icons';
import React from 'react';
import { plural, t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import { Button } from '@aiostreams/ui/button';
import { Modal } from '@aiostreams/ui/modal';
import { useMediaQuery } from '@aiostreams/ui/hooks/media-query';
import { currentHost } from '@/lib/hosts';
import { useEpisodes, useSeasons, openingSeason } from '@/lib/jellyfin/queries';
import { isUnaired } from '@/lib/format';
import { navigate, to } from '@/lib/paths';
import { settings, useSetting } from '@/lib/settings';
import { MediaRow } from '@/components/media/media-row';
import {
  EpisodeCard,
  EpisodeList,
  EpisodeListSkeleton,
  upToIndex,
} from '@/components/media/episodes';
import { SeasonPills } from '@/components/media/season-pills';
import { RatingButton } from './rating';
import type { BaseItemDto } from '@/lib/jellyfin/types';
import { navWait } from '@/lib/input';
import { Section } from './section';

const BiChevronRight = createWerkIcon('chevron_right');

export const Seasons = React.memo(function Seasons({
  series,
  initialSeasonId,
  focusEpisodeId,
  onSeason,
}: {
  series: BaseItemDto;
  initialSeasonId?: string;
  focusEpisodeId?: string;
  onSeason: (season: BaseItemDto | undefined) => void;
}) {
  const [layoutPref] = useSetting(settings.interface.episodeLayout);
  const wide = useMediaQuery('(min-width: 1024px)');
  const layout = layoutPref === 'auto' ? (wide ? 'row' : 'list') : layoutPref;
  const seasons = useSeasons(series.Id!, true);
  const list = React.useMemo(() => seasons.data?.Items ?? [], [seasons.data]);
  const [chosen, setChosen] = React.useState(initialSeasonId);
  const fallback = React.useMemo(() => openingSeason(list)?.Id, [list]);
  // Waits for the server's answer, so a saved copy of the list doesn't pick it.
  const settled = !seasons.isFetching;
  React.useEffect(() => {
    if (!chosen && settled && fallback) setChosen(fallback);
  }, [chosen, settled, fallback]);
  const seasonId = chosen ?? fallback;
  const pick = React.useCallback(
    (id: string) => {
      setChosen(id);
      navigate(`${to.item(series.Id!)}?season=${id}`, {
        replace: true,
        keepScroll: true,
      });
    },
    [series.Id]
  );
  const season = list.find((s) => s.Id === seasonId);
  React.useEffect(() => onSeason(season), [season, onSeason]);
  React.useEffect(() => () => onSeason(undefined), [onSeason]);
  // A show of one season is rated as the show, as is any show on a TV.
  const rateSeason =
    !currentHost().tv &&
    list.filter((s) => (s.IndexNumber ?? 0) > 0).length > 1;
  const episodes = useEpisodes(series.Id!, seasonId);
  const items = episodes.data?.Items ?? [];
  const loading = seasons.isLoading || episodes.isLoading;
  const summary = seasonSummary(season, items);
  const summaryLine = (summary || (rateSeason && season)) && (
    <p
      data-ui="season-summary"
      className="flex flex-wrap items-center gap-x-2 text-sm text-[--muted]"
    >
      {summary}
      {summary && rateSeason && season && <span aria-hidden>·</span>}
      {rateSeason && season && (
        <RatingButton item={season} label={t`Rate season`} inline />
      )}
    </p>
  );
  const focusIndex = focusEpisodeId
    ? items.findIndex((e) => e.Id === focusEpisodeId)
    : -1;

  const focused = React.useRef<HTMLDivElement>(null);
  React.useEffect(() => {
    if (episodes.data && focusEpisodeId) {
      focused.current?.scrollIntoView({
        behavior: __LEGACY_TV__ ? 'auto' : 'smooth',
        block: 'center',
      });
    }
  }, [episodes.data, focusEpisodeId]);

  return (
    <Section name="episodes" title={t`Episodes`}>
      <SeasonPills seasons={list} selected={seasonId} onSelect={pick} />
      {season?.Overview && (
        <p
          data-ui="season-overview"
          className="max-w-3xl select-text text-sm text-gray-300"
        >
          {season.Overview}
        </p>
      )}
      {layout === 'list' && summaryLine}
      {layout === 'row' ? (
        loading ? (
          <div ref={navWait}>
            <MediaRow key="loading" shape="wide" loading />
          </div>
        ) : (
          <div ref={focusIndex >= 0 ? focused : undefined}>
            <MediaRow
              key={seasonId}
              id={`episodes:${seasonId}`}
              shape="wide"
              startIndex={focusIndex >= 0 ? focusIndex : upToIndex(items)}
              header={summaryLine}
              action={
                summary &&
                items.length > 1 && (
                  <AllEpisodes
                    title={season?.Name ?? t`Episodes`}
                    summary={summary}
                    episodes={items}
                  />
                )
              }
            >
              {items.map((episode) => (
                <EpisodeCard
                  key={episode.Id}
                  episode={episode}
                  highlighted={episode.Id === focusEpisodeId}
                />
              ))}
            </MediaRow>
          </div>
        )
      ) : loading ? (
        <div ref={navWait}>
          <EpisodeListSkeleton columns />
        </div>
      ) : (
        <EpisodeList
          episodes={items}
          highlightId={focusEpisodeId}
          anchorId={focusEpisodeId}
          anchorRef={focused}
          columns
        />
      )}
    </Section>
  );
});

function AllEpisodes({
  title,
  summary,
  episodes,
}: {
  title: string;
  summary: string;
  episodes: BaseItemDto[];
}) {
  const target = React.useRef<HTMLDivElement>(null);
  return (
    <Modal
      data-ui="dialog"
      data-name="all-episodes"
      trigger={
        <Button
          size="sm"
          intent="gray-outline"
          className="flex-none rounded-full"
          rightIcon={<BiChevronRight className="rtl:-scale-x-100" />}
          iconSpacing="0.25rem"
        >
          <Trans>All episodes</Trans>
        </Button>
      }
      title={title}
      description={summary}
      contentClass="max-w-3xl"
      onOpenAutoFocus={(e) => {
        e.preventDefault();
        target.current?.scrollIntoView({ block: 'center' });
      }}
    >
      <EpisodeList
        episodes={episodes}
        anchorId={episodes[upToIndex(episodes)]?.Id}
        anchorRef={target}
      />
    </Modal>
  );
}

function seasonSummary(
  season: BaseItemDto | undefined,
  episodes: BaseItemDto[]
): string | null {
  if (!season || !episodes.length) return null;
  const first = episodes.find((e) => e.PremiereDate)?.PremiereDate;
  // A season without its own year carries the show's.
  const year = first ? new Date(first).getFullYear() : season.ProductionYear;
  const episodeCount = episodes.length;
  const unairedCount = episodes.filter(isUnaired).length;
  return [
    year,
    plural(episodeCount, { one: '# episode', other: '# episodes' }),
    unairedCount
      ? plural(unairedCount, { one: '# unaired', other: '# unaired' })
      : null,
  ]
    .filter(Boolean)
    .join(' · ');
}
