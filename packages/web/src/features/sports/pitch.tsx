import { Trans } from '@lingui/react/macro';
import type {
  LineupPlayer,
  TeamLineup,
} from '@aiostreams/core/src/sports/types';

/** How far up the pitch a position stands, from the goal line. */
function depth(position = ''): number {
  const p = position.toUpperCase();
  if (p === 'G' || p === 'GK') return 0;
  if (/^(F|ST|CF|LF|RF)\b/.test(p)) return 5;
  if (p.startsWith('AM') || /^(LW|RW)$/.test(p)) return 4;
  if (p.startsWith('DM')) return 2;
  if (/^(CD|CB|LB|RB|D|SW)\b|^[LR]?CB/.test(p)) return 1;
  return 3;
}

const flank = (position = '') =>
  /(^L|-L$)/i.test(position) ? 0 : /(^R|-R$)/i.test(position) ? 2 : 1;

/** Starters in rows matching the formation, keeper first; null when it can't be told. */
function rows(lineup: TeamLineup): LineupPlayer[][] | null {
  const starters = lineup.players.filter((p) => p.starter);
  const counts = lineup.formation?.split('-').map(Number);
  if (
    !counts ||
    starters.length !== 11 ||
    counts.reduce((a, b) => a + b, 0) !== 10
  )
    return null;
  const ordered = [...starters].sort(
    (a, b) => depth(a.position) - depth(b.position)
  );
  let at = 1;
  return [
    ordered.slice(0, 1),
    ...counts.map((n) =>
      ordered
        .slice(at, (at += n))
        .sort((a, b) => flank(a.position) - flank(b.position))
    ),
  ];
}

const off = (p: LineupPlayer) => (p.subbedOut ? '↓' : p.subbedIn ? '↑' : '');

function List({ players }: { players: LineupPlayer[] }) {
  return (
    <ul data-ui="squad">
      {players.map((p) => (
        <li key={p.id}>
          <b>{p.jersey}</b>
          <span className="truncate">{p.name}</span>
          <small>{[p.position, off(p)].filter(Boolean).join(' ')}</small>
        </li>
      ))}
    </ul>
  );
}

export function Lineup({ lineup, name }: { lineup: TeamLineup; name: string }) {
  const placed = rows(lineup);
  return (
    <section data-ui="sports-section">
      <h2>
        {name} <small>{lineup.formation}</small>
      </h2>
      {placed ? (
        <div data-ui="pitch">
          {[...placed].reverse().map((row, i) => (
            <div key={i}>
              {row.map((p) => (
                <span key={p.id}>
                  <b>{p.jersey}</b>
                  <span>
                    {p.name} {off(p)}
                  </span>
                </span>
              ))}
            </div>
          ))}
        </div>
      ) : (
        <List players={lineup.players.filter((p) => p.starter)} />
      )}
      <h3>
        <Trans>Substitutes</Trans>
      </h3>
      <List players={lineup.players.filter((p) => !p.starter)} />
    </section>
  );
}
