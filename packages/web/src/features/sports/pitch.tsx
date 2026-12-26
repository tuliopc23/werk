import { WerkIcon } from '@aiostreams/ui/icons';
import { Trans } from '@lingui/react/macro';
import type {
  LineupPlayer,
  MatchEvent,
  Team,
  TeamLineup,
} from '@aiostreams/core/src/sports/types';
import { TeamCrest } from './parts';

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
function formationRows(lineup: TeamLineup): LineupPlayer[][] | null {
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

const shortSurname = (full: string) => {
  const parts = full.trim().split(/\s+/);
  return parts.length > 1 ? parts[parts.length - 1] : full;
};

const hexColor = (raw?: string, fallback = 'var(--mtrl-sys-color-primary)') =>
  raw ? `#${raw.replace(/^#/, '')}` : fallback;

const off = (p: LineupPlayer) => (p.subbedOut ? '↓' : p.subbedIn ? '↑' : '');

function SquadList({ players }: { players: LineupPlayer[] }) {
  if (!players.length) return null;
  return (
    <ul className="divide-y divide-[var(--mtrl-sys-color-outline-variant)]/50">
      {players.map((p) => (
        <li
          key={p.id}
          className="flex items-center gap-3 py-2 text-sm text-[var(--mtrl-sys-color-on-surface)]"
        >
          <span className="w-6 shrink-0 text-end text-xs font-bold tabular-nums text-[var(--mtrl-sys-color-on-surface-variant)]">
            {p.jersey ?? '–'}
          </span>
          <span className="min-w-0 flex-1 truncate font-medium">{p.name}</span>
          {p.position && (
            <span className="text-xs text-[var(--mtrl-sys-color-on-surface-variant)]">
              {p.position}
            </span>
          )}
          {p.subbedIn && (
            <span className="text-xs font-semibold text-[var(--mtrl-sys-color-success)]">
              ↑
            </span>
          )}
          {p.subbedOut && (
            <span className="text-xs font-semibold text-[var(--mtrl-sys-color-error)]">
              ↓
            </span>
          )}
        </li>
      ))}
    </ul>
  );
}

/**
 * Dual-team vertical tactical pitch for football/soccer matches, rendered
 * strictly with Werk tonal surfaces and crisp hairline geometry.
 */
export function UnifiedPitch({
  home,
  away,
  homeTeam,
  awayTeam,
  events = [],
}: {
  home?: TeamLineup;
  away?: TeamLineup;
  homeTeam?: Team;
  awayTeam?: Team;
  events?: MatchEvent[];
}) {
  const homeRows = home ? formationRows(home) : null;
  const awayRows = away ? formationRows(away) : null;

  // Map player name -> goal/card badges from match events
  const goalCounts = new Map<string, number>();
  const cardByPlayer = new Map<string, 'yellow' | 'red'>();
  for (const ev of events) {
    const p = ev.players[0]?.toLowerCase();
    if (!p) continue;
    if (ev.kind === 'goal' || ev.kind === 'penalty_goal') {
      goalCounts.set(p, (goalCounts.get(p) ?? 0) + 1);
    } else if (ev.kind === 'yellow_card') {
      if (!cardByPlayer.has(p)) cardByPlayer.set(p, 'yellow');
    } else if (ev.kind === 'red_card' || ev.kind === 'second_yellow') {
      cardByPlayer.set(p, 'red');
    }
  }

  if (!homeRows && !awayRows) {
    return (
      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        {home && <Lineup lineup={home} name={homeTeam?.name ?? ''} />}
        {away && <Lineup lineup={away} name={awayTeam?.name ?? ''} />}
      </div>
    );
  }

  const homeAccent = hexColor(homeTeam?.color, 'var(--mtrl-sys-color-primary)');
  const awayAccent = hexColor(awayTeam?.color, 'var(--mtrl-sys-color-outline)');

  const renderHalf = (
    rows: LineupPlayer[][],
    accent: string,
    reverse: boolean
  ) => {
    const ordered = reverse ? [...rows].reverse() : rows;
    return (
      <div className="relative z-10 flex flex-1 flex-col justify-around gap-3 py-4">
        {ordered.map((row, rIdx) => (
          <div
            key={rIdx}
            className="flex items-start justify-around gap-1 px-2"
          >
            {row.map((p) => {
              const key = p.name.toLowerCase();
              const goals = goalCounts.get(key) ?? 0;
              const card = cardByPlayer.get(key);
              return (
                <div
                  key={p.id}
                  className="flex w-16 flex-col items-center gap-1 text-center sm:w-20"
                >
                  <div className="relative">
                    <span
                      className="flex size-9 items-center justify-center rounded-full border-2 bg-[var(--mtrl-sys-color-surface-container-highest)] text-xs font-bold tabular-nums text-[var(--mtrl-sys-color-on-surface)] shadow-sm"
                      style={{ borderColor: accent }}
                    >
                      {p.jersey ?? '–'}
                    </span>
                    {goals > 0 && (
                      <span
                        title={`${goals}`}
                        className="absolute -end-1.5 -top-1 inline-flex size-4 items-center justify-center rounded-full bg-[var(--mtrl-sys-color-surface)] text-[var(--mtrl-sys-color-on-surface)] ring-1 ring-[var(--mtrl-sys-color-outline-variant)]"
                      >
                        <WerkIcon name="sports_soccer" size={11} filled />
                      </span>
                    )}
                    {card && (
                      <span
                        aria-hidden
                        className="absolute -start-1 -top-1 h-3 w-2 rounded-[2px]"
                        style={{
                          backgroundColor:
                            card === 'red'
                              ? 'var(--werk-error, #e05555)'
                              : 'var(--werk-warn, #d99b26)',
                        }}
                      />
                    )}
                  </div>
                  <span className="w-full truncate text-xs font-semibold leading-tight text-[var(--mtrl-sys-color-on-surface)]">
                    {shortSurname(p.name)}
                  </span>
                  {p.subbedOut && (
                    <span className="text-xs font-semibold text-[var(--mtrl-sys-color-error)]">
                      ↓
                    </span>
                  )}
                </div>
              );
            })}
          </div>
        ))}
      </div>
    );
  };

  return (
    <div className="space-y-4">
      <div className="overflow-hidden rounded-[20px] border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-low)]">
        {/* Top club strip (Away) */}
        {awayTeam && (
          <div className="flex items-center justify-between border-b border-[var(--mtrl-sys-color-outline-variant)]/70 px-4 py-2.5 text-xs">
            <span className="flex items-center gap-2 font-semibold text-[var(--mtrl-sys-color-on-surface)]">
              <TeamCrest team={awayTeam} size="sm" />
              {awayTeam.name}
            </span>
            {away?.formation && (
              <span className="font-semibold tabular-nums text-[var(--mtrl-sys-color-on-surface-variant)]">
                {away.formation}
              </span>
            )}
          </div>
        )}

        {/* Pitch Field with crisp hairline markings */}
        <div className="relative flex min-h-[34rem] flex-col">
          {/* Pitch SVG markings */}
          <svg
            aria-hidden
            viewBox="0 0 400 600"
            preserveAspectRatio="none"
            className="pointer-events-none absolute inset-0 h-full w-full stroke-[var(--mtrl-sys-color-outline-variant)]/75"
            fill="none"
            strokeWidth="1.25"
          >
            {/* Halfway line & center circle */}
            <line x1="0" y1="300" x2="400" y2="300" />
            <circle cx="200" cy="300" r="48" />
            {/* Top penalty area */}
            <rect x="95" y="0" width="210" height="84" />
            <rect x="148" y="0" width="104" height="32" />
            {/* Bottom penalty area */}
            <rect x="95" y="516" width="210" height="84" />
            <rect x="148" y="568" width="104" height="32" />
          </svg>

          {awayRows && renderHalf(awayRows, awayAccent, false)}
          {homeRows && renderHalf(homeRows, homeAccent, true)}
        </div>

        {/* Bottom club strip (Home) */}
        {homeTeam && (
          <div className="flex items-center justify-between border-t border-[var(--mtrl-sys-color-outline-variant)]/70 px-4 py-2.5 text-xs">
            <span className="flex items-center gap-2 font-semibold text-[var(--mtrl-sys-color-on-surface)]">
              <TeamCrest team={homeTeam} size="sm" />
              {homeTeam.name}
            </span>
            {home?.formation && (
              <span className="font-semibold tabular-nums text-[var(--mtrl-sys-color-on-surface-variant)]">
                {home.formation}
              </span>
            )}
          </div>
        )}
      </div>

      {/* Substitutes side-by-side */}
      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        {home && (
          <div className="rounded-2xl border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-low)] p-4">
            <h3 className="mb-2 text-xs font-semibold text-[var(--mtrl-sys-color-on-surface-variant)]">
              {homeTeam?.shortName} · <Trans>Substitutes</Trans>
            </h3>
            <SquadList players={home.players.filter((p) => !p.starter)} />
          </div>
        )}
        {away && (
          <div className="rounded-2xl border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-low)] p-4">
            <h3 className="mb-2 text-xs font-semibold text-[var(--mtrl-sys-color-on-surface-variant)]">
              {awayTeam?.shortName} · <Trans>Substitutes</Trans>
            </h3>
            <SquadList players={away.players.filter((p) => !p.starter)} />
          </div>
        )}
      </div>
    </div>
  );
}

export function Lineup({ lineup, name }: { lineup: TeamLineup; name: string }) {
  const placed = formationRows(lineup);
  return (
    <section
      data-ui="sports-section"
      className="rounded-2xl border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-low)] p-4"
    >
      <h2 className="mb-2 flex items-center justify-between text-base font-bold">
        <span>{name}</span>
        {lineup.formation && (
          <small className="text-xs font-medium tabular-nums text-[var(--mtrl-sys-color-on-surface-variant)]">
            {lineup.formation}
          </small>
        )}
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
        <SquadList players={lineup.players.filter((p) => p.starter)} />
      )}
      {lineup.players.some((p) => !p.starter) && (
        <>
          <h3 className="mt-4 mb-1 text-xs font-semibold text-[var(--mtrl-sys-color-on-surface-variant)]">
            <Trans>Substitutes</Trans>
          </h3>
          <SquadList players={lineup.players.filter((p) => !p.starter)} />
        </>
      )}
    </section>
  );
}
