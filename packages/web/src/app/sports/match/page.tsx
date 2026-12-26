import { createWerkIcon } from '@aiostreams/ui/icons';
import React from 'react';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import { toast } from 'sonner';
import { Skeleton } from '@aiostreams/ui/skeleton';
import { competition } from '@aiostreams/core/src/sports/catalog';
import type {
  Fixture,
  MatchDetail,
  MatchEvent,
  Team,
} from '@aiostreams/core/src/sports/types';
import { EmptyState } from '@/components/empty-state';
import { PageBody } from '@/components/shell/page';
import { BackButton } from '@/components/back-button';
import { PillTabs } from '@/components/pill-tabs';
import { useSearchParam } from '@/hooks/use-search-param';
import { useSession } from '@/lib/jellyfin/session';
import {
  remindersOf,
  setReminders,
  useReminders,
} from '@/features/live-tv/live-tv';
import { to } from '@/lib/paths';
import { clockTime, dayLabel } from '@/lib/format';
import { useFeeds, useMatch } from '@/lib/sports/data';
import {
  Crest,
  Empty,
  FormDots,
  SpoilerToggle,
  statusLabel,
  TeamCrest,
  useScores,
} from '@/features/sports/parts';
import { Feeds } from '@/features/sports/feeds';
import { WatchMatch } from '@/features/sports/watch';
import { watchSoon } from '@/features/sports/lead';
import { Lineup, UnifiedPitch } from '@/features/sports/pitch';
import { barColors } from '@/features/sports/colors';

const PiArrowsLeftRightBold = createWerkIcon('autorenew');
const PiBellBold = createWerkIcon('notifications');
const PiBellFill = createWerkIcon('notifications', true);
const PiMonitorPlayBold = createWerkIcon('tv');
const PiSoccerBallFill = createWerkIcon('sports_soccer', true);
const PiXCircleBold = createWerkIcon('close');

export function MatchPage({
  league,
  eventId,
  date,
  tab,
}: {
  league: string;
  eventId: string;
  date?: string;
  tab?: string;
}) {
  const found = useMatch(league, eventId, date);
  const detail = found.data;
  return (
    <PageBody>
      <div className="flex items-center gap-3">
        <BackButton fallback={to.sports()} />
        <a href={`#${to.competition(league)}`} className="font-bold">
          {competition(league)?.name ?? league}
        </a>
        <span className="ms-auto flex gap-2">
          {detail && <Reminder fixture={detail.fixture} />}
          <SpoilerToggle />
        </span>
      </div>
      {found.isLoading && <Skeleton className="h-96 w-full rounded-3xl" />}
      {!found.isLoading && !detail && (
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
        <div data-ui="match">
          <Match league={league} detail={detail} tab={tab} />
        </div>
      )}
    </PageBody>
  );
}

function Match({
  league,
  detail,
  tab,
}: {
  league: string;
  detail: MatchDetail;
  tab?: string;
}) {
  const feeds = useFeeds(detail.fixture);
  return (
    <div className="mt-4 grid grid-cols-1 gap-6 lg:grid-cols-[minmax(19rem,24rem)_1fr] lg:items-start">
      <div className="lg:sticky lg:top-6">
        <Hero league={league} detail={detail} feeds={feeds} />
      </div>
      <Context detail={detail} tab={tab} feeds={feeds} />
    </div>
  );
}

function Reminder({ fixture }: { fixture: Fixture }) {
  const { user } = useSession();
  const reminders = useReminders();
  const id = `sports:${fixture.competition}:${fixture.id}`;
  const on = reminders.has(id);
  if (fixture.status !== 'scheduled') return null;
  return (
    <button
      type="button"
      data-ui="sports-pill"
      aria-pressed={on}
      onClick={() => {
        const others = remindersOf(user.Id!).filter((r) => r.id !== id);
        setReminders(
          user.Id!,
          on
            ? others
            : [
                ...others,
                {
                  id,
                  title: fixture.title,
                  start: Date.parse(fixture.start),
                  channelId: '',
                  channelName: '',
                  path: to.match(
                    fixture.competition,
                    fixture.id,
                    fixture.start
                  ),
                },
              ]
        );
        if (!on)
          toast.success(t`You'll be asked at kickoff, while the app is open.`);
      }}
    >
      {on ? <PiBellFill /> : <PiBellBold />}
      {on ? <Trans>Reminder set</Trans> : <Trans>Remind me</Trans>}
    </button>
  );
}

function Club({ league, team }: { league: string; team: Team }) {
  return (
    <a data-ui="match-club" href={`#${to.team(league, team.id)}`}>
      <TeamCrest team={team} size="lg" />
      <span>{team.shortName}</span>
      <FormDots form={team.form} />
    </a>
  );
}

function Hero({
  league,
  detail,
  feeds,
}: {
  league: string;
  detail: MatchDetail;
  feeds: ReturnType<typeof useFeeds>;
}) {
  const f = detail.fixture;
  const { hidden, reveal } = useScores(f.id);
  const played = f.homeScore !== undefined;
  const attendance = detail.attendance;
  return (
    <section
      data-ui="match-hero"
      style={
        {
          '--home': f.home?.color,
          '--away': f.away?.color,
        } as React.CSSProperties
      }
    >
      {f.home && f.away ? (
        <div data-ui="match-board">
          <Club league={league} team={f.home} />
          <div>
            {played && hidden ? (
              <button type="button" data-ui="sports-pill" onClick={reveal}>
                <Trans>Reveal score</Trans>
              </button>
            ) : (
              <strong>
                {played
                  ? `${f.homeScore} – ${f.awayScore}`
                  : clockTime(Date.parse(f.start))}
              </strong>
            )}
            <span>
              {f.status === 'scheduled' ? dayLabel(f.start) : statusLabel(f)}
            </span>
          </div>
          <Club league={league} team={f.away} />
        </div>
      ) : (
        <div className="space-y-2 text-center">
          <strong>{f.title}</strong>
          <p>
            {[dayLabel(f.start), statusLabel(f), f.subtitle]
              .filter(Boolean)
              .join(' · ')}
          </p>
        </div>
      )}
      <p className="text-center text-[--muted]">
        {[f.venue, f.city, attendance && t`${attendance} in the ground`]
          .filter(Boolean)
          .join(' · ')}
      </p>
      {watchSoon(f) && <WatchMatch feeds={feeds} />}
      {!hidden && !!f.goals.length && (
        <div data-ui="scorers">
          {(['home', 'away'] as const).map((side) => (
            <ul key={side}>
              {f.goals
                .filter((g) => g.side === side)
                .map((g, i) => (
                  <li key={i}>
                    {g.player} {g.minute}
                    {g.note === 'penalty'
                      ? ` (${t`pen`})`
                      : g.note === 'own-goal'
                        ? ` (${t`og`})`
                        : ''}
                  </li>
                ))}
            </ul>
          ))}
        </div>
      )}
    </section>
  );
}

/** Icons, never emoji: emoji draw differently on every TV, and some not at all. */
function EventMark({ kind }: { kind: MatchEvent['kind'] }) {
  switch (kind) {
    case 'goal':
      return <PiSoccerBallFill data-ui="event-mark" aria-label={t`Goal`} />;
    case 'penalty_goal':
      return (
        <>
          <PiSoccerBallFill data-ui="event-mark" aria-hidden />
          <b>{t`Penalty`}</b>
        </>
      );
    case 'own_goal':
      return (
        <>
          <PiSoccerBallFill data-ui="event-mark" aria-hidden />
          <b>{t`Own goal`}</b>
        </>
      );
    case 'penalty_missed':
      return (
        <>
          <PiXCircleBold data-ui="event-mark" aria-hidden />
          <b>{t`Penalty missed`}</b>
        </>
      );
    case 'substitution':
      return (
        <PiArrowsLeftRightBold
          data-ui="event-mark"
          aria-label={t`Substitution`}
        />
      );
    case 'var':
      return (
        <>
          <PiMonitorPlayBold data-ui="event-mark" aria-hidden />
          <b>VAR</b>
        </>
      );
    default:
      return null;
  }
}

function Context({
  detail,
  tab,
  feeds,
}: {
  detail: MatchDetail;
  tab?: string;
  feeds: ReturnType<typeof useFeeds>;
}) {
  const f = detail.fixture;
  const [, setTab] = useSearchParam('tab');
  const hideScores = useScores(f.id).hidden;
  const events = detail.events.filter(
    (e) => !['kickoff', 'halftime', 'fulltime'].includes(e.kind)
  );
  const tabs = [
    { value: 'watch', label: t`Watch` },
    ...(events.length ? [{ value: 'actions', label: t`Actions` }] : []),
    ...(detail.stats.length ? [{ value: 'stats', label: t`Stats` }] : []),
    ...(detail.lineups.length
      ? [{ value: 'lineups', label: t`Line-ups` }]
      : []),
    ...(detail.bouts.length
      ? [
          {
            value: 'card',
            label: f.competition.startsWith('mma') ? t`Fight card` : t`Order`,
          },
        ]
      : []),
  ];
  const shown = tabs.find((x) => x.value === tab)?.value ?? 'watch';
  const light = document.documentElement.dataset.werkTheme === 'light';
  const colors = barColors(f.home, f.away, light);
  const hiddenNote = (
    <Empty>
      <Trans>Hidden while scores are hidden. Reveal the score to see it.</Trans>
    </Empty>
  );

  return (
    <section data-ui="match-context" className="space-y-5">
      {tabs.length > 1 && (
        <PillTabs
          name="match"
          options={tabs}
          value={shown}
          onChange={(next) => setTab(next === 'watch' ? undefined : next)}
        />
      )}
      <div data-nav-start>
        {shown === 'watch' && <Feeds fixture={f} feeds={feeds} />}
        {shown === 'actions' &&
          (hideScores ? (
            hiddenNote
          ) : (
            <ol data-ui="timeline">
              {events.map((e, i) => (
                <li
                  key={i}
                  data-side={e.side ?? 'home'}
                  data-kind={e.kind}
                  tabIndex={0}
                >
                  <time>{e.minute}</time>
                  <span>
                    {/card|second/.test(e.kind) && (
                      <i
                        data-ui="card-mark"
                        data-red={e.kind !== 'yellow_card' || undefined}
                      />
                    )}
                    <EventMark kind={e.kind} />{' '}
                    {e.players.join(e.kind === 'substitution' ? ' ← ' : ', ') ||
                      e.text}
                  </span>
                </li>
              ))}
            </ol>
          ))}
        {shown === 'stats' &&
          (hideScores ? (
            hiddenNote
          ) : (
            <ul
              data-ui="match-stats"
              className="space-y-3.5 rounded-[20px] border border-[var(--mtrl-sys-color-outline-variant)] bg-[var(--mtrl-sys-color-surface-container-low)] p-5"
            >
              {detail.stats.map((s) => {
                const total = Math.max(0.001, s.homeValue + s.awayValue);
                const homePct = Math.round((s.homeValue / total) * 100);
                const awayPct = 100 - homePct;
                return (
                  <li key={s.key} tabIndex={0} className="space-y-1.5">
                    <span className="flex items-center justify-between gap-2 text-sm">
                      <b className="font-mono font-bold tabular-nums text-[var(--mtrl-sys-color-on-surface)]">
                        {s.homeDisplay}
                      </b>
                      <em className="not-italic text-xs font-medium text-[var(--mtrl-sys-color-on-surface-variant)]">
                        {s.label}
                      </em>
                      <b className="font-mono font-bold tabular-nums text-[var(--mtrl-sys-color-on-surface)]">
                        {s.awayDisplay}
                      </b>
                    </span>
                    <span
                      aria-hidden
                      className="flex h-1.5 w-full gap-1 overflow-hidden rounded-full bg-[var(--mtrl-sys-color-surface-container-highest)]"
                    >
                      <i
                        className="block h-full rounded-s-full transition-all"
                        style={{
                          width: `${homePct}%`,
                          background: colors.home,
                        }}
                      />
                      <i
                        className="block h-full rounded-e-full transition-all"
                        style={{
                          width: `${awayPct}%`,
                          background: colors.away,
                        }}
                      />
                    </span>
                  </li>
                );
              })}
            </ul>
          ))}
        {shown === 'lineups' && (
          <div data-ui="lineups">
            {f.competition.startsWith('soccer/') ? (
              <UnifiedPitch
                home={detail.lineups.find((l) => l.side === 'home')}
                away={detail.lineups.find((l) => l.side === 'away')}
                homeTeam={f.home}
                awayTeam={f.away}
                events={detail.events}
              />
            ) : (
              <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                {detail.lineups.map((l) => (
                  <Lineup
                    key={l.side}
                    lineup={l}
                    name={(l.side === 'home' ? f.home : f.away)?.name ?? ''}
                  />
                ))}
              </div>
            )}
          </div>
        )}
        {shown === 'card' &&
          (hideScores ? (
            hiddenNote
          ) : (
            <ul data-ui="bouts">
              {detail.bouts.map((bout, i) => (
                <li key={i} tabIndex={0}>
                  <small>{bout.label}</small>
                  {bout.fighters.map((x) => (
                    <span key={x.name} data-winner={x.winner || undefined}>
                      {x.flag && <Crest name={x.name} src={x.flag} size="sm" />}
                      {x.name}
                    </span>
                  ))}
                </li>
              ))}
            </ul>
          ))}
      </div>
    </section>
  );
}
