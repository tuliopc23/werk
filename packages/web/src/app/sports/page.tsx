import { createWerkIcon } from '@aiostreams/ui/icons';
import React from 'react';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import { Skeleton } from '@aiostreams/ui/skeleton';
import { PageBody, PageHeader } from '@/components/shell/page';
import { SectionSwitch } from '@/components/shell/nav/sections';
import { PillTabs } from '@/components/pill-tabs';
import { EmptyState } from '@/components/empty-state';
import { useSearchParam } from '@/hooks/use-search-param';
import { to } from '@/lib/paths';
import { dayLabel } from '@/lib/format';
import { isLive, useHub } from '@/lib/sports/data';
import {
  FixtureCard,
  FixtureRow,
  SpoilerToggle,
  Strip,
} from '@/features/sports/parts';
import { addDays, noon, today } from '@/features/sports/days';
import { useLeaguePins, useTeamPins } from '@/features/sports/pins';
import { followsMatch, leadMatch } from '@/features/sports/lead';
import { LeadMatch } from '@/features/sports/watch';
import { Following } from '@/features/sports/following';
import { Competitions } from '@/features/sports/competitions';
import { Anchor } from '@/components/anchor';

const PiArrowClockwiseBold = createWerkIcon('refresh');
const PiCaretLeftBold = createWerkIcon('chevron_left');
const PiCaretRightBold = createWerkIcon('chevron_right');

type Tab = 'today' | 'following' | 'competitions';

export function SportsPage({ date, tab }: { date?: string; tab?: string }) {
  const [, setTab] = useSearchParam('tab');
  const tabs: { value: Tab; label: string }[] = [
    { value: 'today', label: t`Today` },
    { value: 'following', label: t`Following` },
    { value: 'competitions', label: t`Competitions` },
  ];
  const shown = tabs.find((x) => x.value === tab)?.value ?? 'today';
  const show = (next: Tab) => setTab(next === 'today' ? undefined : next);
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
        className="!mt-5"
      />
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
      <EmptyState title={<Trans>Sports could not be read</Trans>} retry={retry}>
        <Trans>
          The scores service did not answer. Check the connection and try again.
        </Trans>
      </EmptyState>
    );

  return (
    <>
      {hub.isLoading && <Skeleton className="h-64 w-full rounded-3xl" />}

      {lead && !liveOnly && <LeadMatch fixture={lead} />}

      {(!!liveCount || liveOnly || availableLeagues.length > 1) && (
        <div className="flex flex-wrap items-center gap-2">
          {(!!liveCount || liveOnly) && (
            <button
              type="button"
              data-ui="sports-pill"
              aria-pressed={liveOnly}
              onClick={() => setLiveOnly(!liveOnly)}
            >
              <i data-ui="live-dot" />
              <Trans>Live now ({liveCount})</Trans>
            </button>
          )}
          {availableLeagues.length > 1 && (
            <>
              <button
                type="button"
                data-ui="sports-pill"
                aria-pressed={activeLeague === null}
                onClick={() => setLeagueFilter(null)}
              >
                <Trans>All leagues</Trans>
              </button>
              {availableLeagues.map((comp) => (
                <button
                  key={comp.key}
                  type="button"
                  data-ui="sports-pill"
                  aria-pressed={activeLeague === comp.key}
                  onClick={() =>
                    setLeagueFilter(activeLeague === comp.key ? null : comp.key)
                  }
                >
                  {comp.name}
                </button>
              ))}
            </>
          )}
        </div>
      )}

      <div data-nav-start className="space-y-8">
        {groups.map((g) => (
          <section key={g.competition.key} data-ui="sports-section">
            <h2>
              <Anchor href={`#${to.competition(g.competition.key)}`}>
                {g.competition.name}
              </Anchor>
            </h2>
            <div data-ui="fixture-list">
              {g.fixtures.map((f) => (
                <FixtureRow key={f.id} fixture={f} />
              ))}
            </div>
          </section>
        ))}
        {!!hub.data &&
          !groups.length &&
          (liveOnly ? (
            <EmptyState
              action={{
                label: <Trans>Show every match</Trans>,
                onClick: () => setLiveOnly(false),
              }}
            >
              <Trans>Nothing is live right now.</Trans>
            </EmptyState>
          ) : (
            <EmptyState
              action={{
                label: <Trans>Next day</Trans>,
                onClick: () => setDate(addDays(day, 1)),
              }}
            >
              <Trans>No matches in your leagues on this day.</Trans>
            </EmptyState>
          ))}
        {hub.data?.partial && (
          <button type="button" data-ui="sports-partial" onClick={retry}>
            <PiArrowClockwiseBold aria-hidden />
            <Trans>Some leagues could not be read. Retry</Trans>
          </button>
        )}
      </div>

      {!!hub.data?.latest.length && !liveOnly && (
        <Strip title={t`Latest results`}>
          {hub.data.latest.map((f) => (
            <FixtureCard key={f.id} fixture={f} />
          ))}
        </Strip>
      )}
    </>
  );
}
