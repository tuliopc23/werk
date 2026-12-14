import React from 'react';
import { useSession } from '@/lib/jellyfin/session';
import { useItemPages, type ItemPagesOptions } from '@/lib/jellyfin/queries';
import { cardImages, cardShape, animatedPosterOf } from '@/lib/artwork/urls';
import { itemSubtitle, progressOf } from '@/lib/format';
import { useSpoilers } from '@/lib/spoilers';
import { href, itemPath } from '@/lib/paths';
import { useNear } from '@/hooks/use-in-view';
import { RANKED_SHOWN } from '@/lib/home/ranked';
import { MediaRow, SeeAll } from './media-row';
import { PosterCard } from './cards';
import { ItemMenu } from './item-menu';

export const ROW_PAGE = 20;

/**
 * A row of a parent's items, fetched and drawn once near the screen and paged
 * as it scrolls. Its cards wait too when already fetched, as most rows are out
 * of sight: only the first starts drawn, as a page opens at its top.
 */
export function ItemsRow({
  id,
  parentId,
  query,
  title,
  label,
  link,
  first,
  ranked,
}: {
  id: string;
  parentId: string;
  query?: Omit<ItemPagesOptions, 'pageSize' | 'enabled'>;
  title: string;
  label?: string | null;
  link: string;
  first: boolean;
  /** A chart, whose first cards carry their place. */
  ranked?: boolean;
}) {
  const { client } = useSession();
  const [ref, near] = useNear<HTMLElement>('400px', first);
  const pages = useItemPages(parentId, {
    ...query,
    pageSize: ROW_PAGE,
    enabled: near,
  });
  const items = React.useMemo(
    () => pages.data?.pages.flatMap((p) => p.Items ?? []) ?? [],
    [pages.data]
  );
  const landscape =
    items.length > 0 &&
    items.filter((i) => cardShape(i) === 'landscape').length > items.length / 2;
  const { hidesLength } = useSpoilers();
  // Made again only with the items, as the row renders for its paging too.
  const cards = React.useMemo(
    () =>
      near &&
      items.map((item, i) => (
        <ItemMenu key={item.Id} item={item}>
          <PosterCard
            href={href(itemPath(item))}
            shape={landscape ? 'landscape' : 'poster'}
            image={(width) =>
              cardImages(client, item, landscape ? 'landscape' : 'poster', {
                maxWidth: width,
              })
            }
            animated={animatedPosterOf(item)}
            title={item.Name ?? ''}
            subtitle={itemSubtitle(item)}
            itemType={item.Type}
            watched={item.UserData?.Played}
            favourite={item.UserData?.IsFavorite}
            unwatched={item.UserData?.UnplayedItemCount ?? undefined}
            progress={hidesLength(item) ? null : progressOf(item)}
            rank={ranked && i < RANKED_SHOWN ? i + 1 : undefined}
          />
        </ItemMenu>
      )),
    [near, items, landscape, client, hidesLength, ranked]
  );
  const { hasNextPage, isFetchingNextPage, fetchNextPage } = pages;
  const more = React.useCallback(() => {
    if (hasNextPage && !isFetchingNextPage) void fetchNextPage();
  }, [hasNextPage, isFetchingNextPage, fetchNextPage]);

  // Shown loading until fetched: the row itself must mount to come into view.
  return (
    <MediaRow
      rowRef={ref}
      id={id}
      title={
        <span className="inline-flex items-baseline gap-2">
          {title}
          {label && (
            <span className="text-sm font-normal text-[--muted]">{label}</span>
          )}
        </span>
      }
      action={<SeeAll link={link} />}
      shape={landscape ? 'wide' : 'poster'}
      loading={!near || (!pages.data && !pages.isError)}
      waiting={!near}
      loadingMore={isFetchingNextPage}
      onEndReached={more}
    >
      {cards}
    </MediaRow>
  );
}
