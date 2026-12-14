import { t } from '@lingui/core/macro';
import { settings, useSetting } from '@/lib/settings';
import { useHub } from '@/lib/sports/data';
import { FixtureCard, Strip } from './parts';
import { today } from './days';
import { followsMatch } from './lead';
import { useTeamPins } from './pins';

/** Today's matches in the user's leagues, on home. */
export function SportsRow() {
  const [place] = useSetting(settings.interface.sports);
  return place === 'home' ? <Today /> : null;
}

function Today() {
  const [leagues] = useSetting(settings.interface.sportsLeagues);
  const hub = useHub(today(), leagues);
  const follows = followsMatch(useTeamPins().has);
  // Your team's match leads, then what's on, then by kickoff.
  const fixtures = (hub.data?.groups.flatMap((g) => g.fixtures) ?? [])
    .filter((f) => f.status !== 'finished' && f.status !== 'cancelled')
    .sort(
      (a, b) =>
        Number(follows(b)) - Number(follows(a)) ||
        Number(b.status !== 'scheduled') - Number(a.status !== 'scheduled') ||
        a.start.localeCompare(b.start)
    )
    .slice(0, 12);
  // Its place is held while loading, so the rows under it don't jump.
  if (hub.isLoading)
    return (
      <Strip row title={t`Sports today`}>
        {[0, 1, 2, 3, 4].map((i) => (
          <div key={i} data-ui="fixture-card" data-loading aria-hidden />
        ))}
      </Strip>
    );
  if (!fixtures.length) return null;
  return (
    <Strip row title={t`Sports today`}>
      {fixtures.map((f) => (
        <FixtureCard key={f.id} fixture={f} />
      ))}
    </Strip>
  );
}
