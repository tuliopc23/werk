import { createWerkIcon } from '@aiostreams/ui/icons';
import { t } from '@lingui/core/macro';
import { useRouterState } from '@tanstack/react-router';
import type { IconType } from 'react-icons';
import { navigate, to } from '@/lib/paths';
import { settings, useSetting } from '@/lib/settings';
import { downloadsHost } from '@/lib/downloads';
import { useParty } from '@/lib/party/party';
import { sectionPage, type Section } from '@/lib/sections';
import { useLiveTvShown } from '@/features/live-tv/live-tv';
import { openPartySheet } from '@/features/party/sheet-state';
import { openPlaylists } from '@/features/playlists/sheet-state';

const PiCalendarBlankBold = createWerkIcon('calendar_month');
const PiClockCounterClockwiseBold = createWerkIcon('history');
const PiDownloadSimpleBold = createWerkIcon('download');
const PiHeartStraightBold = createWerkIcon('favorite');
const PiListBulletsBold = createWerkIcon('format_list_bulleted');
const PiTelevisionSimpleBold = createWerkIcon('info');
const PiTrophyBold = createWerkIcon('sports_soccer');
const PiUsersThreeBold = createWerkIcon('group');

/** A page of a group, or something the group opens over the page. */
export interface SectionEntry {
  id: string;
  name: string;
  icon: IconType;
  /** The page's root path; entries without one open a sheet. */
  path?: string;
  open?: () => void;
  /** A sheet's entry, marked while what it opens is going on. */
  active?: boolean;
}

/** What each group of the navigation holds now. */
export function useSections(): Record<Section, SectionEntry[]> {
  const liveTv = useLiveTvShown();
  const [sports] = useSetting(settings.interface.sports);
  const inParty = !!useParty();
  return {
    live: [
      ...(liveTv
        ? [
            {
              id: 'live-tv',
              name: t`TV`,
              icon: PiTelevisionSimpleBold,
              path: to.live(),
            },
          ]
        : []),
      ...(sports !== 'off'
        ? [
            {
              id: 'sports',
              name: t`Sports`,
              icon: PiTrophyBold,
              path: to.sports(),
            },
          ]
        : []),
    ],
    library: [
      {
        id: 'favourites',
        name: t`Favourites`,
        icon: PiHeartStraightBold,
        path: to.favourites(),
      },
      {
        id: 'history',
        name: t`History`,
        icon: PiClockCounterClockwiseBold,
        path: to.history,
      },
      {
        id: 'playlists',
        name: t`Playlists`,
        icon: PiListBulletsBold,
        open: () => openPlaylists(),
      },
      ...(downloadsHost()
        ? [
            {
              id: 'downloads',
              name: t`Downloads`,
              icon: PiDownloadSimpleBold,
              path: to.downloads,
            },
          ]
        : []),
      {
        id: 'calendar',
        name: t`Calendar`,
        icon: PiCalendarBlankBold,
        path: to.calendar(),
      },
      {
        id: 'party',
        name: inParty ? t`Watch party` : t`Watch together`,
        icon: PiUsersThreeBold,
        open: () => openPartySheet(),
        active: inParty,
      },
    ],
  };
}

/** The pages a group's entry may open, in order. */
export const sectionPaths = (entries: readonly SectionEntry[]) =>
  entries.flatMap((entry) => (entry.path ? [entry.path] : []));

/**
 * The pills along the top of a Live or Library page, for moving between the
 * group's pages without going back to the navigation.
 */
export function SectionSwitch() {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const page = sectionPage(pathname);
  const sections = useSections();
  if (!page) return null;
  const entries = sections[page.section];
  if (entries.length < 2) return null;
  const label = page.section === 'live' ? t`Live` : t`Library`;
  return (
    <nav
      data-ui="section-switch"
      aria-label={label}
      data-nav-row
      data-nav-group
      className="-mx-1 flex gap-2 overflow-x-auto px-1 py-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
    >
      {entries.map((entry) => {
        const Icon = entry.icon;
        const current = entry.path === page.root;
        return (
          <button
            key={entry.id}
            type="button"
            data-ui="section-switch-item"
            data-name={entry.id}
            data-active={entry.active || undefined}
            aria-current={current ? 'page' : undefined}
            aria-haspopup={entry.open ? 'dialog' : undefined}
            onClick={() => {
              if (entry.open) entry.open();
              // A move within the group, which Back skips.
              else if (entry.path && !current)
                navigate(entry.path, { replace: true });
            }}
            className="inline-flex h-10 flex-none items-center gap-2 rounded-full px-4 text-sm font-semibold [[data-tv]_&]:h-12 [[data-tv]_&]:px-5 [[data-tv]_&]:text-base"
          >
            <Icon className="text-base [[data-tv]_&]:text-lg" aria-hidden />
            {entry.name}
          </button>
        );
      })}
    </nav>
  );
}
