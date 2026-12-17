// Takes a title out of the cached Continue watching list at once, and puts it
// back where it stood when the removal is undone.

import type { BaseItemDto, BaseItemDtoQueryResult } from './types';

/** A title taken out of the list, and where it stood. */
export interface Taken {
  item: BaseItemDto;
  index: number;
}

/**
 * `list` without the title, and where it stood. The same list comes back,
 * with nothing taken, when the title isn't in it.
 */
export function takeOut(
  list: BaseItemDtoQueryResult | undefined,
  itemId: string
): { list: BaseItemDtoQueryResult | undefined; taken: Taken | null } {
  const items = list?.Items;
  const index = items?.findIndex((i) => i.Id === itemId) ?? -1;
  if (!list || !items || index < 0) return { list, taken: null };
  return {
    list: {
      ...list,
      Items: items.filter((_, i) => i !== index),
      TotalRecordCount:
        list.TotalRecordCount == null
          ? list.TotalRecordCount
          : Math.max(0, list.TotalRecordCount - 1),
    },
    taken: { item: items[index], index },
  };
}

/**
 * `list` with the title back where it stood, or at the end if the list has
 * since got shorter. A list that already holds it, as after a fetch, stays.
 */
export function putBack(
  list: BaseItemDtoQueryResult | undefined,
  taken: Taken
): BaseItemDtoQueryResult | undefined {
  if (!list) return list;
  const items = list.Items ?? [];
  if (items.some((i) => i.Id === taken.item.Id)) return list;
  const at = Math.min(taken.index, items.length);
  return {
    ...list,
    Items: [...items.slice(0, at), taken.item, ...items.slice(at)],
    TotalRecordCount:
      list.TotalRecordCount == null
        ? list.TotalRecordCount
        : list.TotalRecordCount + 1,
  };
}

/** The watch state to write back when a removal is undone. */
export function resumeState(item: BaseItemDto) {
  return {
    PlaybackPositionTicks: item.UserData?.PlaybackPositionTicks ?? 0,
    PlayedPercentage: item.UserData?.PlayedPercentage,
  };
}
