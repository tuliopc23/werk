import { createWerkIcon } from '@aiostreams/ui/icons';
import React from 'react';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import type { Fixture, Team } from '@aiostreams/core/src/sports/types';
import { competition } from '@aiostreams/core/src/sports/catalog';
import { navigate, to } from '@/lib/paths';
import { clockTime, dayLabel } from '@/lib/format';
import { createLive, useLive } from '@/lib/live-value';
import { settings, useSetting } from '@/lib/settings';
import { isLive } from '@/lib/sports/data';

const PiEyeBold = createWerkIcon('visibility');
const PiEyeSlashBold = createWerkIcon('visibility_off');

export function Crest({
  name,
  abbr,
  src,
  size = 'md',
}: {
  name: string;
  abbr?: string;
  src?: string;
  size?: 'sm' | 'md' | 'lg';
}) {
  const [broken, setBroken] = React.useState(false);
  React.useEffect(() => setBroken(false), [src]);
  return (
    <span data-ui="crest" data-size={size}>
      {src && !broken ? (
        <img src={src} alt="" loading="lazy" onError={() => setBroken(true)} />
      ) : (
        <span data-ui="crest-fallback" aria-hidden>
          {(abbr || name).slice(0, 3)}
        </span>
      )}
    </span>
  );
}

function watchTheme(changed: () => void) {
  const observer = new MutationObserver(changed);
  observer.observe(document.documentElement, {
    attributeFilter: ['data-werk-theme'],
  });
  return () => observer.disconnect();
}

/** Re-renders what picks a `leagueLogo` when the theme changes. */
export const useWerkThemeChange = () =>
  React.useSyncExternalStore(
    watchTheme,
    () => document.documentElement.dataset.werkTheme
  );

/** ESPN draws league marks twice: white ones for dark pages. */
export const leagueLogo = (c: { logo?: string; logoDark?: string }) =>
  document.documentElement.dataset.werkTheme === 'light'
    ? c.logo
    : (c.logoDark ?? c.logo);

export const TeamCrest = ({
  team,
  size,
}: {
  team?: Team;
  size?: 'sm' | 'md' | 'lg';
}) => (
  <Crest
    name={team?.name ?? ''}
    abbr={team?.abbr}
    src={team?.logo}
    size={size}
  />
);

/** Matches whose score was asked for while scores are hidden. */
const revealed = createLive<ReadonlySet<string>>(new Set());

export function useScores(fixtureId: string) {
  const [hidden] = useSetting(settings.interface.spoilers);
  const shown = useLive(revealed);
  return {
    hidden: hidden && !shown.has(fixtureId),
    reveal: () => revealed.set(new Set(revealed.get()).add(fixtureId)),
  };
}

export function SpoilerToggle() {
  const [hidden, setHidden] = useSetting(settings.interface.spoilers);
  // The one spoiler switch, so it also blurs episodes and hides replay lengths.
  return (
    <button
      type="button"
      data-ui="sports-pill"
      aria-pressed={hidden}
      title={
        hidden
          ? t`Show scores and other spoilers`
          : t`Hide scores and other spoilers`
      }
      onClick={() => {
        revealed.set(new Set());
        setHidden(!hidden);
      }}
    >
      {hidden ? <PiEyeSlashBold /> : <PiEyeBold />}
      {hidden ? <Trans>Spoilers hidden</Trans> : <Trans>Hide spoilers</Trans>}
    </button>
  );
}

export function statusLabel(f: Fixture): string {
  if (f.status === 'halftime') return t`Half-time`;
  if (f.status === 'live')
    return f.clock && f.clock !== '0.0' ? f.clock : t`Live`;
  if (f.status === 'postponed') return t`Postponed`;
  if (f.status === 'cancelled') return t`Cancelled`;
  if (f.status === 'finished') return t`Full time`;
  return clockTime(Date.parse(f.start));
}

export const matchPath = (f: Fixture) => to.match(f.competition, f.id, f.start);

function Side({
  team,
  side,
  lost,
}: {
  team?: Team;
  side: 'home' | 'away';
  lost: boolean;
}) {
  return (
    <span data-ui="fixture-team" data-side={side} data-lost={lost || undefined}>
      <TeamCrest team={team} size="sm" />
      <span className="truncate">{team?.shortName}</span>
    </span>
  );
}

/**
 * A match as one row: its state at the start, then the two sides either side
 * of a centred score, so a list of rows reads down one column of scores.
 */
export function FixtureRow({
  fixture: f,
  dated,
  league,
}: {
  fixture: Fixture;
  dated?: boolean;
  league?: boolean;
}) {
  const { hidden } = useScores(f.id);
  const played = f.homeScore !== undefined;
  const score = played
    ? hidden
      ? '– –'
      : `${f.homeScore} – ${f.awayScore}`
    : undefined;
  const home = f.home?.shortName ?? '';
  const away = f.away?.shortName ?? '';
  const homeScore = f.homeScore ?? '';
  const awayScore = f.awayScore ?? '';
  const state = statusLabel(f);
  return (
    <button
      type="button"
      data-ui="fixture-row"
      data-live={isLive(f) || undefined}
      aria-label={
        f.home && f.away
          ? score && !hidden
            ? t`${home} ${homeScore}, ${away} ${awayScore}, ${state}`
            : t`${home} against ${away}, ${state}`
          : undefined
      }
      onClick={() => navigate(matchPath(f))}
    >
      <span data-ui="fixture-state">
        <span>{state}</span>
        {dated && <small>{dayLabel(f.start)}</small>}
        {league && <small>{competition(f.competition)?.name}</small>}
      </span>
      {f.home && f.away ? (
        <span data-ui="fixture-match">
          <Side
            team={f.home}
            side="home"
            lost={!hidden && f.winner === 'away'}
          />
          <b data-ui="fixture-score" data-pending={!score || undefined}>
            {score ?? '–'}
          </b>
          <Side
            team={f.away}
            side="away"
            lost={!hidden && f.winner === 'home'}
          />
        </span>
      ) : (
        <span data-ui="fixture-event">
          <span className="truncate font-bold">{f.title}</span>
          <span className="truncate text-[--muted]">
            {[
              f.subtitle,
              f.venue,
              !hidden && f.status === 'finished' && f.entrants?.[0]?.name,
            ]
              .filter(Boolean)
              .join(' · ')}
          </span>
        </span>
      )}
    </button>
  );
}

/** A match as a card, for the strips at the top of the hub and on home. */
export function FixtureCard({ fixture: f }: { fixture: Fixture }) {
  const { hidden } = useScores(f.id);
  const played = f.homeScore !== undefined;
  return (
    <button
      type="button"
      data-ui="fixture-card"
      data-nav-card
      data-live={isLive(f) || undefined}
      onClick={() => navigate(matchPath(f))}
    >
      <span data-ui="fixture-card-top">
        <span>{competition(f.competition)?.name}</span>
        <span data-ui="fixture-card-state">{statusLabel(f)}</span>
      </span>
      {f.home && f.away ? (
        <span data-ui="fixture-card-middle">
          <TeamCrest team={f.home} />
          <b>
            {played
              ? hidden
                ? '– –'
                : `${f.homeScore} – ${f.awayScore}`
              : 'v'}
          </b>
          <TeamCrest team={f.away} />
        </span>
      ) : (
        <span data-ui="fixture-card-title">{f.title}</span>
      )}
      <span className="truncate text-[--muted]">
        {f.status === 'scheduled' &&
          new Date(f.start).toDateString() !== new Date().toDateString() &&
          `${dayLabel(f.start)} · `}
        {f.home && f.away
          ? f.title
          : [f.subtitle, f.venue].filter(Boolean).join(' · ') ||
            dayLabel(f.start)}
      </span>
    </button>
  );
}

export function Strip({
  title,
  children,
  className,
}: {
  title?: string;
  children: React.ReactNode;
  className?: string;
}) {
  return (
    <section data-ui="sports-section" className={className}>
      {title && <h2>{title}</h2>}
      <div data-ui="sports-strip" data-nav-row data-nav-group>
        {children}
      </div>
    </section>
  );
}

export function Empty({ children }: { children: React.ReactNode }) {
  return (
    <p data-ui="sports-empty" className="text-[--muted]">
      {children}
    </p>
  );
}

export function StandingsTable({
  rows,
  league,
  highlight,
}: {
  rows: import('@aiostreams/core/src/sports/types').StandingRow[];
  league: string;
  highlight?: string;
}) {
  const points = rows.some(
    (r) => r.points !== undefined && r.draws !== undefined
  );
  return (
    <table data-ui="standings">
      <thead>
        <tr>
          <th>#</th>
          <th className="text-start">
            <Trans>Team</Trans>
          </th>
          <th>
            <Trans context="games played">P</Trans>
          </th>
          <th>
            <Trans context="wins">W</Trans>
          </th>
          {points && (
            <th>
              <Trans context="draws">D</Trans>
            </th>
          )}
          <th>
            <Trans context="losses">L</Trans>
          </th>
          {points ? (
            <th>
              <Trans context="goal difference">GD</Trans>
            </th>
          ) : (
            <th>
              <Trans>Win %</Trans>
            </th>
          )}
          {points && (
            <th>
              <Trans context="points">Pts</Trans>
            </th>
          )}
        </tr>
      </thead>
      <tbody>
        {rows.map((row) => (
          <tr
            key={row.team.id}
            data-current={row.team.id === highlight || undefined}
            title={row.zone?.label}
          >
            <td
              style={{
                boxShadow: row.zone
                  ? `inset 2px 0 0 ${row.zone.colorHex}`
                  : undefined,
              }}
            >
              {row.rank}
            </td>
            <td className="text-start">
              <a href={`#${to.team(league, row.team.id)}`}>
                <TeamCrest team={row.team} size="sm" />
                <span className="truncate">{row.team.shortName}</span>
              </a>
            </td>
            <td>{row.played ?? (row.wins ?? 0) + (row.losses ?? 0)}</td>
            <td>{row.wins}</td>
            {points && <td>{row.draws}</td>}
            <td>{row.losses}</td>
            <td>{points ? row.difference : row.percent}</td>
            {points && (
              <td>
                <b>{row.points}</b>
              </td>
            )}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export function FormDots({ form }: { form?: Team['form'] }) {
  if (!form?.length) return null;
  return (
    <span data-ui="form-dots" role="img" aria-label={form.join(' ')}>
      {form.map((result, i) => (
        <i key={i} data-result={result} />
      ))}
    </span>
  );
}
