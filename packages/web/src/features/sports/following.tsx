import { createWerkIcon } from '@aiostreams/ui/icons';
import { Trans } from '@lingui/react/macro';
import { Skeleton } from '@aiostreams/ui/skeleton';
import { competition } from '@aiostreams/core/src/sports/catalog';
import { Anchor } from '@/components/anchor';
import { EmptyState } from '@/components/empty-state';
import { to } from '@/lib/paths';
import { isLive, useTeam } from '@/lib/sports/data';
import { FixtureRow, TeamCrest } from './parts';
import { useTeamPins } from './pins';

const PiArrowClockwiseBold = createWerkIcon('refresh');

/** A followed team is pinned as `sport/league/teamId`. */
export function splitTeamPin(id: string): { league: string; teamId: string } {
  const cut = id.lastIndexOf('/');
  return { league: id.slice(0, cut), teamId: id.slice(cut + 1) };
}

/** Each followed team with its match on now or next, and its latest result. */
export function Following({ onFind }: { onFind: () => void }) {
  const teams = useTeamPins();
  if (!teams.list.length)
    return (
      <EmptyState
        title={<Trans>No teams followed yet</Trans>}
        action={{ label: <Trans>Find a team</Trans>, onClick: onFind }}
      >
        <Trans>
          Open a team from its competition and choose Follow. Its next match and
          latest result show here, and its matches lead the Today page.
        </Trans>
      </EmptyState>
    );
  return (
    <div data-ui="followed-teams" data-nav-start>
      {teams.list.map((id) => (
        <FollowedTeam key={id} id={id} />
      ))}
    </div>
  );
}

function FollowedTeam({ id }: { id: string }) {
  const { league, teamId } = splitTeamPin(id);
  const found = useTeam(league, teamId);
  const detail = found.data;
  const next = detail?.upcoming[0];
  const last = detail?.results[0];
  const leagueName = competition(league)?.name;
  return (
    <section data-ui="followed-team" data-live={isLive(next) || undefined}>
      <Anchor data-ui="followed-team-head" href={`#${to.team(league, teamId)}`}>
        <TeamCrest team={detail?.team} />
        <span className="min-w-0">
          <strong className="block truncate">
            {detail?.team.name ?? leagueName}
          </strong>
          {detail && leagueName && <small>{leagueName}</small>}
        </span>
      </Anchor>
      {found.isLoading && <Skeleton className="h-14 w-full rounded-2xl" />}
      {found.isError && !detail && (
        <button
          type="button"
          data-ui="followed-team-retry"
          onClick={() => void found.refetch()}
        >
          <PiArrowClockwiseBold aria-hidden />
          <Trans>This team could not be read. Retry</Trans>
        </button>
      )}
      {detail && (
        <div data-ui="fixture-list">
          {next && <FixtureRow fixture={next} dated />}
          {last && <FixtureRow fixture={last} dated />}
          {!next && !last && (
            <p className="text-[--muted]">
              <Trans>No matches to show for this team.</Trans>
            </p>
          )}
        </div>
      )}
    </section>
  );
}
