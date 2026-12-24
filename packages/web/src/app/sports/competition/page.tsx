import { createWerkIcon } from '@aiostreams/ui/icons';
import React from 'react';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import { Skeleton } from '@aiostreams/ui/skeleton';
import { competition } from '@aiostreams/core/src/sports/catalog';
import { EmptyState } from '@/components/empty-state';
import { PageBody, PageHeader } from '@/components/shell/page';
import { BackButton } from '@/components/back-button';
import { PillTabs } from '@/components/pill-tabs';
import { useSearchParam } from '@/hooks/use-search-param';
import { to } from '@/lib/paths';
import { dayLabel, dateFormat } from '@/lib/format';
import { useMatches, useStandings, useTeams } from '@/lib/sports/data';
import {
  Crest,
  Empty,
  FixtureRow,
  SpoilerToggle,
  StandingsTable,
  TeamCrest,
  leagueLogo,
  useWerkThemeChange,
} from '@/features/sports/parts';
import { addMonths, noon, thisMonth, today } from '@/features/sports/days';
import { useLeaguePins } from '@/features/sports/pins';

const PiCaretLeftBold = createWerkIcon('chevron_left');
const PiCaretRightBold = createWerkIcon('chevron_right');
const PiStarBold = createWerkIcon('star');
const PiStarFill = createWerkIcon('star', true);

export function CompetitionPage({
  league,
  tab,
  month,
}: {
  league: string;
  tab?: string;
  month?: string;
}) {
  useWerkThemeChange();
  const c = competition(league);
  const pins = useLeaguePins();
  const [, setTab] = useSearchParam('tab');
  const [, setMonth] = useSearchParam('month');
  const tabs = [
    { value: 'matches', label: t`Matches` },
    { value: 'standings', label: t`Standings` },
    { value: 'teams', label: t`Teams` },
  ];
  const shown = tabs.find((x) => x.value === tab)?.value ?? 'matches';
  const value = month && /^\d{4}-\d{2}$/.test(month) ? month : thisMonth();

  return (
    <PageBody>
      <PageHeader
        title={
          <span className="flex items-center gap-3">
            <BackButton fallback={to.sports()} />
            {c && <Crest name={c.name} src={leagueLogo(c)} />}
            {c?.name ?? league}
          </span>
        }
        actions={
          <>
            <button
              type="button"
              data-ui="sports-pill"
              aria-pressed={pins.has(league)}
              onClick={() => pins.toggle(league)}
            >
              {pins.has(league) ? <PiStarFill /> : <PiStarBold />}
              {pins.has(league) ? <Trans>Pinned</Trans> : <Trans>Pin</Trans>}
            </button>
            <SpoilerToggle />
          </>
        }
      />
      <PillTabs
        name="sports"
        options={tabs}
        value={shown}
        onChange={(next) => setTab(next === 'matches' ? undefined : next)}
      />
      {shown === 'matches' && (
        <Matches
          league={league}
          month={value}
          onMonth={(next) => setMonth(next === thisMonth() ? undefined : next)}
        />
      )}
      {shown === 'standings' && <Standings league={league} />}
      {shown === 'teams' && <Teams league={league} />}
    </PageBody>
  );
}

function Matches({
  league,
  month,
  onMonth,
}: {
  league: string;
  month: string;
  onMonth: (next: string) => void;
}) {
  const matches = useMatches(league, month);
  const days = new Map<string, NonNullable<typeof matches.data>>();
  for (const f of matches.data ?? []) {
    const day = dayLabel(f.start);
    days.set(day, [...(days.get(day) ?? []), f]);
  }
  const name = dateFormat({ month: 'long', year: 'numeric' }).format(
    new Date(noon(month))
  );
  // This month opens at what is on next, not at what is over.
  const next =
    month === thisMonth()
      ? (matches.data ?? []).find((f) => f.start.slice(0, 10) >= today())
      : undefined;
  // Once a month: a later poll must not pull the page back.
  const scrolled = React.useRef('');
  const reveal = (el: HTMLElement | null) => {
    if (!el || scrolled.current === month) return;
    scrolled.current = month;
    el.scrollIntoView({ block: 'nearest' });
  };
  return (
    <div data-nav-start className="space-y-6">
      <span data-ui="day-switch" className="w-fit">
        <button
          type="button"
          aria-label={t`Previous month`}
          onClick={() => onMonth(addMonths(month, -1))}
        >
          <PiCaretLeftBold className="rtl:-scale-x-100" />
        </button>
        <button type="button" onClick={() => onMonth(thisMonth())}>
          {name}
        </button>
        <button
          type="button"
          aria-label={t`Next month`}
          onClick={() => onMonth(addMonths(month, 1))}
        >
          <PiCaretRightBold className="rtl:-scale-x-100" />
        </button>
      </span>
      {matches.isLoading && <Skeleton className="h-64 w-full rounded-3xl" />}
      {matches.isError && !matches.data && (
        <EmptyState
          title={<Trans>Sports could not be read</Trans>}
          retry={() => void matches.refetch()}
        >
          <Trans>
            The scores service did not answer. Check the connection and try
            again.
          </Trans>
        </EmptyState>
      )}
      {matches.data && !matches.data.length && (
        <Empty>
          <Trans>No matches this month.</Trans>
        </Empty>
      )}
      {[...days].map(([day, fixtures]) => (
        <section
          key={day}
          data-ui="sports-section"
          ref={
            next && fixtures.some((f) => f.id === next.id) ? reveal : undefined
          }
        >
          <h2>{day}</h2>
          <div data-ui="fixture-list">
            {fixtures.map((f) => (
              <FixtureRow key={f.id} fixture={f} />
            ))}
          </div>
        </section>
      ))}
    </div>
  );
}

function Standings({ league }: { league: string }) {
  const tables = useStandings(league);
  if (tables.isLoading) return <Skeleton className="h-96 w-full rounded-3xl" />;
  if (!tables.data?.length)
    return (
      <Empty>
        <Trans>No table for this competition.</Trans>
      </Empty>
    );
  return (
    <div data-nav-start className="space-y-8">
      {tables.data.map((group) => (
        <section key={group.name} data-ui="sports-section">
          {tables.data.length > 1 && <h2>{group.name}</h2>}
          <StandingsTable rows={group.rows} league={league} />
        </section>
      ))}
    </div>
  );
}

function Teams({ league }: { league: string }) {
  const teams = useTeams(league);
  if (teams.isLoading) return <Skeleton className="h-96 w-full rounded-3xl" />;
  if (!teams.data?.length)
    return (
      <Empty>
        <Trans>No teams listed.</Trans>
      </Empty>
    );
  return (
    <div data-ui="team-grid" data-nav-start data-nav-wrap data-nav-group>
      {teams.data.map((team) => (
        <a key={team.id} href={`#${to.team(league, team.id)}`}>
          <TeamCrest team={team} size="lg" />
          <span className="truncate">{team.shortName}</span>
        </a>
      ))}
    </div>
  );
}
