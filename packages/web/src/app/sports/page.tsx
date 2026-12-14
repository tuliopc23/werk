import React from 'react';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import {
  PiCaretLeftBold,
  PiCaretRightBold,
  PiMagnifyingGlassBold,
  PiPlusBold,
} from 'react-icons/pi';
import { Skeleton } from '@aiostreams/ui/skeleton';
import { competition } from '@aiostreams/core/src/sports/catalog';
import { PageBody, PageHeader } from '@/components/shell/page';
import { SectionSwitch } from '@/components/shell/nav/sections';
import { useSearchParam } from '@/hooks/use-search-param';
import { navigate, to } from '@/lib/paths';
import { dayLabel } from '@/lib/format';
import { isLive, useHub } from '@/lib/sports/data';
import {
  Crest,
  Empty,
  FixtureCard,
  FixtureRow,
  SpoilerToggle,
  Strip,
  leagueLogo,
} from '@/features/sports/parts';
import { addDays, noon, today } from '@/features/sports/days';
import { LeaguePicker } from '@/features/sports/league-picker';
import { useLeaguePins, useTeamPins } from '@/features/sports/pins';
import { followsMatch, leadMatch } from '@/features/sports/lead';
import { LeadMatch } from '@/features/sports/watch';

export function SportsPage({ date }: { date?: string }) {
  const day = date && /^\d{4}-\d{2}-\d{2}$/.test(date) ? date : today();
  const [, setDate] = useSearchParam('date');
  const go = (next: string) => setDate(next === today() ? undefined : next);
  const leagues = useLeaguePins();
  const teams = useTeamPins();
  const [picking, setPicking] = React.useState(false);
  const [liveOnly, setLiveOnly] = React.useState(false);
  const hub = useHub(day, leagues.list);
  const liveCount = hub.data?.live ?? 0;
  const all = hub.data?.groups.flatMap((g) => g.fixtures) ?? [];
  const follows = followsMatch(teams.has);
  const lead = leadMatch(all, follows);
  const weight = (f: (typeof all)[number]) =>
    (isLive(f) ? 4 : 0) +
    (follows(f) ? 2 : 0) +
    (f.status === 'scheduled' ? 1 : 0);
  const featured = [...all]
    .filter((f) => f !== lead)
    .sort((a, b) => weight(b) - weight(a) || a.start.localeCompare(b.start))
    .slice(0, 6);
  const groups = (hub.data?.groups ?? [])
    .map((g) => ({
      ...g,
      fixtures: liveOnly ? g.fixtures.filter(isLive) : g.fixtures,
    }))
    .filter((g) => g.fixtures.length);

  return (
    <PageBody>
      <SectionSwitch />
      <PageHeader
        title={<Trans>Sports</Trans>}
        actions={
          <>
            <span data-ui="day-switch">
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
            <SpoilerToggle />
          </>
        }
      />

      <Strip className="!mt-5">
        <button
          type="button"
          data-ui="quick-jump"
          onClick={() => navigate(to.search())}
        >
          <span data-ui="crest" data-size="md" data-round>
            <PiMagnifyingGlassBold />
          </span>
          <span>
            <Trans>Search</Trans>
          </span>
        </button>
        {leagues.list.map((key) => {
          const c = competition(key);
          return (
            c && (
              <button
                key={key}
                type="button"
                data-ui="quick-jump"
                onClick={() => navigate(to.competition(key))}
              >
                <Crest name={c.name} src={leagueLogo(c)} />
                <span>{c.name}</span>
              </button>
            )
          );
        })}
        <button
          type="button"
          data-ui="quick-jump"
          onClick={() => setPicking(true)}
        >
          <span data-ui="crest" data-size="md" data-round>
            <PiPlusBold />
          </span>
          <span>
            <Trans>Leagues</Trans>
          </span>
        </button>
      </Strip>

      {hub.isError && !hub.data && (
        <Empty>
          <Trans>Sports data is unavailable right now.</Trans>
        </Empty>
      )}
      {hub.isLoading && <Skeleton className="h-64 w-full rounded-3xl" />}

      {lead && !liveOnly && <LeadMatch fixture={lead} />}

      {!!featured.length && !liveOnly && (
        <Strip title={t`Featured`}>
          {featured.map((f) => (
            <FixtureCard key={f.id} fixture={f} />
          ))}
        </Strip>
      )}

      <div data-nav-start className="space-y-8">
        {groups.map((g) => (
          <section key={g.competition.key} data-ui="sports-section">
            <h2>
              <a href={`#${to.competition(g.competition.key)}`}>
                {g.competition.name}
              </a>
            </h2>
            <div data-ui="fixture-list">
              {g.fixtures.map((f) => (
                <FixtureRow key={f.id} fixture={f} />
              ))}
            </div>
          </section>
        ))}
        {!!hub.data && !groups.length && (
          <Empty>
            {liveOnly ? (
              <Trans>Nothing is live right now.</Trans>
            ) : (
              <Trans>No matches in your leagues on this day.</Trans>
            )}
          </Empty>
        )}
        {hub.data?.partial && (
          <Empty>
            <Trans>Some leagues could not be read.</Trans>
          </Empty>
        )}
      </div>

      {!!hub.data?.latest.length && !liveOnly && (
        <Strip title={t`Latest results`}>
          {hub.data.latest.map((f) => (
            <FixtureCard key={f.id} fixture={f} />
          ))}
        </Strip>
      )}
      <LeaguePicker open={picking} onClose={() => setPicking(false)} />
    </PageBody>
  );
}
