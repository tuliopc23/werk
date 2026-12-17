import React from 'react';
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { cachedFetcher } from '@aiostreams/core/src/sports/fetcher';
import {
  sportsService,
  type SportsService,
} from '@aiostreams/core/src/sports/service';
import {
  matchChannels,
  sporty,
  teamTokens,
  type Channel,
} from '@aiostreams/core/src/sports/matcher';
import { competition } from '@aiostreams/core/src/sports/catalog';
import type {
  Fixture,
  Hub,
  MatchDetail,
  MatchedStream,
  StandingGroup,
  Team,
  TeamDetail,
} from '@aiostreams/core/src/sports/types';
import { usePageShown } from '@/lib/page-shown';
import { useSession } from '@/lib/jellyfin/session';
import { useKey, useLiveTvView } from '@/lib/jellyfin/queries';
import type { JellyfinClient } from '@/lib/jellyfin/client';
import type { BaseItemDto, BaseItemDtoQueryResult } from '@/lib/jellyfin/types';
import { settings, useSetting } from '@/lib/settings';

/*
 * Werk's own server answers the sports routes, once for every device. Any
 * other server has none, so the app asks ESPN itself.
 */
const direct = sportsService(
  cachedFetcher(async (url) => {
    const res = await fetch(url);
    if (!res.ok) throw new Error(String(res.status));
    return res.json();
  })
);

function served(client: JellyfinClient): SportsService {
  const base = (key: string) => `/Werk/Sports/Competitions/${key}`;
  return {
    hub: (keys, date, tz) =>
      client.get<Hub>('/Werk/Sports/Hub', { leagues: keys, date, tz }),
    matches: (key, month) =>
      client.get<Fixture[]>(`${base(key)}/Matches`, { month }),
    standings: (key) => client.get<StandingGroup[]>(`${base(key)}/Standings`),
    teams: (key) => client.get<Team[]>(`${base(key)}/Teams`),
    team: (key, id) =>
      client.get<TeamDetail>(`/Werk/Sports/Teams/${key}/${id}`),
    match: (key, id, date) =>
      client.get<MatchDetail>(`/Werk/Sports/Matches/${key}/${id}`, { date }),
  };
}

const sources = new Map<string, Promise<SportsService>>();

function sourceFor(client: JellyfinClient): Promise<SportsService> {
  let found = sources.get(client.base);
  if (!found) {
    found = client
      .get<{ competitions?: unknown[] }>('/Werk/Sports/Catalog')
      .then(
        (answer) =>
          Array.isArray(answer?.competitions) ? served(client) : direct,
        () => direct
      );
    sources.set(client.base, found);
  }
  return found;
}

function useSports<T>(
  key: readonly unknown[],
  ask: (service: SportsService) => Promise<T>,
  opts: {
    stale?: number;
    poll?: (data: T | undefined) => number | false;
    enabled?: boolean;
    /** Kept between launches, so it shows at once. */
    saved?: boolean;
  } = {}
) {
  const { client } = useSession();
  // A page kept hidden stops asking, and catches up when it shows again.
  const shown = usePageShown();
  return useQuery({
    subscribed: shown,
    // Scores move while the app is away.
    refetchOnWindowFocus: false,
    queryKey: ['sports', client.base, ...key],
    meta: opts.saved ? { cache: 'home' } : undefined,
    queryFn: async () => ask(await sourceFor(client)),
    staleTime: opts.stale ?? 60_000,
    refetchInterval: (query) =>
      opts.poll?.(query.state.data as T | undefined) ?? false,
    placeholderData: keepPreviousData,
    enabled: opts.enabled ?? true,
    retry: 1,
  });
}

export const isLive = (f: Fixture | undefined) =>
  f?.status === 'live' || f?.status === 'halftime';

const POLL_MS = 30_000;

export function useHub(
  date: string,
  leagues: readonly string[],
  enabled = true
) {
  const tz = new Date().getTimezoneOffset();
  return useSports(
    ['hub', date, leagues.join()],
    (s) => s.hub([...leagues], date, tz),
    {
      stale: 30_000,
      saved: true,
      poll: (hub) => (hub?.live ? POLL_MS : false),
      enabled,
    }
  );
}

export const useMatches = (league: string, month: string) =>
  useSports(['matches', league, month], (s) => s.matches(league, month), {
    poll: (list) => (list?.some(isLive) ? POLL_MS : false),
  });

export const useStandings = (league: string, enabled = true) =>
  useSports(['standings', league], (s) => s.standings(league), {
    stale: 15 * 60_000,
    enabled,
  });

export const useTeams = (league: string, enabled = true) =>
  useSports(['teams', league], (s) => s.teams(league), {
    stale: 24 * 3_600_000,
    enabled,
  });

export const useTeam = (league: string, teamId: string) =>
  useSports(['team', league, teamId], (s) => s.team(league, teamId), {
    stale: 10 * 60_000,
  });

export const useMatch = (league: string, eventId: string, date?: string) =>
  useSports(['match', league, eventId], (s) => s.match(league, eventId, date), {
    stale: 15_000,
    poll: (detail) => (isLive(detail?.fixture) ? 20_000 : false),
  });

export interface Feeds {
  streams: MatchedStream[];
  /** The channels themselves, for the player. */
  channels: Map<string, BaseItemDto>;
}

const PAGE = 500;
const MOST = 5000;
const GUIDE_CHANNELS = 600;

async function allChannels(
  client: JellyfinClient,
  userId: string
): Promise<BaseItemDto[]> {
  const out: BaseItemDto[] = [];
  while (out.length < MOST) {
    const page = await client.get<BaseItemDtoQueryResult>('/LiveTv/Channels', {
      userId,
      StartIndex: out.length,
      Limit: PAGE,
      AddCurrentProgram: false,
      EnableTotalRecordCount: true,
    });
    const items = page.Items ?? [];
    out.push(...items);
    if (!items.length || out.length >= (page.TotalRecordCount ?? 0)) break;
  }
  return out;
}

/** The channels showing a match: the guide, channel names, a search and who holds the rights. */
export function useFeeds(fixture: Fixture | undefined) {
  const { client, user } = useSession();
  const key = useKey();
  const hasLiveTv = !!useLiveTvView().data;
  const [languages] = useSetting(settings.interface.sportsLanguages);
  const [regions] = useSetting(settings.interface.sportsRegions);
  const [useBroadcasters] = useSetting(settings.interface.sportsBroadcasters);
  const [minQuality] = useSetting(settings.interface.sportsQuality);

  const channels = useQuery({
    queryKey: [...key, 'sports-channels'],
    queryFn: () => allChannels(client, user.Id!),
    staleTime: 5 * 60_000,
    enabled: hasLiveTv && !!fixture,
  });

  const found = useQuery({
    queryKey: [...key, 'sports-guide', fixture?.id, channels.dataUpdatedAt],
    enabled: !!fixture && !!channels.data?.length,
    staleTime: 5 * 60_000,
    queryFn: async () => {
      const f = fixture!;
      const kickoff = Date.parse(f.start);
      const read = channels
        .data!.filter((c) =>
          sporty({ id: c.Id!, name: c.Name ?? '', group: c.Genres?.join(' ') })
        )
        .slice(0, GUIDE_CHANNELS);
      const batches: string[][] = [];
      for (let i = 0; i < read.length; i += 100)
        batches.push(read.slice(i, i + 100).map((c) => c.Id!));
      const [guide, searched] = await Promise.all([
        Promise.all(
          batches.map((ids) =>
            client
              .post<BaseItemDtoQueryResult>('/LiveTv/Programs', {
                UserId: user.Id,
                ChannelIds: ids,
                MinEndDate: new Date(kickoff - 30 * 60_000).toISOString(),
                MaxStartDate: new Date(kickoff + 180 * 60_000).toISOString(),
              })
              .catch(() => ({ Items: [] }) as BaseItemDtoQueryResult)
          )
        ),
        f.home
          ? client
              .get<BaseItemDtoQueryResult>('/Items', {
                userId: user.Id,
                SearchTerm: teamTokens(f.home.shortName)[0] ?? f.home.name,
                Recursive: true,
                IncludeItemTypes: 'TvChannel',
                Limit: 30,
              })
              .catch(() => ({ Items: [] }) as BaseItemDtoQueryResult)
          : Promise.resolve({ Items: [] } as BaseItemDtoQueryResult),
      ]);
      return {
        guide: guide
          .flatMap((g) => g.Items ?? [])
          .map((p) => ({
            channelId: p.ChannelId!,
            title: p.Name ?? '',
            start: Date.parse(p.StartDate ?? ''),
            end: Date.parse(p.EndDate ?? ''),
          })),
        // A search by one club's name alone would show its own channels for any match.
        searched: (searched.Items ?? []).filter((c) => {
          const name = (c.Name ?? '').toLowerCase();
          return (
            !!f.away &&
            teamTokens(f.away.name, f.away.shortName).some((t) =>
              name.includes(t)
            )
          );
        }),
      };
    },
  });

  const data = React.useMemo<Feeds | undefined>(() => {
    if (!fixture || !channels.data) return undefined;
    const all = new Map(channels.data.map((c) => [c.Id!, c]));
    for (const c of found.data?.searched ?? [])
      if (!all.has(c.Id!)) all.set(c.Id!, c);
    const listed: Channel[] = [...all.values()].map((c) => ({
      id: c.Id!,
      name: c.Name ?? '',
      group: c.Genres?.join(' '),
      favourite: !!c.UserData?.IsFavorite,
    }));
    const streams = matchChannels(
      fixture,
      competition(fixture.competition)?.name ?? '',
      listed,
      found.data?.guide ?? [],
      new Set(found.data?.searched.map((c) => c.Id!)),
      {
        languages: [...languages],
        regions: [...regions],
        useBroadcasters,
        minQuality,
      }
    );
    return { streams, channels: all };
  }, [
    fixture,
    channels.data,
    found.data,
    languages,
    regions,
    useBroadcasters,
    minQuality,
  ]);

  return {
    hasLiveTv,
    data,
    checking: hasLiveTv && (channels.isLoading || found.isLoading),
    failed: channels.isError,
  };
}
