import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useSession } from './session';
import { useFeature } from './server-info';
import type { BaseItemDto, BaseItemDtoQueryResult } from './types';
import { patchUserData, type UserDataChanges } from './patch-user-data';
import { useKey } from './queries';
import { putBack, resumeState, takeOut, type Taken } from './resume-list';

/** For an edit of many titles at once: everything is fetched again. */
export function useRefreshAll() {
  const queryClient = useQueryClient();
  const key = useKey();
  return () => queryClient.invalidateQueries({ queryKey: key });
}

type UserData = Partial<NonNullable<BaseItemDto['UserData']>>;

const NOT_WATCH_STATE = new Set(['playback-info', 'segments']);

/** The lists an edit moves titles into or out of. */
const MOVES = new Set([
  'item',
  'resume',
  'next-up',
  'seasons',
  'episodes',
  'activity',
  'history',
  'own-history',
  'own-total',
]);

const movesTitles = (queryKey: readonly unknown[]) =>
  MOVES.has(String(queryKey[3])) ||
  // A list filtered by watch state or favourites.
  (queryKey[3] === 'items' && !!queryKey[5]);

/** Writes the changes into what's cached, so it shows before any fetch. */
export function usePatchWatchState() {
  const queryClient = useQueryClient();
  const key = useKey();
  return (changes: UserDataChanges) => {
    if (!changes.size) return;
    queryClient.setQueriesData(
      {
        queryKey: key,
        predicate: (query) => !NOT_WATCH_STATE.has(String(query.queryKey[3])),
      },
      (data) => {
        const patched = patchUserData(data, changes);
        // Undefined leaves the query as it was, its age included.
        return patched === data ? undefined : patched;
      }
    );
  };
}

/**
 * Fetches again the lists a change moves titles between, and leaves the rest,
 * already patched or unaffected, to be fetched when next opened. Versions stay,
 * as these come during playback.
 */
export function useRefreshWatchState() {
  const queryClient = useQueryClient();
  const key = useKey();
  return () => {
    void queryClient.invalidateQueries({
      queryKey: key,
      refetchType: 'none',
      predicate: (query) =>
        !NOT_WATCH_STATE.has(String(query.queryKey[3])) &&
        !movesTitles(query.queryKey),
    });
    return queryClient.invalidateQueries({
      queryKey: key,
      predicate: (query) => movesTitles(query.queryKey),
    });
  };
}

/** Patches one title's state at once, then refreshes what that moves. */
function useEdited() {
  const queryClient = useQueryClient();
  const key = useKey();
  const patch = usePatchWatchState();
  const refreshAll = useRefreshAll();
  const refresh = useRefreshWatchState();
  return {
    patch: (itemId: string, change: UserData) =>
      patch(new Map([[itemId, change]])),
    settled: (itemId: string, failed: boolean) => {
      // A refused change is undone by fetching everything again.
      if (failed) return refreshAll();
      const all = refresh();
      const details = {
        queryKey: [...key, 'item', itemId],
        type: 'active',
      } as const;
      return queryClient.getQueryCache().find(details)
        ? queryClient.refetchQueries(details, { cancelRefetch: false })
        : all;
    },
  };
}

/** Marks as another user when the item is in that user's history. */
export function useSetPlayed() {
  const { clientFor, user } = useSession();
  const edited = useEdited();
  return useMutation({
    mutationFn: async (v: {
      itemId: string;
      played: boolean;
      userId?: string;
    }) => {
      const userId = v.userId ?? user.Id!;
      const client = await clientFor(userId);
      const path = `/UserPlayedItems/${v.itemId}`;
      return v.played
        ? client.post(path, undefined, { userId })
        : client.delete(path, { userId });
    },
    onMutate: (v) => {
      // Another profile's state isn't what's on screen.
      if (v.userId && v.userId !== user.Id) return;
      edited.patch(v.itemId, {
        Played: v.played,
        PlaybackPositionTicks: 0,
        PlayedPercentage: undefined,
      });
    },
    onSettled: (_data, error, v) => edited.settled(v.itemId, !!error),
  });
}

/**
 * Takes a title off Continue watching, out of the cached list at once, and
 * gives back what an undo needs to put it where it stood.
 */
export function useClearResume() {
  const { client, user } = useSession();
  const queryClient = useQueryClient();
  const key = useKey();
  const edited = useEdited();
  return useMutation({
    mutationFn: (item: BaseItemDto) =>
      client.post(
        `/UserItems/${item.Id}/UserData`,
        { PlaybackPositionTicks: 0 },
        { userId: user.Id }
      ),
    onMutate: async (item): Promise<Taken | null> => {
      const resumeKey = [...key, 'resume'];
      await queryClient.cancelQueries({ queryKey: resumeKey });
      let taken: Taken | null = null;
      queryClient.setQueryData<BaseItemDtoQueryResult>(resumeKey, (list) => {
        const out = takeOut(list, item.Id!);
        taken = out.taken;
        return out.list;
      });
      edited.patch(item.Id!, {
        PlaybackPositionTicks: 0,
        PlayedPercentage: undefined,
      });
      return taken;
    },
    onSettled: (_data, error, item) => edited.settled(item.Id!, !!error),
  });
}

/** Puts a title back on Continue watching, at the point it was taken off. */
export function useRestoreResume() {
  const { client, user } = useSession();
  const queryClient = useQueryClient();
  const key = useKey();
  const edited = useEdited();
  return useMutation({
    mutationFn: (v: { item: BaseItemDto; taken: Taken | null }) =>
      client.post(
        `/UserItems/${v.item.Id}/UserData`,
        { PlaybackPositionTicks: resumeState(v.item).PlaybackPositionTicks },
        { userId: user.Id }
      ),
    onMutate: async ({ item, taken }) => {
      const resumeKey = [...key, 'resume'];
      await queryClient.cancelQueries({ queryKey: resumeKey });
      if (taken)
        queryClient.setQueryData<BaseItemDtoQueryResult>(resumeKey, (list) =>
          putBack(list, taken)
        );
      edited.patch(item.Id!, resumeState(item));
    },
    onSettled: (_data, error, v) => edited.settled(v.item.Id!, !!error),
  });
}

/**
 * Marks an episode and the aired ones before it. Without the server's endpoint,
 * an earlier season with nothing watched goes as one mark, which trackers take
 * as one batch; the rest go an episode at a time.
 */
export function useSetPlayedUpTo() {
  const { client, user } = useSession();
  const refresh = useRefreshAll();
  const native = useFeature('playedUpTo');
  return useMutation({
    mutationFn: async (episode: BaseItemDto) => {
      if (native) return client.post(`/AIOStreams/PlayedUpTo/${episode.Id}`);
      const res = await client.get<BaseItemDtoQueryResult>(
        `/Shows/${episode.SeriesId}/Episodes`,
        { userId: user.Id }
      );
      const all = res.Items ?? [];
      const ts = episode.ParentIndexNumber ?? 0;
      const te = episode.IndexNumber ?? 0;
      const upTo = (e: BaseItemDto) => {
        const s = e.ParentIndexNumber;
        if (s == null || e.IndexNumber == null) return false;
        return s === ts ? e.IndexNumber <= te : ts > 0 && s > 0 && s < ts;
      };
      const aired = (e: BaseItemDto) =>
        !e.PremiereDate || Date.parse(e.PremiereDate) <= Date.now();
      const bySeason = new Map<string, BaseItemDto[]>();
      for (const e of all) {
        const key = e.SeasonId ?? '';
        bySeason.set(key, [...(bySeason.get(key) ?? []), e]);
      }
      const ids: string[] = [];
      for (const [seasonId, episodes] of bySeason) {
        const wanted = episodes.filter(
          (e) => upTo(e) && aired(e) && !e.UserData?.Played
        );
        if (!wanted.length) continue;
        const whole =
          seasonId &&
          episodes[0].ParentIndexNumber !== ts &&
          wanted.length === episodes.length;
        if (whole) ids.push(seasonId);
        else ids.push(...wanted.map((e) => e.Id!));
      }
      const queue = [...ids];
      const worker = async () => {
        for (let id = queue.shift(); id; id = queue.shift())
          await client.post(`/UserPlayedItems/${id}`, undefined, {
            userId: user.Id,
          });
      };
      await Promise.all(Array.from({ length: 4 }, worker));
    },
    onSettled: refresh,
  });
}

/**
 * Only movies, shows and channels are listed as favourites; anything else
 * already one can still be taken off.
 */
export const offersFavourite = (type: BaseItemDto['Type'], favorite: boolean) =>
  favorite || type === 'Movie' || type === 'Series' || type === 'TvChannel';

export function useSetFavorite() {
  const { client, user } = useSession();
  const edited = useEdited();
  return useMutation({
    mutationFn: (v: { itemId: string; favorite: boolean }) => {
      const path = `/UserFavoriteItems/${v.itemId}`;
      return v.favorite
        ? client.post(path, undefined, { userId: user.Id })
        : client.delete(path, { userId: user.Id });
    },
    onMutate: (v) => edited.patch(v.itemId, { IsFavorite: v.favorite }),
    onSettled: (_data, error, v) => edited.settled(v.itemId, !!error),
  });
}

export function useSetDropped() {
  const { client, user } = useSession();
  const edited = useEdited();
  return useMutation({
    // A like undrops, where clearing the rating would clear a numeric one too.
    mutationFn: (v: { itemId: string; dropped: boolean }) =>
      client.post(`/UserItems/${v.itemId}/Rating`, undefined, {
        userId: user.Id,
        Likes: !v.dropped,
      }),
    onMutate: (v) => edited.patch(v.itemId, { Likes: !v.dropped }),
    onSettled: (_data, error, v) => edited.settled(v.itemId, !!error),
  });
}

/** From 0 to 10; `null` clears it. */
export function useSetRating() {
  const { client, user } = useSession();
  const edited = useEdited();
  return useMutation({
    mutationFn: (v: { itemId: string; rating: number | null }) =>
      v.rating == null
        ? client.delete(`/UserItems/${v.itemId}/Rating`, { userId: user.Id })
        : client.post(
            `/UserItems/${v.itemId}/UserData`,
            { Rating: v.rating },
            { userId: user.Id }
          ),
    onMutate: (v) => edited.patch(v.itemId, { Rating: v.rating ?? undefined }),
    onSettled: (_data, error, v) => edited.settled(v.itemId, !!error),
  });
}

export function useClearHistory() {
  const { client } = useSession();
  const refresh = useRefreshAll();
  return useMutation({
    mutationFn: (v: { userId: string; itemKeys?: string[] }) =>
      client.post<{ cleared: number }>('/AIOStreams/History/Clear', v),
    onSettled: refresh,
  });
}
