import { createWerkIcon } from '@aiostreams/ui/icons';
import React from 'react';
import { t } from '@lingui/core/macro';
import {
  Outlet,
  useChildMatches,
  useRouterState,
  type AnyRouter,
} from '@tanstack/react-router';
// Werk's navigation icons: Phosphor Bold, under the names the rest of the file uses.
import {
  AppLayout,
  AppLayoutContent,
  AppLayoutSidebar,
  AppSidebarProvider,
} from '@aiostreams/ui/app-layout';
import { Sidebar, type SidebarItem } from '@aiostreams/ui/shared/sidebar';
import { cn } from '@aiostreams/ui/core/styling';
import { useMediaQuery } from '@aiostreams/ui/hooks/media-query';
import { useSession } from '@/lib/jellyfin/session';
import { useCanSwitch } from '@/lib/profiles';
import { navigate, to } from '@/lib/paths';
import { currentHost } from '@/lib/hosts';
import { shellHost } from '@/lib/hosts/shell';
import { useDiscordBrowsing } from '@/lib/discord';
import { useServerEvents } from '@/features/remote/server-events';
import { useDownloadRunner } from '@/lib/downloads';
import { usePendingStops } from '@/lib/playback/reporter';
import {
  closePlayback,
  leftPlayback,
  playbackKey,
  playbackNow,
  usePlayback,
} from '@/lib/playback/session';
import { askGpuAdapter, playsWithWebGpu } from '@/lib/playback/player-choice';
import { settings, useSetting } from '@/lib/settings';
import { useAction } from '@/lib/input';
import { VersionPickerProvider } from '@/features/versions/version-picker';
import { RemoteTarget } from '@/features/remote/remote-target';
import { RemoteSheet } from '@/features/remote/remote-sheet';
import { WatchNextSync } from './watch-next';
import { ReminderHost } from '@/features/live-tv/live-reminders';
import { RandomPick } from '@/components/media/random-pick';
import { ItemMenuHost } from '@/components/media/item-menu';
import { LinkPage, PlayerPage, preloadPages } from '@/pages';
import { GlideLayers } from './glide-layers';
import { NewAppNotice, packagedTv } from './new-app-notice';
import { UpdatePrompt } from './update-prompt';
import { UsageStats } from './usage-stats';
import { usageStatsOffered } from '@/lib/usage-stats';
import { useSheet } from '@/features/playlists/sheet-state';
import { noteSectionPage, sectionPage, sectionStart } from '@/lib/sections';
import { sectionPaths, useSections } from './nav/sections';
import { useTrailerCovers } from '@/features/trailers/preview';
import { PageStack } from './page-stack';
import { ArtWash } from './art-wash';
import {
  artPageOf,
  setWashPaused,
  setWashVisible,
} from '@/lib/artwork/background';
import { HistoryButtons } from './history-buttons';
import { ConnectionNote } from './unreachable';
import { Logo } from './nav/common';
import { SidebarAccount } from './nav/account';
import { MobileNav } from './nav/mobile-nav';
import { TouchRail } from './nav/touch-rail';
import { TvRail } from './nav/tv-rail';
import { CornerMenu } from './nav/corner-menu';
import { TOP_BAR_HEIGHT, TopTabs } from './nav/top-tabs';

const BiLive = createWerkIcon('tv');
const BiLibrary = createWerkIcon('description');
const BiCompass = createWerkIcon('explore');
const BiHomeAlt2 = createWerkIcon('home');
const BiCog = createWerkIcon('tune');
const BiSearch = createWerkIcon('search');
const BiTrophy = createWerkIcon('sports_soccer');
const BiTransferAlt = createWerkIcon('info');

const PartyHost = React.lazy(() =>
  import('@/features/party/party-host').then((m) => ({ default: m.PartyHost }))
);
const PlaylistsSheets = React.lazy(() =>
  import('@/features/playlists/playlists').then((m) => ({
    default: m.PlaylistsHost,
  }))
);

/** Loaded when first opened, then kept so it can animate shut. */
function PlaylistsHost() {
  const { open, adding } = useSheet();
  const [wanted, setWanted] = React.useState(false);
  if ((open || adding) && !wanted) setWanted(true);
  if (!wanted) return null;
  return (
    <React.Suspense fallback={null}>
      <PlaylistsSheets />
    </React.Suspense>
  );
}

/**
 * The backdrop as one element that never fades with the screens, so a
 * transparent page shows nothing beneath it; the player hides it.
 */
export function PageBackground({ router }: { router: AnyRouter }) {
  const [pages] = useSetting(settings.theme.artBackground);
  const [glass] = useSetting(settings.theme.artGlass);
  const [surface] = useSetting(settings.theme.glassSurface);
  const pathname = useRouterState({
    router,
    select: (s) => s.location.pathname,
  });
  const shown = pages.includes(artPageOf(pathname));
  const playing = !!usePlayback();
  React.useEffect(() => setWashPaused(playing), [playing]);
  React.useLayoutEffect(() => setWashVisible(shown), [shown]);
  React.useEffect(() => {
    const root = document.documentElement;
    if (glass && surface !== 'solid') root.dataset.artGlass = surface;
    else delete root.dataset.artGlass;
  }, [glass, surface]);
  return (
    <div
      aria-hidden
      data-ui="page-background"
      // The tallest the viewport gets: a browser's bars slide away mid-scroll before it grows to match.
      className="page-background pointer-events-none fixed inset-x-0 top-0 -z-10 h-screen bg-[--background]"
    >
      {pages.length > 0 && <ArtWash className={cn(!shown && 'hidden')} />}
    </div>
  );
}

/** Phones leave the warm-up to their first video. */
function useWebGpuWarmUp() {
  React.useEffect(() => {
    if (!playsWithWebGpu()) return;
    void askGpuAdapter();
    if (!matchMedia('(pointer: fine)').matches) return;
    const timer = setTimeout(
      () =>
        void import('@/lib/playback/webgpu').then(
          (m) => m.warmWebGpu(() => !!playbackNow()),
          () => {}
        ),
      WARM_UP_AFTER_MS
    );
    return () => clearTimeout(timer);
  }, []);
}

/** The other pages' code, once the first one has drawn. */
function usePagesAhead() {
  React.useEffect(() => {
    let stopped = false;
    const timer = setTimeout(
      () => void preloadPages(() => stopped),
      PRELOAD_AFTER_MS
    );
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, []);
}

const PRELOAD_AFTER_MS = 1500;

/** After the app's first pages have loaded what they need. */
const WARM_UP_AFTER_MS = 10_000;

// A page takes the keys only from nothing focused, and a field's keyboard would stay up.
const go = (path: string) => () => {
  (document.activeElement as HTMLElement | null)?.blur();
  navigate(path);
};

export function WebLayout() {
  const { switchUser, user } = useSession();
  const several = useCanSwitch();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  // From the match the outlet shows, which can trail the location for a render.
  const playing = useChildMatches({
    select: (matches) => !!matches[0]?.pathname.startsWith('/play/'),
  });
  useServerEvents(playing);
  const playback = usePlayback();
  const trailerCovers = useTrailerCovers();
  usePlayerLeaving();
  // Another user, or signing out, takes what played with the pages.
  React.useEffect(() => closePlayback, [user.Id]);
  const touch = useMediaQuery('(pointer: coarse)');
  const [touchNavigation] = useSetting(settings.interface.touchNavigation);
  const [tvNavigation] = useSetting(settings.interface.tvNavigation);
  const [desktopNavigation] = useSetting(settings.interface.desktopNavigation);
  const [topBar] = useSetting(settings.interface.topBar);
  const [tabNames] = useSetting(settings.interface.tabNames);
  const [railShape] = useSetting(settings.interface.railShape);
  const [railNames] = useSetting(settings.interface.railNames);
  // What wide screens show; narrow ones always have the bar.
  const nav = currentHost().tv
    ? (`tv-${tvNavigation}` as const)
    : touch
      ? touchNavigation
      : desktopNavigation;
  const top = nav === 'tv-top' || nav === 'top';
  const shape =
    nav === 'rail' || nav === 'tv-rail' || nav === 'sidebar'
      ? railShape
      : undefined;
  const side =
    (nav === 'sidebar' && shape !== 'floating' && shape !== 'corner') ||
    shape === 'docked';
  const named =
    nav === 'tv-rail' ? railNames === 'always' : railNames !== 'never';
  React.useEffect(() => {
    document.documentElement.dataset.nav = nav;
  }, [nav]);
  // The card system's size, read by every row, grid and placeholder.
  const [cardSize] = useSetting(settings.interface.posterSize);
  React.useEffect(() => {
    document.documentElement.dataset.cardSize = cardSize;
  }, [cardSize]);
  // Live and Library each open the page of theirs seen last.
  React.useEffect(() => noteSectionPage(pathname), [pathname]);
  const section = sectionPage(pathname)?.section;
  const sections = useSections();
  const libraryPaths = sectionPaths(sections.library);
  // Sports has its own tab as well as its place beside live TV.
  const sportsShown = sections.live.some((entry) => entry.id === 'sports');
  const onSports = sectionPage(pathname)?.root === to.sports();
  const liveTvShown = sections.live.some((entry) => entry.id === 'live-tv');
  const items: SidebarItem[] = [
    {
      id: 'home',
      name: t`Home`,
      iconType: BiHomeAlt2,
      isCurrent: pathname === '/',
      onClick: go(to.home),
    },
    ...(sportsShown
      ? [
          {
            id: 'sports',
            name: t`Sports`,
            iconType: BiTrophy,
            isCurrent: onSports,
            onClick: () => navigate(to.sports()),
          },
        ]
      : []),
    {
      id: 'discover',
      name: t`Discover`,
      iconType: BiCompass,
      isCurrent:
        pathname.startsWith('/discover') || pathname.startsWith('/library/'),
      onClick: go(to.discover()),
    },
    {
      id: 'search',
      name: t`Search`,
      iconType: BiSearch,
      isCurrent: pathname.startsWith('/search'),
      onClick: go(to.search()),
    },
    ...(liveTvShown
      ? [
          {
            id: 'live',
            name: t`Live`,
            iconType: BiLive,
            isCurrent: section === 'live' && !(sportsShown && onSports),
            onClick: () => navigate(to.live()),
          },
        ]
      : []),
    {
      id: 'library',
      name: t`Library`,
      iconType: BiLibrary,
      isCurrent: section === 'library',
      onClick: go(sectionStart('library', libraryPaths)!),
    },
  ];

  // Settings sit under the avatar, which every navigation ends with.
  const settingsItem: SidebarItem = {
    id: 'settings',
    name: t`Settings`,
    iconType: BiCog,
    isCurrent: pathname.startsWith('/settings'),
    onClick: go(to.settings()),
  };
  const switchItem: SidebarItem = {
    id: 'switch-user',
    name: t`Switch profile`,
    iconType: BiTransferAlt,
    onClick: switchUser,
  };
  const userName = user.Name;
  const you: SidebarItem = {
    ...settingsItem,
    name: userName ? t`${userName}, settings` : t`Settings`,
  };

  const page = cn(
    'relative pb-[calc(var(--nav-bar)+var(--mini-bar,0px))] ps-[env(safe-area-inset-left)] pe-[env(safe-area-inset-right)] pt-[var(--top-bar,0px)]',
    // In place of the sidebar's gutter, which pages leave to it.
    (nav === 'bar' || top || shape === 'corner') &&
      'lg:ps-[calc(2.5rem+env(safe-area-inset-left))]',
    shape === 'floating' &&
      'lg:ps-[calc(var(--side-bar)+env(safe-area-inset-left))]'
  );

  return (
    <>
      {!playing && <PagesWork pathname={pathname} playing={!!playback} />}
      <div
        data-ui="shell"
        inert={playing || trailerCovers}
        className={cn(
          playing
            ? 'invisible [content-visibility:hidden]'
            : // Faded away from a trailer playing behind it, which goes on.
              trailerCovers
              ? 'invisible opacity-0 [transition:opacity_300ms,visibility_0s_300ms]'
              : 'transition-opacity duration-300'
        )}
      >
        <AppSidebarProvider>
          <AppLayout
            withSidebar={side}
            sidebarSize={nav === 'tv-rail' && named ? 'sm' : 'slim'}
          >
            {side && (
              <AppLayoutSidebar data-ui="sidebar">
                {nav === 'rail' ? (
                  <TouchRail items={items} you={you} named={named} />
                ) : nav === 'tv-rail' ? (
                  <TvRail items={items} you={you} open={named} />
                ) : (
                  <Sidebar
                    header={<Logo />}
                    items={items}
                    belowItems={<HistoryButtons />}
                    footer={<SidebarAccount you={you} />}
                  />
                )}
              </AppLayoutSidebar>
            )}
            {shape === 'floating' &&
              (nav === 'rail' ? (
                <TouchRail items={items} you={you} named={named} floating />
              ) : (
                <TvRail
                  items={items}
                  you={you}
                  open={nav === 'tv-rail' ? named : railNames === 'always'}
                  floating
                />
              ))}
            <AppLayout>
              <AppLayoutContent
                style={
                  top
                    ? ({
                        // Narrow windows have the bottom bar instead, but a TV's web view may be narrower still.
                        [nav === 'top' ? '--top-bar-wide' : '--top-bar']:
                          TOP_BAR_HEIGHT[topBar],
                      } as React.CSSProperties)
                    : shape === 'floating'
                      ? ({
                          '--side-bar':
                            FLOAT_GUTTER[nav === 'rail' ? 'touch' : 'tv'][
                              named ? 'named' : 'icons'
                            ],
                        } as React.CSSProperties)
                      : undefined
                }
                className={cn(
                  // A page swiped past the edge mustn't widen the document.
                  touch && !currentHost().tv && 'overflow-x-clip',
                  shape === 'corner' &&
                    (nav === 'rail'
                      ? 'lg:[--top-bar:calc(1rem+3.875rem)]'
                      : '[--top-bar:calc(1.5rem+3.875rem)]'),
                  nav === 'top' && 'lg:[--top-bar:var(--top-bar-wide)]'
                )}
              >
                {shape === 'corner' && (
                  <CornerMenu items={items} you={you} tv={nav === 'tv-rail'} />
                )}
                {top && (
                  <TopTabs
                    style={topBar}
                    names={tabNames === 'shown'}
                    tv={nav === 'tv-top'}
                    items={items}
                    you={you}
                  />
                )}
                <VersionPickerProvider>
                  <RemoteTarget />
                  <ReminderHost />
                  <RandomPick />
                  <PlaylistsHost />
                  {currentHost().watchNext && <WatchNextSync />}
                  <ItemMenuHost>
                    <GlideLayers name="page">
                      <PageStack className={page} covered={playing} />
                    </GlideLayers>
                  </ItemMenuHost>
                </VersionPickerProvider>
              </AppLayoutContent>
            </AppLayout>
          </AppLayout>
          {!currentHost().tv && (
            <MobileNav
              items={items}
              places={items}
              menuItems={several ? [settingsItem, switchItem] : [settingsItem]}
              wide={nav === 'bar'}
              named={tabNames === 'shown'}
            />
          )}
          <ConnectionNote />
        </AppSidebarProvider>
      </div>
      {playing && <Outlet />}
      <React.Suspense
        fallback={<div className="fixed inset-0 z-50 bg-black" />}
      >
        {playback &&
          ('link' in playback ? (
            <LinkPage
              key={playbackKey(playback)}
              text={playback.link}
              name={playback.name}
              startMs={playback.startMs}
              mini={playback.mini}
            />
          ) : (
            <PlayerPage
              key={playbackKey(playback)}
              itemId={playback.itemId}
              sourceId={playback.sourceId}
              startMs={playback.startMs}
              playlist={playback.playlist}
              mini={playback.mini}
            />
          ))}
      </React.Suspense>
      <React.Suspense fallback={null}>
        <PartyHost />
      </React.Suspense>
      <RemoteSheet />
    </>
  );
}

/**
 * Tells the playback which way its page closed, by the history entry it left
 * for: an earlier one is Back.
 */
function usePlayerLeaving() {
  const onPlayer = useChildMatches({
    select: (matches) =>
      /^\/play\/(?!trailer\/)/.test(matches[0]?.pathname ?? ''),
  });
  const index = useRouterState({
    select: (s) => s.location.state.__TSR_index ?? 0,
  });
  const was = React.useRef({ onPlayer, index });
  React.useLayoutEffect(() => {
    const before = was.current;
    was.current = { onPlayer, index };
    if (!before.onPlayer || onPlayer) return;
    leftPlayback(
      index < before.index
        ? 'back'
        : index > before.index
          ? 'forward'
          : 'replace'
    );
  }, [onPlayer, index]);
}

/** What runs while pages are open, and stops while the player is; downloads start nothing new while the mini player plays. */
function PagesWork({
  pathname,
  playing,
}: {
  pathname: string;
  playing: boolean;
}) {
  useDiscordBrowsing(pathname);
  usePendingStops();
  useWebGpuWarmUp();
  usePagesAhead();
  useAction('search', () => navigate(to.search()));
  useAction('home', () => navigate(to.home));
  return (
    <>
      <DownloadRunner paused={playing} />
      {shellHost() && <UpdatePrompt />}
      {usageStatsOffered() && <UsageStats />}
      {/* Legacy TVs run this packaged app as their up-to-date build: there
          is no newer app to migrate to, and the modal traps input there. */}
      {packagedTv() && !__LEGACY_TV__ && <NewAppNotice />}
    </>
  );
}

function DownloadRunner({ paused }: { paused: boolean }) {
  useDownloadRunner(paused);
  return null;
}

/** How much of the page's left a floating rail keeps clear. */
const FLOAT_GUTTER = {
  touch: {
    named: 'calc(1rem + 4.75rem + 2px + 1rem)',
    icons: 'calc(1rem + 3.75rem + 2px + 1rem)',
  },
  tv: {
    named: 'calc(1.5rem + 14rem + 1.5rem)',
    icons: 'calc(1.5rem + 4rem + 2px + 1.5rem)',
  },
};
