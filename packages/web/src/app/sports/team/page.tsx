import { createWerkIcon } from '@aiostreams/ui/icons';
import { Trans } from '@lingui/react/macro';
import { t } from '@lingui/core/macro';
import { Skeleton } from '@aiostreams/ui/skeleton';
import { EmptyState } from '@/components/empty-state';
import { PageBody, PageHeader } from '@/components/shell/page';
import { BackButton } from '@/components/back-button';
import { to } from '@/lib/paths';
import { useTeam } from '@/lib/sports/data';
import {
  FixtureCard,
  FixtureRow,
  FormDots,
  SpoilerToggle,
  StandingsTable,
  TeamCrest,
} from '@/features/sports/parts';
import { useTeamPins } from '@/features/sports/pins';

const PiStarBold = createWerkIcon('star');
const PiStarFill = createWerkIcon('star', true);

export function TeamPage({
  league,
  teamId,
}: {
  league: string;
  teamId: string;
}) {
  const found = useTeam(league, teamId);
  const pins = useTeamPins();
  const id = `${league}/${teamId}`;
  const detail = found.data;
  const next = detail?.upcoming[0];
  const form = detail?.results
    .slice(0, 5)
    .reverse()
    .flatMap((f) => {
      const side = f.home?.id === teamId ? 'home' : 'away';
      return f.homeScore === undefined
        ? []
        : [
            !f.winner
              ? ('D' as const)
              : f.winner === side
                ? ('W' as const)
                : ('L' as const),
          ];
    });
  return (
    <PageBody>
      <PageHeader
        title={
          <span className="flex items-center gap-3">
            <BackButton fallback={to.competition(league)} />
            <TeamCrest team={detail?.team} />
            {detail?.team.name}
          </span>
        }
        beside={<FormDots form={form} />}
        actions={
          <>
            <button
              type="button"
              data-ui="sports-pill"
              aria-pressed={pins.has(id)}
              onClick={() => pins.toggle(id)}
            >
              {pins.has(id) ? <PiStarFill /> : <PiStarBold />}
              {pins.has(id) ? <Trans>Following</Trans> : <Trans>Follow</Trans>}
            </button>
            <SpoilerToggle />
          </>
        }
      />
      {found.isLoading && <Skeleton className="h-64 w-full rounded-3xl" />}
      {found.isError && !detail && (
        <EmptyState
          title={<Trans>Sports could not be read</Trans>}
          retry={() => void found.refetch()}
        >
          <Trans>
            The scores service did not answer. Check the connection and try
            again.
          </Trans>
        </EmptyState>
      )}
      {detail && (
        <div data-nav-start className="space-y-8">
          {next && (
            <section data-ui="sports-section">
              <h2>
                <Trans>Next match</Trans>
              </h2>
              <FixtureCard fixture={next} />
            </section>
          )}
          {!!detail.standings.length && (
            <section data-ui="sports-section">
              <h2>
                <Trans>Table</Trans>
              </h2>
              <StandingsTable
                rows={detail.standings}
                league={league}
                highlight={teamId}
              />
            </section>
          )}
          {[
            { title: t`Recent results`, list: detail.results },
            { title: t`Coming up`, list: detail.upcoming.slice(1) },
          ].map(
            (part) =>
              !!part.list.length && (
                <section key={part.title} data-ui="sports-section">
                  <h2>{part.title}</h2>
                  <div data-ui="fixture-list">
                    {part.list.map((f) => (
                      <FixtureRow key={f.id} fixture={f} dated league />
                    ))}
                  </div>
                </section>
              )
          )}
        </div>
      )}
    </PageBody>
  );
}
