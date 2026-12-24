import { createWerkIcon } from '@aiostreams/ui/icons';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import React from 'react';
import { Button } from '@aiostreams/ui/button';
import { Skeleton } from '@aiostreams/ui/skeleton';
import { useSession } from '@/lib/jellyfin/session';
import { useItemPages } from '@/lib/jellyfin/queries';
import {
  FAVOURITES,
  useChannelPages,
  useLiveTvShown,
  useNow,
  useSchedules,
} from '@/features/live-tv/live-tv';
import { useInView } from '@/hooks/use-in-view';
import { useSearchParam } from '@/hooks/use-search-param';
import { PageBody, PageHeader } from '@/components/shell/page';
import { FilterBar } from '@/components/filter-bar';
import { EmptyState } from '@/components/empty-state';
import { navigate, to } from '@/lib/paths';
import { SectionSwitch } from '@/components/shell/nav/sections';
import { PillTabs } from '@/components/pill-tabs';
import { MixedGrid } from '@/components/media/mixed-grid';
import { CardGrid } from '@/components/media/card-grid';
import { ChannelCard } from '@/features/live-tv/channel-card';
import { BATCH } from '@/features/live-tv/channel-list';
import { openRandom } from '@/components/media/random-pick';
import {
  SORTS,
  SortPicker,
  useSortParam,
  type SortKey,
} from '@/components/media/sort-picker';

const BiShuffle = createWerkIcon('shuffle');

const KINDS = [
  {
    value: 'Movie,Series',
    get label() {
      return t`All`;
    },
  },
  {
    value: 'Movie',
    get label() {
      return t`Movies`;
    },
  },
  {
    value: 'Series',
    get label() {
      return t`Shows`;
    },
  },
];

/* eslint-disable-next-line lingui/no-unlocalized-strings -- Jellyfin's item type */
const CHANNELS = 'TvChannel';

const FAVOURITE_SORTS: SortKey[] = ['added', 'name', 'released', 'rating'];

export function FavouritesPage({ kind }: { kind?: string }) {
  const { client } = useSession();
  const live = useLiveTvShown();
  const kinds = live
    ? [...KINDS, { value: CHANNELS, label: t`Channels` }]
    : KINDS;
  const types = kinds.find((k) => k.value === kind)?.value ?? KINDS[0].value;
  const channels = types === CHANNELS;
  const [, setKind] = useSearchParam('kind');
  const [sort, setSort] = useSortParam(FAVOURITE_SORTS, 'added');
  const pages = useItemPages('', {
    filter: 'favorite',
    types,
    recursive: true,
    enabled: !channels,
    sortBy: SORTS[sort.key],
    descending: sort.descending,
  });
  // The same list until a page changes it, for the grid to skip other renders.
  const items = React.useMemo(
    () => pages.data?.pages.flatMap((p) => p.Items ?? []) ?? [],
    [pages.data]
  );
  const sentinel = useInView<HTMLDivElement>(
    () => {
      if (pages.hasNextPage && !pages.isFetchingNextPage)
        void pages.fetchNextPage();
    },
    '800px',
    [items.length, types]
  );

  return (
    <PageBody>
      <SectionSwitch />
      <div className="space-y-6">
        <PageHeader title={<Trans>Favourites</Trans>} />
        <FilterBar
          name="favourites"
          end={
            !channels && (
              <>
                <SortPicker
                  keys={FAVOURITE_SORTS}
                  value={sort}
                  onChange={setSort}
                />
                {!!items.length && (
                  <Button
                    data-ui="random-pick"
                    size="sm"
                    intent="gray-subtle"
                    className="rounded-full"
                    leftIcon={<BiShuffle />}
                    onClick={() => openRandom({ kind: 'favourite', types })}
                  >
                    <Trans>Random pick</Trans>
                  </Button>
                )}
              </>
            )
          }
        >
          <PillTabs
            name="kind"
            options={kinds}
            value={types}
            onChange={(next) =>
              setKind(next === KINDS[0].value ? undefined : next)
            }
          />
        </FilterBar>
        {channels ? (
          <FavouriteChannels />
        ) : pages.isError ? (
          <EmptyState
            title={<Trans>Your favourites could not be read</Trans>}
            retry={() => void pages.refetch()}
          >
            <Trans>
              The server did not answer. Check the connection and try again.
            </Trans>
          </EmptyState>
        ) : (
          <>
            <div data-nav-start>
              <MixedGrid
                items={items}
                client={client}
                loading={pages.isLoading}
              />
            </div>
            {!pages.isLoading && !items.length && (
              <EmptyState
                title={<Trans>No favourites yet</Trans>}
                action={{
                  label: <Trans>Browse Discover</Trans>,
                  onClick: () => navigate(to.discover()),
                }}
              >
                <Trans>
                  Choose Add favourite on any film or show and it is kept here.
                </Trans>
              </EmptyState>
            )}
          </>
        )}
        {pages.isFetchingNextPage && (
          <Skeleton className="h-40 w-full rounded-xl" />
        )}
        <div ref={sentinel} />
      </div>
    </PageBody>
  );
}

function FavouriteChannels() {
  const pages = useChannelPages(FAVOURITES);
  const channels = React.useMemo(
    () => pages.data?.pages.flatMap((p) => p.Items ?? []) ?? [],
    [pages.data]
  );
  const batches = React.useMemo(() => {
    const ids = channels.map((c) => c.Id!);
    return Array.from({ length: Math.ceil(ids.length / BATCH) }, (_, i) =>
      ids.slice(i * BATCH, (i + 1) * BATCH)
    );
  }, [channels]);
  const schedules = useSchedules(batches);
  const now = useNow();
  const sentinel = useInView<HTMLDivElement>(
    () => {
      if (pages.hasNextPage && !pages.isFetchingNextPage)
        void pages.fetchNextPage();
    },
    '800px',
    [channels.length]
  );
  if (pages.isError)
    return (
      <EmptyState
        title={<Trans>Your favourite channels could not be read</Trans>}
        retry={() => void pages.refetch()}
      >
        <Trans>
          The server did not answer. Check the connection and try again.
        </Trans>
      </EmptyState>
    );
  return (
    <>
      <div data-nav-start>
        <CardGrid shape="wide">
          {channels.map((channel) => (
            <ChannelCard
              key={channel.Id}
              channel={channel}
              programmes={schedules.get(channel.Id!)}
              now={now}
            />
          ))}
        </CardGrid>
      </div>
      {!pages.isLoading && !channels.length && (
        <EmptyState
          title={<Trans>No favourite channels yet</Trans>}
          action={{
            label: <Trans>Open Live TV</Trans>,
            onClick: () => navigate(to.live()),
          }}
        >
          <Trans>
            Choose Add favourite on a channel in Live TV and it is kept here.
          </Trans>
        </EmptyState>
      )}
      <div ref={sentinel} />
    </>
  );
}
