import { createWerkIcon, WerkIcon } from '@aiostreams/ui/icons';
import React from 'react';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import { competitionsForSport } from '@aiostreams/core/src/sports/catalog';
import type { SportKey } from '@aiostreams/core/src/sports/types';
import { cn } from '@aiostreams/ui/core/styling';
import { PageBody } from '@/components/shell/page';
import { BackButton } from '@/components/back-button';
import { EmptyState } from '@/components/empty-state';
import { to } from '@/lib/paths';
import {
  Crest,
  leagueLogo,
  useWerkThemeChange,
} from '@/features/sports/parts';
import { useLeaguePins, useSportPins } from '@/features/sports/pins';
import {
  SPORT_ORDER,
  SportIcon,
  sportName,
} from '@/features/sports/sport';
import { today } from '@/features/sports/days';
import { isLive, useHub } from '@/lib/sports/data';

const IconStar = createWerkIcon('star');
const IconStarFill = createWerkIcon('star', true);
const IconChevron = createWerkIcon('chevron_right');

export function SportDetailPage({ sport }: { sport: string }) {
  useWerkThemeChange();
  const validSport = SPORT_ORDER.find((s) => s === sport) as
    | SportKey
    | undefined;
  const sportPins = useSportPins();
  const leaguePins = useLeaguePins();
  const [region, setRegion] = React.useState<string>('__popular__');
  const [filter, setFilter] = React.useState('');

  const all = React.useMemo(
    () => (validSport ? competitionsForSport(validSport) : []),
    [validSport]
  );

  // Pull today's hub for this sport's competitions to surface live / next-match subtitles
  const keys = React.useMemo(() => all.map((c) => c.key), [all]);
  const hub = useHub(today(), keys, keys.length > 0);
  const statusByKey = React.useMemo(() => {
    const map = new Map<string, { live: number; total: number }>();
    for (const g of hub.data?.groups ?? []) {
      map.set(g.competition.key, {
        live: g.fixtures.filter(isLive).length,
        total: g.fixtures.length,
      });
    }
    return map;
  }, [hub.data?.groups]);

  const regions = React.useMemo(() => {
    const counts = new Map<string, number>();
    let popularCount = 0;
    for (const c of all) {
      if (c.popular) popularCount++;
      counts.set(c.region, (counts.get(c.region) ?? 0) + 1);
    }
    const list: { key: string; label: string; count: number }[] = [];
    if (popularCount > 0) {
      list.push({
        key: '__popular__',
        label: t`Popular`,
        count: popularCount,
      });
    }
    list.push({ key: '__all__', label: t`All`, count: all.length });
    for (const [name, count] of [...counts.entries()].sort((a, b) =>
      a[0].localeCompare(b[0])
    )) {
      list.push({ key: name, label: name, count });
    }
    return list;
  }, [all]);

  const activeRegion = regions.some((r) => r.key === region)
    ? region
    : (regions[0]?.key ?? '__all__');

  const query = filter.trim().toLowerCase();
  const visible = React.useMemo(() => {
    const base = query
      ? all.filter(
          (c) =>
            c.name.toLowerCase().includes(query) ||
            c.region.toLowerCase().includes(query)
        )
      : activeRegion === '__popular__'
        ? all.filter((c) => c.popular)
        : activeRegion === '__all__'
          ? all
          : all.filter((c) => c.region === activeRegion);
    // Pinned leagues first, preserving catalog order within each group
    return [...base].sort(
      (a, b) => Number(leaguePins.has(b.key)) - Number(leaguePins.has(a.key))
    );
  }, [all, activeRegion, query, leaguePins]);

  if (!validSport) {
    return (
      <PageBody>
        <BackButton fallback={to.sports()} />
        <EmptyState title={<Trans>Sport not found</Trans>} />
      </PageBody>
    );
  }

  const pinnedSport = sportPins.has(validSport);
  const matchCount = visible.length;

  return (
    <PageBody>
      <div className="flex flex-wrap items-center gap-3">
        <BackButton fallback={to.sports()} />
        <div className="flex items-center gap-2.5">
          <span className="inline-flex size-9 items-center justify-center rounded-full bg-[var(--mtrl-sys-color-surface-container-high)] text-[var(--mtrl-sys-color-primary)]">
            <SportIcon sport={validSport} className="size-5" />
          </span>
          <h1
            data-ui="section-title"
            className="text-2xl font-bold tracking-tight"
          >
            {sportName(validSport)}
          </h1>
        </div>
        <div className="ms-auto flex items-center gap-2">
          <div className="relative">
            <WerkIcon
              name="search"
              size={16}
              className="pointer-events-none absolute start-3 top-1/2 -translate-y-1/2 text-[var(--mtrl-sys-color-on-surface-variant)]"
            />
            <input
              type="search"
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              placeholder={t`Filter leagues`}
              aria-label={t`Filter leagues`}
              className="h-9 w-44 rounded-full border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-low)] pe-3 ps-9 text-sm text-[var(--mtrl-sys-color-on-surface)] placeholder:text-[var(--mtrl-sys-color-on-surface-variant)] focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--ring)] sm:w-56"
            />
          </div>
          <button
            type="button"
            data-ui="sports-pill"
            aria-pressed={pinnedSport}
            onClick={() => sportPins.toggle(validSport)}
          >
            {pinnedSport ? <IconStarFill /> : <IconStar />}
            {pinnedSport ? (
              <Trans>Pinned to Sports</Trans>
            ) : (
              <Trans>Pin sport</Trans>
            )}
          </button>
        </div>
      </div>

      <div
        data-nav-start
        className="mt-6 grid grid-cols-1 gap-5 md:grid-cols-[14rem_1fr]"
      >
        {/* Region / Country Sidebar (horizontal pill rail on mobile) */}
        <nav
          aria-label={t`Regions`}
          data-nav-group
          className="flex gap-1.5 overflow-x-auto pb-1 md:flex-col md:overflow-visible md:pb-0"
        >
          {regions.map((r) => {
            const active = !query && activeRegion === r.key;
            return (
              <button
                key={r.key}
                type="button"
                aria-current={active ? 'true' : undefined}
                onClick={() => {
                  setFilter('');
                  setRegion(r.key);
                }}
                className={cn(
                  'flex shrink-0 items-center justify-between gap-2 rounded-xl px-3.5 py-2.5 text-sm font-medium transition-colors',
                  active
                    ? 'bg-[var(--mtrl-sys-color-surface-container-highest)] text-[var(--mtrl-sys-color-on-surface)]'
                    : 'bg-[var(--mtrl-sys-color-surface-container-low)] text-[var(--mtrl-sys-color-on-surface-variant)] hover:bg-[var(--mtrl-sys-color-surface-container-high)] hover:text-[var(--mtrl-sys-color-on-surface)]'
                )}
              >
                <span className="flex items-center gap-2 truncate">
                  {r.key === '__popular__' && (
                    <WerkIcon
                      name="star"
                      size={15}
                      filled={active}
                      className={
                        active ? 'text-[var(--mtrl-sys-color-primary)]' : ''
                      }
                    />
                  )}
                  <span className="truncate">{r.label}</span>
                </span>
                <span className="text-xs tabular-nums opacity-65">
                  {r.count}
                </span>
              </button>
            );
          })}
        </nav>

        {/* Segmented League List */}
        <div data-nav-group className="space-y-3">
          {query && (
            <p className="text-xs text-[var(--mtrl-sys-color-on-surface-variant)]">
              <Trans>Searching all regions ({matchCount})</Trans>
            </p>
          )}
          {visible.length === 0 ? (
            <EmptyState
              title={<Trans>No leagues match</Trans>}
              action={
                query
                  ? {
                      label: <Trans>Clear filter</Trans>,
                      onClick: () => setFilter(''),
                    }
                  : undefined
              }
            />
          ) : (
            <div className="werk-m3e-group">
              {visible.map((c) => {
                const pinned = leaguePins.has(c.key);
                const st = statusByKey.get(c.key);
                const liveCount = st?.live ?? 0;
                const totalCount = st?.total ?? 0;
                const leagueName = c.name;
                const subtitle =
                  liveCount > 0
                    ? t`${liveCount} live now`
                    : totalCount > 0
                      ? t`${totalCount} today`
                      : c.region;
                return (
                  <div
                    key={c.key}
                    className="werk-m3e-group-item flex items-center gap-3 px-4 py-3 hover:bg-[var(--mtrl-sys-color-surface-container-high)]"
                  >
                    <a
                      href={`#${to.competition(c.key)}`}
                      className="flex min-w-0 flex-1 items-center gap-3.5"
                    >
                      <Crest
                        name={c.name}
                        src={leagueLogo(c)}
                        size="md"
                      />
                      <span className="min-w-0 flex-1">
                        <span className="flex items-center gap-1.5 font-semibold text-[var(--mtrl-sys-color-on-surface)]">
                          <span className="truncate">{c.name}</span>
                        </span>
                        <span
                          className={cn(
                            'block truncate text-xs',
                            liveCount > 0
                              ? 'font-semibold text-[var(--mtrl-sys-color-primary)]'
                              : 'text-[var(--mtrl-sys-color-on-surface-variant)]'
                          )}
                        >
                          {subtitle}
                        </span>
                      </span>
                      <span
                        aria-hidden
                        className="inline-flex size-8 shrink-0 items-center justify-center text-[var(--mtrl-sys-color-on-surface-variant)]"
                      >
                        <IconChevron className="size-5 rtl:-scale-x-100" />
                      </span>
                    </a>
                    <button
                      type="button"
                      aria-pressed={pinned}
                      aria-label={
                        pinned
                          ? t`Unpin ${leagueName}`
                          : t`Pin ${leagueName} to Sports`
                      }
                      onClick={() => leaguePins.toggle(c.key)}
                      className={cn(
                        'inline-flex size-9 shrink-0 items-center justify-center rounded-full transition-colors',
                        pinned
                          ? 'text-[var(--mtrl-sys-color-primary)]'
                          : 'text-[var(--mtrl-sys-color-on-surface-variant)] hover:bg-[var(--mtrl-sys-color-surface-container-highest)] hover:text-[var(--mtrl-sys-color-on-surface)]'
                      )}
                    >
                      {pinned ? <IconStarFill /> : <IconStar />}
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </PageBody>
  );
}
