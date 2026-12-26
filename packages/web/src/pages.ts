// The pages past the first, loaded as they're opened and ahead when idle.
import { lazyPart } from '@/components/shell/lazy-part';
import { lowPerf } from '@/lib/perf/tier';

export const ItemPage = lazyPart(() =>
  import('@/app/item/page').then((m) => m.ItemPage)
);
export const DiscoverIndex = lazyPart(() =>
  import('@/app/discover/page').then((m) => m.DiscoverIndex)
);
export const DiscoverPage = lazyPart(() =>
  import('@/app/discover/page').then((m) => m.DiscoverPage)
);
export const SearchPage = lazyPart(() =>
  import('@/app/search/page').then((m) => m.SearchPage)
);
export const PlayerPage = lazyPart(() =>
  import('@/app/player/page').then((m) => m.PlayerPage)
);
export const LiveTvPage = lazyPart(() =>
  import('@/app/live-tv/page').then((m) => m.LiveTvPage)
);
export const SportsPage = lazyPart(() =>
  import('@/app/sports/page').then((m) => m.SportsPage)
);
export const SportDetailPage = lazyPart(() =>
  import('@/app/sports/sport/page').then((m) => m.SportDetailPage)
);
export const MatchPage = lazyPart(() =>
  import('@/app/sports/match/page').then((m) => m.MatchPage)
);
export const CompetitionPage = lazyPart(() =>
  import('@/app/sports/competition/page').then((m) => m.CompetitionPage)
);
export const TeamPage = lazyPart(() =>
  import('@/app/sports/team/page').then((m) => m.TeamPage)
);
export const PersonPage = lazyPart(() =>
  import('@/app/person/page').then((m) => m.PersonPage)
);
export const FavouritesPage = lazyPart(() =>
  import('@/app/favourites/page').then((m) => m.FavouritesPage)
);
export const HistoryPage = lazyPart(() =>
  import('@/app/history/page').then((m) => m.HistoryPage)
);
export const CalendarPage = lazyPart(() =>
  import('@/app/calendar/page').then((m) => m.CalendarPage)
);
export const DownloadsPage = lazyPart(() =>
  import('@/app/downloads/page').then((m) => m.DownloadsPage)
);
export const SettingsPage = lazyPart(() =>
  import('@/app/settings/page').then((m) => m.SettingsPage)
);
export const TrailerPage = lazyPart(() =>
  import('@/app/trailer/page').then((m) => m.TrailerPage)
);
export const LinkPage = lazyPart(() =>
  import('@/app/link/page').then((m) => m.LinkPage)
);

/** In the order they're likely to be opened. */
const PARTS = [
  ItemPage,
  PlayerPage,
  DiscoverPage,
  SearchPage,
  LiveTvPage,
  SportsPage,
  MatchPage,
  SettingsPage,
  HistoryPage,
  FavouritesPage,
  CalendarPage,
  PersonPage,
  CompetitionPage,
  TeamPage,
  DownloadsPage,
  LinkPage,
  TrailerPage,
];

/** One at a time, so an older TV has room to draw between them. */
export async function preloadPages(stopped: () => boolean) {
  // A lite device keeps its memory for the two pages it opens most.
  const lite = lowPerf();
  for (const part of lite ? PARTS.slice(0, 2) : PARTS) {
    if (stopped()) return;
    // Offline, say: it loads when opened instead.
    await part.preload().catch(() => {});
    await new Promise((done) => setTimeout(done, 50));
  }
}
