import { createWerkIcon, WerkIcon } from '@aiostreams/ui/icons';
import React from 'react';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import { Skeleton } from '@aiostreams/ui/skeleton';
import { cn } from '@aiostreams/ui/core/styling';
import {
  COMPETITIONS,
  competition,
} from '@aiostreams/core/src/sports/catalog';
import type { Fixture, SportKey } from '@aiostreams/core/src/sports/types';
import { PageBody, PageHeader } from '@/components/shell/page';
import { SectionSwitch } from '@/components/shell/nav/sections';
import { PillTabs } from '@/components/pill-tabs';
import { EmptyState } from '@/components/empty-state';
import { useSearchParam } from '@/hooks/use-search-param';
import { navigate, to } from '@/lib/paths';
import { clockTime, dayLabel } from '@/lib/format';
import { isLive, useHub } from '@/lib/sports/data';
import {
  Crest,
  FixtureCard,
  FixtureRow,
  leagueLogo,
  matchPath,
  SpoilerToggle,
  statusLabel,
  Strip,
  TeamCrest,
  useScores,
  useWerkThemeChange,
} from '@/features/sports/parts';
import { addDays, noon, today } from '@/features/sports/days';
import {
  useLeaguePins,
  useSportPins,
  useTeamPins,
} from '@/features/sports/pins';
import { followsMatch, leadMatch } from '@/features/sports/lead';
import { LeadMatch } from '@/features/sports/watch';
import { Following } from '@/features/sports/following';
import { Competitions } from '@/features/sports/competitions';
import {
  SPORT_ORDER,
  SportIcon,
  sportName,
} from '@/features/sports/sport';
import { Anchor } from '@/components/anchor';
import { Modal } from '@aiostreams/ui/modal';

const PiArrowClockwiseBold = createWerkIcon('refresh');
const PiCaretLeftBold = createWerkIcon('chevron_left');
const PiCaretRightBold = createWerkIcon('chevron_right');

type Tab = 'home' | 'today' | 'following' | 'competitions';

export function SportsPage({ date, tab }: { date?: string; tab?: string }) {
  const [, setTab] = useSearchParam('tab');
  const tabs: { value: Tab; label: string }[] = [
    { value: 'home', label: t`Home` },
    { value: 'today', label: t`Today` },
    { value: 'following', label: t`Following` },
    { value: 'competitions', label: t`Leagues` },
  ];
  // Default route for /sports is always Sports Home (unless a specific date param was requested).
  const fallback: Tab = date ? 'today' : 'home';
  const shown = tabs.find((x) => x.value === tab)?.value ?? fallback;
  const show = (next: Tab) => setTab(next === 'home' ? undefined : next);
  const day = date && /^\d{4}-\d{2}-\d{2}$/.test(date) ? date : today();
  const [liveOnly, setLiveOnly] = React.useState(false);

  return (
    <PageBody>
      <SectionSwitch />
      <PageHeader
        title={<Trans>Sports</Trans>}
        actions={
          <>
            {shown === 'today' && <DaySwitch day={day} />}
            <SpoilerToggle />
          </>
        }
      />
      <PillTabs
        name="sports"
        options={tabs}
        value={shown}
        onChange={show}
        className="!mt-4"
      />
      {shown === 'home' && (
        <SportsHome
          day={today()}
          onOpenToday={() => show('today')}
          onOpenLeagues={() => show('competitions')}
        />
      )}
      {shown === 'today' && (
        <Today
          day={day}
          liveOnly={liveOnly}
          setLiveOnly={setLiveOnly}
          onChooseLeagues={() => show('competitions')}
        />
      )}
      {shown === 'following' && (
        <Following onFind={() => show('competitions')} />
      )}
      {shown === 'competitions' && <Competitions />}
    </PageBody>
  );
}

/**
 * Werk Sports Home: Featured match hero rail -> circular quick-actions (Search,
 * Today, pinned leagues/sports) -> Latest results -> Browse by sport -> Don't miss.
 */
function SportsHome({
  day,
  onOpenToday,
  onOpenLeagues,
}: {
  day: string;
  onOpenToday: () => void;
  onOpenLeagues: () => void;
}) {
  useWerkThemeChange();
  const leagues = useLeaguePins();
  const sportPins = useSportPins();
  const teams = useTeamPins();
  const [searchOpen, setSearchOpen] = React.useState(false);

  const hubToday = useHub(day, leagues.list, leagues.list.length > 0);
  const hubYesterday = useHub(
    addDays(day, -1),
    leagues.list,
    leagues.list.length > 0
  );

  const todayFixtures = React.useMemo(
    () => hubToday.data?.groups.flatMap((g) => g.fixtures) ?? [],
    [hubToday.data?.groups]
  );
  const yesterdayFixtures = React.useMemo(
    () => hubYesterday.data?.groups.flatMap((g) => g.fixtures) ?? [],
    [hubYesterday.data?.groups]
  );

  // Featured hero cards: live matches first, then followed teams, then scheduled today
  const featured = React.useMemo(() => {
    const follows = followsMatch(teams.has);
    return [...todayFixtures]
      .filter((f) => f.home && f.away)
      .sort((a, b) => {
        const score = (f: Fixture) =>
          (isLive(f) ? 4 : f.status === 'scheduled' ? 2 : 0) +
          (follows(f) ? 3 : 0);
        return score(b) - score(a) || Date.parse(a.start) - Date.parse(b.start);
      })
      .slice(0, 8);
  }, [todayFixtures, teams.has]);

  // Latest results: finished matches from today and yesterday, newest first
  const results = React.useMemo(() => {
    const seen = new Set<string>();
    return [...todayFixtures, ...yesterdayFixtures]
      .filter((f) => f.status === 'finished' && f.home && f.away)
      .filter((f) => {
        if (seen.has(f.id)) return false;
        seen.add(f.id);
        return true;
      })
      .sort((a, b) => Date.parse(b.start) - Date.parse(a.start))
      .slice(0, 12);
  }, [todayFixtures, yesterdayFixtures]);

  // Don't miss: live now + upcoming today across all pinned leagues
  const dontMiss = React.useMemo(() => {
    const follows = followsMatch(teams.has);
    return [...todayFixtures]
      .filter((f) => isLive(f) || f.status === 'scheduled')
      .sort((a, b) => {
        const liveDiff = Number(isLive(b)) - Number(isLive(a));
        if (liveDiff) return liveDiff;
        const followDiff = Number(follows(b)) - Number(follows(a));
        if (followDiff) return followDiff;
        return Date.parse(a.start) - Date.parse(b.start);
      })
      .slice(0, 12);
  }, [todayFixtures, teams.has]);

  const nowDate = new Date(noon(day));
  const weekdayShort = new Intl.DateTimeFormat(undefined, {
    weekday: 'short',
  }).format(nowDate);
  const dayNum = nowDate.getDate();

  const pinnedLeagues = leagues.list
    .map((k) => competition(k))
    .filter((c): c is NonNullable<typeof c> => !!c)
    .slice(0, 6);
  const pinnedSports = sportPins.list.filter((s): s is SportKey =>
    SPORT_ORDER.includes(s as SportKey)
  );

  return (
    <div data-nav-start className="mt-5 space-y-8">
      {/* Error banner if today's scores failed to load */}
      {hubToday.isError && !hubToday.data && (
        <EmptyState
          section="sports"
          meta={<Trans>00 / SPORTS</Trans>}
          title={<Trans>Sports could not be read</Trans>}
          retry={() => {
            void hubToday.refetch();
            void hubYesterday.refetch();
          }}
        >
          <Trans>
            The scores service did not answer. Check the connection and try
            again.
          </Trans>
        </EmptyState>
      )}

      {/* 1. Featured Match Hero Rail */}
      {hubToday.isLoading && !hubToday.data ? (
        <div className="flex gap-4 overflow-hidden">
          {Array.from({ length: 3 }, (_, i) => (
            <Skeleton
              key={i}
              className="h-48 w-[min(22rem,82vw)] shrink-0 rounded-2xl"
            />
          ))}
        </div>
      ) : featured.length > 0 ? (
        <div
          data-ui="sports-hero-rail"
          data-nav-row
          data-nav-group
          className="-mx-4 flex snap-x snap-mandatory gap-3.5 overflow-x-auto px-4 pb-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden lg:-mx-10 lg:px-10"
        >
          {featured.map((f) => (
            <FeaturedMatchCard key={f.id} fixture={f} />
          ))}
        </div>
      ) : null}

      {/* 2. Circular Quick-Action Strip: Search · Today · Pinned Sports & Leagues */}
      <div
        data-ui="sports-quick-actions"
        data-nav-row
        data-nav-group
        className="flex items-start justify-start gap-5 overflow-x-auto pb-1 sm:justify-center [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
      >
        <QuickCircle
          label={t`Search`}
          onClick={() => setSearchOpen(true)}
        >
          <WerkIcon name="search" size={24} />
        </QuickCircle>

        <QuickCircle label={t`Today`} onClick={onOpenToday}>
          <span className="flex flex-col items-center leading-none">
            <span className="text-xs font-bold text-[var(--mtrl-sys-color-primary)]">
              {weekdayShort}
            </span>
            <span className="mt-0.5 text-xl font-bold tabular-nums text-[var(--mtrl-sys-color-on-surface)]">
              {dayNum}
            </span>
          </span>
        </QuickCircle>

        {pinnedSports.map((sport) => (
          <QuickCircle
            key={`sport:${sport}`}
            label={sportName(sport)}
            href={`#${to.sport(sport)}`}
          >
            <SportIcon
              sport={sport}
              className="size-6 text-[var(--mtrl-sys-color-primary)]"
            />
          </QuickCircle>
        ))}

        {pinnedLeagues.map((c) => (
          <QuickCircle
            key={c.key}
            label={c.name}
            href={`#${to.competition(c.key)}`}
          >
            <Crest name={c.name} src={leagueLogo(c)} size="md" />
          </QuickCircle>
        ))}

        <QuickCircle
          label={t`Manage`}
          onClick={onOpenLeagues}
          subtle
        >
          <WerkIcon name="add" size={24} />
        </QuickCircle>
      </div>

      {/* 3. Latest Results Rail */}
      {results.length > 0 && (
        <section className="space-y-3">
          <div className="flex items-center justify-between gap-3">
            <h2 data-ui="media-row-title" className="text-xl font-bold">
              <Trans>Latest results</Trans>
            </h2>
          </div>
          <div
            data-nav-row
            data-nav-group
            className="-mx-4 flex gap-3 overflow-x-auto px-4 pb-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden lg:-mx-10 lg:px-10"
          >
            {results.map((f) => (
              <CompactMatchCard key={f.id} fixture={f} variant="result" />
            ))}
          </div>
        </section>
      )}

      {/* 4. Browse by Sport Rail */}
      <section className="space-y-3">
        <h2 data-ui="media-row-title" className="text-xl font-bold">
          <Trans>Browse by sport</Trans>
        </h2>
        <div
          data-ui="browse-by-sport"
          data-nav-row
          data-nav-group
          className="-mx-4 flex gap-3 overflow-x-auto px-4 pb-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden lg:-mx-10 lg:px-10"
        >
          {SPORT_ORDER.map((sport) => {
            const pinned = sportPins.has(sport);
            return (
              <a
                key={sport}
                href={`#${to.sport(sport)}`}
                data-ui="sport-tile"
                data-nav-card
                className="group relative flex h-28 w-36 shrink-0 flex-col items-center justify-center gap-2.5 rounded-2xl border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-low)] px-3 text-center transition-all hover:-translate-y-0.5 hover:bg-[var(--mtrl-sys-color-surface-container-high)] active:scale-[0.97] active:rounded-[10px]"
              >
                {pinned && (
                  <>
                    <span
                      aria-hidden
                      className="absolute end-2.5 top-2.5 size-1.5 rounded-full bg-[var(--mtrl-sys-color-primary)]"
                    />
                    <span className="sr-only">
                      <Trans>Pinned</Trans>
                    </span>
                  </>
                )}
                <SportIcon
                  sport={sport}
                  className="size-8 text-[var(--mtrl-sys-color-on-surface)] transition-colors group-hover:text-[var(--mtrl-sys-color-primary)]"
                />
                <span className="w-full truncate text-xs font-semibold text-[var(--mtrl-sys-color-on-surface-variant)] group-hover:text-[var(--mtrl-sys-color-on-surface)]">
                  {sportName(sport)}
                </span>
              </a>
            );
          })}
        </div>
      </section>

      {/* 5. Don't Miss (Live & Upcoming) */}
      {dontMiss.length > 0 && (
        <section className="space-y-3">
          <div className="flex items-center justify-between gap-3">
            <h2 data-ui="media-row-title" className="text-xl font-bold">
              <Trans>Don’t miss</Trans>
            </h2>
            <button
              type="button"
              data-ui="media-row-see-all"
              onClick={onOpenToday}
              className="inline-flex items-center gap-1 rounded-full px-3 py-1 text-xs font-medium"
            >
              <Trans>All today</Trans>
              <PiCaretRightBold className="size-3.5 rtl:-scale-x-100" />
            </button>
          </div>
          <div
            data-nav-row
            data-nav-group
            className="-mx-4 flex gap-3 overflow-x-auto px-4 pb-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden lg:-mx-10 lg:px-10"
          >
            {dontMiss.map((f) => (
              <CompactMatchCard key={f.id} fixture={f} variant="live" />
            ))}
          </div>
        </section>
      )}

      {/* Empty state if user has zero leagues pinned */}
      {!leagues.list.length && (
        <EmptyState
          section="sports"
          meta={<Trans>0 LEAGUES · STANDBY</Trans>}
          title={<Trans>Pin your favourite leagues</Trans>}
          action={{
            label: <Trans>Browse leagues</Trans>,
            onClick: onOpenLeagues,
          }}
        >
          <Trans>
            Choose a sport above or pin leagues to fill your Sports home with
            live matches and latest scores.
          </Trans>
        </EmptyState>
      )}

      <SportsSearchModal
        open={searchOpen}
        onOpenChange={setSearchOpen}
        fixtures={[...todayFixtures, ...yesterdayFixtures]}
      />
    </div>
  );
}

function QuickCircle({
  label,
  href,
  onClick,
  subtle,
  children,
}: {
  label: string;
  href?: string;
  onClick?: () => void;
  subtle?: boolean;
  children: React.ReactNode;
}) {
  const circleClass = cn(
    'flex size-16 items-center justify-center rounded-full border transition-all group-hover:scale-105 group-active:scale-95',
    subtle
      ? 'border-dashed border-[var(--mtrl-sys-color-outline)] bg-transparent text-[var(--mtrl-sys-color-on-surface-variant)]'
      : 'border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-high)] text-[var(--mtrl-sys-color-on-surface)]'
  );
  const inner = (
    <>
      <span className={circleClass}>{children}</span>
      <span className="max-w-[5.25rem] truncate text-xs font-medium text-[var(--mtrl-sys-color-on-surface-variant)] group-hover:text-[var(--mtrl-sys-color-on-surface)]">
        {label}
      </span>
    </>
  );
  if (href) {
    return (
      <a
        href={href}
        className="group flex shrink-0 flex-col items-center gap-2 text-center"
      >
        {inner}
      </a>
    );
  }
  return (
    <button
      type="button"
      onClick={onClick}
      className="group flex shrink-0 flex-col items-center gap-2 text-center"
    >
      {inner}
    </button>
  );
}

function FeaturedMatchCard({ fixture: f }: { fixture: Fixture }) {
  const comp = competition(f.competition);
  const live = isLive(f);
  const { hidden } = useScores(f.id);
  const homeColor = f.home?.color
    ? `#${f.home.color.replace(/^#/, '')}`
    : 'var(--mtrl-sys-color-primary)';
  const awayColor = f.away?.color
    ? `#${f.away.color.replace(/^#/, '')}`
    : 'var(--mtrl-sys-color-outline)';

  return (
    <a
      href={`#${matchPath(f)}`}
      data-ui="sports-hero-card"
      data-nav-card
      className="group relative flex h-48 w-[min(23rem,84vw)] shrink-0 snap-start flex-col justify-between overflow-hidden rounded-2xl border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-low)] p-4 transition-all hover:-translate-y-0.5 active:scale-[0.98] active:rounded-[10px]"
    >
      {/* Subtle dual team-tint stadium atmosphere */}
      <div
        aria-hidden
        className="pointer-events-none absolute inset-0 opacity-20 transition-opacity group-hover:opacity-30 [[data-perf]_&]:hidden"
        style={{
          background: `radial-gradient(circle at 22% 30%, ${homeColor}, transparent 62%), radial-gradient(circle at 78% 30%, ${awayColor}, transparent 62%)`,
        }}
      />
      <div className="relative z-10 flex items-center justify-between gap-2">
        <span className="truncate text-xs font-semibold text-[var(--mtrl-sys-color-on-surface-variant)]">
          {comp?.name ?? f.competition}
        </span>
        {live ? (
          <span className="inline-flex items-center gap-1 rounded-full bg-[var(--mtrl-sys-color-primary)] px-2.5 py-0.5 text-xs font-bold tabular-nums text-[var(--mtrl-sys-color-on-primary)]">
            <span className="size-1.5 rounded-full bg-current" />
            {statusLabel(f)}
          </span>
        ) : (
          <span className="rounded-full bg-[var(--mtrl-sys-color-surface-container-highest)] px-2.5 py-0.5 text-xs font-medium tabular-nums text-[var(--mtrl-sys-color-on-surface-variant)]">
            {statusLabel(f)}
          </span>
        )}
      </div>

      <div className="relative z-10 flex items-center justify-center gap-6 py-1">
        <TeamCrest team={f.home} size="lg" />
        {f.homeScore !== undefined ? (
          <span
            aria-label={hidden ? t`Score hidden` : undefined}
            className="text-2xl font-extrabold tabular-nums tracking-tight text-[var(--mtrl-sys-color-on-surface)]"
            style={{ fontFamily: 'var(--werk-font-display)' }}
          >
            {hidden ? '– –' : `${f.homeScore} – ${f.awayScore}`}
          </span>
        ) : (
          <span className="text-xs font-semibold text-[var(--mtrl-sys-color-on-surface-variant)]">
            vs
          </span>
        )}
        <TeamCrest team={f.away} size="lg" />
      </div>

      <div className="relative z-10 text-center">
        <div
          className="truncate text-sm font-bold leading-tight text-[var(--mtrl-sys-color-on-surface)]"
          style={{ fontFamily: 'var(--werk-font-heading)' }}
        >
          {f.home?.name}
        </div>
        <div
          className="truncate text-sm font-bold leading-tight text-[var(--mtrl-sys-color-on-surface-variant)]"
          style={{ fontFamily: 'var(--werk-font-heading)' }}
        >
          {f.away?.name}
        </div>
      </div>
    </a>
  );
}

function CompactMatchCard({
  fixture: f,
  variant,
}: {
  fixture: Fixture;
  variant: 'result' | 'live';
}) {
  const comp = competition(f.competition);
  const live = isLive(f);
  const { hidden } = useScores(f.id);
  const played = f.homeScore !== undefined;
  const homeLost = played && !hidden && f.winner === 'away';
  const awayLost = played && !hidden && f.winner === 'home';
  const metaLeft =
    variant === 'live' && f.broadcasts[0]
      ? f.broadcasts[0]
      : `${dayLabel(f.start)}${f.status === 'scheduled' ? ` · ${clockTime(Date.parse(f.start))}` : ''}`;

  return (
    <a
      href={`#${matchPath(f)}`}
      data-ui="sports-compact-card"
      data-nav-card
      className="flex w-[min(19.5rem,80vw)] shrink-0 flex-col gap-2.5 rounded-2xl border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-low)] p-3.5 transition-all hover:bg-[var(--mtrl-sys-color-surface-container-high)] active:scale-[0.98] active:rounded-[10px]"
    >
      <div className="flex items-center justify-between gap-2">
        <span className="flex min-w-0 items-center gap-1.5 text-xs font-medium text-[var(--mtrl-sys-color-on-surface-variant)]">
          {comp && <Crest name={comp.name} src={leagueLogo(comp)} size="sm" />}
          <span className="truncate">{comp?.name ?? f.competition}</span>
        </span>
        {live ? (
          <span className="shrink-0 rounded-full bg-[var(--mtrl-sys-color-primary)] px-2 py-0.5 text-xs font-bold tabular-nums text-[var(--mtrl-sys-color-on-primary)]">
            {t`Live` + ` · ${statusLabel(f)}`}
          </span>
        ) : (
          <span className="shrink-0 rounded-full border border-[var(--mtrl-sys-color-outline-variant)] px-2 py-0.5 text-xs font-semibold tabular-nums text-[var(--mtrl-sys-color-on-surface-variant)]">
            {f.status === 'finished' ? t`FT` : statusLabel(f)}
          </span>
        )}
      </div>

      <div className="space-y-1.5">
        <div className="flex items-center justify-between gap-2">
          <span
            className={cn(
              'flex min-w-0 items-center gap-2 text-sm font-semibold',
              homeLost
                ? 'text-[var(--mtrl-sys-color-on-surface-variant)]'
                : 'text-[var(--mtrl-sys-color-on-surface)]'
            )}
          >
            <TeamCrest team={f.home} size="sm" />
            <span className="truncate">{f.home?.name ?? f.title}</span>
          </span>
          {played && (
            <span
              className={cn(
                'text-base font-bold tabular-nums',
                homeLost
                  ? 'text-[var(--mtrl-sys-color-on-surface-variant)]'
                  : 'text-[var(--mtrl-sys-color-on-surface)]'
              )}
            >
              {hidden ? '–' : f.homeScore}
            </span>
          )}
        </div>
        {f.away && (
          <div className="flex items-center justify-between gap-2">
            <span
              className={cn(
                'flex min-w-0 items-center gap-2 text-sm font-semibold',
                awayLost
                  ? 'text-[var(--mtrl-sys-color-on-surface-variant)]'
                  : 'text-[var(--mtrl-sys-color-on-surface)]'
              )}
            >
              <TeamCrest team={f.away} size="sm" />
              <span className="truncate">{f.away.name}</span>
            </span>
            {played && (
              <span
                className={cn(
                  'text-base font-bold tabular-nums',
                  awayLost
                    ? 'text-[var(--mtrl-sys-color-on-surface-variant)]'
                    : 'text-[var(--mtrl-sys-color-on-surface)]'
                )}
              >
                {hidden ? '–' : f.awayScore}
              </span>
            )}
          </div>
        )}
      </div>

      <div className="truncate border-t border-[var(--mtrl-sys-color-outline-variant)]/60 pt-2 text-xs text-[var(--mtrl-sys-color-on-surface-variant)]">
        {[metaLeft, f.venue].filter(Boolean).join(' · ')}
      </div>
    </a>
  );
}

function SportsSearchModal({
  open,
  onOpenChange,
  fixtures,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  fixtures: Fixture[];
}) {
  const [q, setQ] = React.useState('');
  const term = q.trim().toLowerCase();

  const matchingLeagues = React.useMemo(
    () =>
      term
        ? COMPETITIONS.filter(
            (c) =>
              c.name.toLowerCase().includes(term) ||
              c.region.toLowerCase().includes(term) ||
              sportName(c.sport).toLowerCase().includes(term)
          ).slice(0, 8)
        : COMPETITIONS.filter((c) => c.popular).slice(0, 6),
    [term]
  );

  const matchingFixtures = React.useMemo(() => {
    if (!term) return [];
    const seen = new Set<string>();
    return fixtures
      .filter((f) => {
        if (seen.has(f.id)) return false;
        const hay = `${f.title} ${f.home?.name ?? ''} ${f.away?.name ?? ''} ${f.venue ?? ''}`.toLowerCase();
        if (!hay.includes(term)) return false;
        seen.add(f.id);
        return true;
      })
      .slice(0, 8);
  }, [fixtures, term]);

  return (
    <Modal
      data-ui="dialog"
      data-name="sports-search"
      open={open}
      onOpenChange={onOpenChange}
      title={t`Search sports`}
      contentClass="max-w-lg"
    >
      <div className="space-y-4">
        <div className="relative">
          <WerkIcon
            name="search"
            size={18}
            className="pointer-events-none absolute start-3.5 top-1/2 -translate-y-1/2 text-[var(--mtrl-sys-color-on-surface-variant)]"
          />
          <input
            type="search"
            autoFocus
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder={t`Search leagues or today’s matches…`}
            className="h-11 w-full rounded-full border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-low)] pe-4 ps-10 text-sm text-[var(--mtrl-sys-color-on-surface)] placeholder:text-[var(--mtrl-sys-color-on-surface-variant)] focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--ring)]"
          />
        </div>

        {term && !matchingFixtures.length && !matchingLeagues.length && (
          <div className="flex flex-col items-center gap-2 rounded-2xl border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-low)] px-4 py-6 text-center">
            <p className="text-sm text-[var(--mtrl-sys-color-on-surface-variant)]">
              <Trans>No matching leagues or matches.</Trans>
            </p>
            <button
              type="button"
              onClick={() => setQ('')}
              className="rounded-full bg-[var(--mtrl-sys-color-surface-container-high)] px-3.5 py-1.5 text-xs font-semibold text-[var(--mtrl-sys-color-on-surface)]"
            >
              <Trans>Clear</Trans>
            </button>
          </div>
        )}

        {matchingFixtures.length > 0 && (
          <div className="space-y-1.5">
            <div className="text-xs font-semibold text-[var(--mtrl-sys-color-on-surface-variant)]">
              <Trans>Matches</Trans>
            </div>
            <div className="werk-m3e-group">
              {matchingFixtures.map((f) => (
                <button
                  key={f.id}
                  type="button"
                  onClick={() => {
                    onOpenChange(false);
                    navigate(matchPath(f));
                  }}
                  className="werk-m3e-group-item flex w-full items-center justify-between gap-2 px-3.5 py-2.5 text-start text-sm hover:bg-[var(--mtrl-sys-color-surface-container-high)]"
                >
                  <span className="truncate font-medium">{f.title}</span>
                  <span className="shrink-0 text-xs tabular-nums text-[var(--mtrl-sys-color-on-surface-variant)]">
                    {statusLabel(f)}
                  </span>
                </button>
              ))}
            </div>
          </div>
        )}

        {matchingLeagues.length > 0 && (
          <div className="space-y-1.5">
            <div className="text-xs font-semibold text-[var(--mtrl-sys-color-on-surface-variant)]">
              {term ? <Trans>Leagues</Trans> : <Trans>Popular leagues</Trans>}
            </div>
            <div className="werk-m3e-group">
              {matchingLeagues.map((c) => (
                <button
                  key={c.key}
                  type="button"
                  onClick={() => {
                    onOpenChange(false);
                    navigate(to.competition(c.key));
                  }}
                  className="werk-m3e-group-item flex w-full items-center gap-3 px-3.5 py-2.5 text-start text-sm hover:bg-[var(--mtrl-sys-color-surface-container-high)]"
                >
                  <Crest name={c.name} src={leagueLogo(c)} size="sm" />
                  <span className="min-w-0 flex-1 truncate font-medium">
                    {c.name}
                  </span>
                  <span className="text-xs text-[var(--mtrl-sys-color-on-surface-variant)]">
                    {c.region}
                  </span>
                </button>
              ))}
            </div>
          </div>
        )}
      </div>
    </Modal>
  );
}

function DaySwitch({ day }: { day: string }) {
  const [, setDate] = useSearchParam('date');
  const go = (next: string) => setDate(next === today() ? undefined : next);
  return (
    <span data-ui="day-switch" data-nav-row>
      <button
        type="button"
        aria-label={t`Previous day`}
        onClick={() => go(addDays(day, -1))}
      >
        <PiCaretLeftBold className="rtl:-scale-x-100" />
      </button>
      <button type="button" onClick={() => go(today())}>
        {day === today() ? <Trans>Today</Trans> : dayLabel(noon(day))}
      </button>
      <button
        type="button"
        aria-label={t`Next day`}
        onClick={() => go(addDays(day, 1))}
      >
        <PiCaretRightBold className="rtl:-scale-x-100" />
      </button>
    </span>
  );
}

function Today({
  day,
  liveOnly,
  setLiveOnly,
  onChooseLeagues,
}: {
  day: string;
  liveOnly: boolean;
  setLiveOnly: (next: boolean) => void;
  onChooseLeagues: () => void;
}) {
  const [, setDate] = useSearchParam('date');
  const leagues = useLeaguePins();
  const teams = useTeamPins();
  const hub = useHub(day, leagues.list, leagues.list.length > 0);
  const liveCount = hub.data?.live ?? 0;
  const all = hub.data?.groups.flatMap((g) => g.fixtures) ?? [];
  const lead = leadMatch(all, followsMatch(teams.has));
  const [leagueFilter, setLeagueFilter] = React.useState<string | null>(null);
  const availableLeagues = React.useMemo(
    () => (hub.data?.groups ?? []).map((g) => g.competition),
    [hub.data?.groups]
  );
  const activeLeague = availableLeagues.some((c) => c.key === leagueFilter)
    ? leagueFilter
    : null;
  const groups = (hub.data?.groups ?? [])
    .filter((g) => !activeLeague || g.competition.key === activeLeague)
    .map((g) => ({
      ...g,
      fixtures: liveOnly ? g.fixtures.filter(isLive) : g.fixtures,
    }))
    .filter((g) => g.fixtures.length);
  const retry = () => void hub.refetch();

  if (!leagues.list.length)
    return (
      <EmptyState
        section="sports"
        meta={<Trans>0 LEAGUES · STANDBY</Trans>}
        title={<Trans>Pick your leagues</Trans>}
        action={{
          label: <Trans>Choose leagues</Trans>,
          onClick: onChooseLeagues,
        }}
      >
        <Trans>Today shows the matches of the leagues you choose.</Trans>
      </EmptyState>
    );

  if (hub.isError && !hub.data)
    return (
      <EmptyState
        section="sports"
        meta={<Trans>00 / SPORTS</Trans>}
        title={<Trans>Sports could not be read</Trans>}
        retry={retry}
      >
        <Trans>
          The scores service did not answer. Check the connection and try again.
        </Trans>
      </EmptyState>
    );

  if (hub.isLoading && !hub.data)
    return (
      <div className="mt-6 space-y-4">
        <Skeleton className="h-36 w-full rounded-3xl" />
        <Skeleton className="h-24 w-full rounded-2xl" />
        <Skeleton className="h-24 w-full rounded-2xl" />
      </div>
    );

  return (
    <div className="mt-5 space-y-6">
      {lead && <LeadMatch fixture={lead} />}

      <div className="flex flex-wrap items-center gap-2">
        {liveCount > 0 && (
          <button
            type="button"
            data-ui="sports-pill"
            aria-pressed={liveOnly}
            onClick={() => setLiveOnly(!liveOnly)}
          >
            <Trans>Live ({liveCount})</Trans>
          </button>
        )}
        {availableLeagues.length > 1 && (
          <>
            <button
              type="button"
              data-ui="sports-pill"
              aria-pressed={!activeLeague}
              onClick={() => setLeagueFilter(null)}
            >
              <Trans>All leagues</Trans>
            </button>
            {availableLeagues.map((c) => (
              <button
                key={c.key}
                type="button"
                data-ui="sports-pill"
                aria-pressed={activeLeague === c.key}
                onClick={() =>
                  setLeagueFilter(activeLeague === c.key ? null : c.key)
                }
              >
                {c.name}
              </button>
            ))}
          </>
        )}
        <button
          type="button"
          data-ui="sports-pill"
          className="ms-auto"
          onClick={retry}
        >
          <PiArrowClockwiseBold />
          <Trans>Refresh</Trans>
        </button>
      </div>

      {groups.length === 0 ? (
        <EmptyState
          title={
            liveOnly ? (
              <Trans>Nothing live right now</Trans>
            ) : (
              <Trans>No matches on this day</Trans>
            )
          }
          action={
            liveOnly
              ? {
                  label: <Trans>Show all today</Trans>,
                  onClick: () => setLiveOnly(false),
                }
              : {
                  label: <Trans>Next day</Trans>,
                  onClick: () => setDate(addDays(day, 1)),
                }
          }
        />
      ) : (
        groups.map((g) => (
          <section key={g.competition.key} data-ui="sports-section">
            <div className="flex items-center justify-between">
              <Anchor
                href={`#${to.competition(g.competition.key)}`}
                className="flex items-center gap-2 font-bold"
              >
                <Crest
                  name={g.competition.name}
                  src={leagueLogo(g.competition)}
                  size="sm"
                />
                <span>{g.competition.name}</span>
              </Anchor>
            </div>
            {g.fixtures.length <= 3 ? (
              <Strip>
                {g.fixtures.map((f) => (
                  <FixtureCard key={f.id} fixture={f} />
                ))}
              </Strip>
            ) : (
              <div data-ui="fixture-list">
                {g.fixtures.map((f) => (
                  <FixtureRow key={f.id} fixture={f} />
                ))}
              </div>
            )}
          </section>
        ))
      )}
    </div>
  );
}
