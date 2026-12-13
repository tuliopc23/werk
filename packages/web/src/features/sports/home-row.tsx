import { t } from '@lingui/core/macro';
import { settings, useSetting } from '@/lib/settings';
import { useHub } from '@/lib/sports/data';
import { FixtureCard, Strip } from './parts';
import { today } from './days';

/** Today's matches in the user's leagues, on home. */
export function SportsRow() {
  const [place] = useSetting(settings.interface.sports);
  return place === 'home' ? <Today /> : null;
}

function Today() {
  const [leagues] = useSetting(settings.interface.sportsLeagues);
  const hub = useHub(today(), leagues);
  const fixtures = (hub.data?.groups.flatMap((g) => g.fixtures) ?? [])
    .filter((f) => f.status !== 'finished' && f.status !== 'cancelled')
    .sort(
      (a, b) =>
        Number(b.status !== 'scheduled') - Number(a.status !== 'scheduled') ||
        a.start.localeCompare(b.start)
    )
    .slice(0, 12);
  if (!fixtures.length) return null;
  return (
    <Strip row title={t`Sports today`}>
      {fixtures.map((f) => (
        <FixtureCard key={f.id} fixture={f} />
      ))}
    </Strip>
  );
}
