import type { BaseItemDto } from '@/lib/jellyfin/types';

const SPORT_GENRE = /^sports?$/i;

/**
 * A recorded or on-demand sports event. How long it runs gives away extra
 * time or a short fight, and how far in you are gives away what's left.
 */
export const isReplay = (item: BaseItemDto | null | undefined): boolean =>
  !!item &&
  item.Type !== 'TvChannel' &&
  !item.IsLive &&
  (!!item.IsSports || !!item.Genres?.some((g) => SPORT_GENRE.test(g.trim())));
