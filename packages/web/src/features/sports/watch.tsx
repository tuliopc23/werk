import { createWerkIcon } from '@aiostreams/ui/icons';
import React from 'react';
import { plural, t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import { Button } from '@aiostreams/ui/button';
import { competition } from '@aiostreams/core/src/sports/catalog';
import type { Fixture, MatchedStream } from '@aiostreams/core/src/sports/types';
import { useSession } from '@/lib/jellyfin/session';
import { navigate } from '@/lib/paths';
import { clockTime, dayLabel } from '@/lib/format';
import { useFeeds, isLive, type Feeds } from '@/lib/sports/data';
import { setFeedGroups } from '@/features/live-tv/failover';
import {
  noteChannelPlayed,
  rememberChannel,
  setLineup,
} from '@/features/live-tv/live-tv';
import { useVersionPicker } from '@/features/versions/version-picker';
import { matchPath, statusLabel, TeamCrest, useScores } from './parts';
import { watchSoon } from './lead';

const PiPlayFill = createWerkIcon('play_arrow', true);

/**
 * Plays one of a match's channels. The others, best first, stand by: a feed
 * that fails or shows no picture hands on to the next.
 */
export function useMatchPlayer() {
  const { user } = useSession();
  const picker = useVersionPicker();
  return (data: Feeds, order: MatchedStream[], first = order[0]) => {
    if (!first) return;
    // The channel picked heads the group, so it counts as itself.
    const channels = [first, ...order.filter((s) => s !== first)]
      .map((s) => data.channels.get(s.channelId))
      .filter((c) => !!c);
    setFeedGroups('match', [channels.map((c) => c.Id!)]);
    setLineup(channels);
    rememberChannel(first.channelId);
    noteChannelPlayed(user.Id!, first.channelId);
    picker.play(data.channels.get(first.channelId)!);
  };
}

/** One press: the best channel carrying the match, with the rest as backups. */
export function WatchMatch({
  feeds,
  size = 'lg',
}: {
  feeds: ReturnType<typeof useFeeds>;
  size?: 'md' | 'lg';
}) {
  const play = useMatchPlayer();
  if (!feeds.hasLiveTv) return null;
  if (feeds.checking)
    return (
      <div data-ui="watch-match">
        <Button size={size} loading leftIcon={<PiPlayFill />}>
          <Trans>Finding a channel</Trans>
        </Button>
      </div>
    );
  const streams = feeds.data?.streams ?? [];
  const best = streams[0];
  if (feeds.failed || !best)
    return (
      <p data-ui="watch-match-note" className="text-[--muted]">
        {feeds.failed ? (
          <Trans>Your channels could not be read.</Trans>
        ) : (
          <Trans>None of your channels carries this yet.</Trans>
        )}
      </p>
    );
  const backups = streams.length - 1;
  const channel = best.channelName;
  return (
    <div data-ui="watch-match">
      <Button
        size={size}
        leftIcon={<PiPlayFill />}
        aria-describedby="watch-match-hint"
        onClick={() => play(feeds.data!, streams)}
      >
        <Trans>Watch</Trans>
      </Button>
      <span id="watch-match-hint" className="text-[--muted]">
        {backups
          ? plural(backups, {
              one: `On ${channel}, # backup if it fails`,
              other: `On ${channel}, # backups if it fails`,
            })
          : t`On ${channel}`}
      </span>
    </div>
  );
}

/** The match a day leads with, with Watch when it's on or about to be. */
export function LeadMatch({ fixture: f }: { fixture: Fixture }) {
  const soon = watchSoon(f);
  // Matching channels reads the whole guide, so only for a match on now.
  const feeds = useFeeds(soon ? f : undefined);
  const { hidden } = useScores(f.id);
  const played = f.homeScore !== undefined;
  return (
    <section
      data-ui="lead-match"
      data-live={isLive(f) || undefined}
      style={
        {
          '--home': f.home?.color,
          '--away': f.away?.color,
        } as React.CSSProperties
      }
    >
      <a data-ui="lead-match-top" href={`#${matchPath(f)}`}>
        <span>{competition(f.competition)?.name}</span>
        <span data-ui="fixture-card-state">
          {f.status === 'scheduled'
            ? `${dayLabel(f.start)} · ${clockTime(Date.parse(f.start))}`
            : statusLabel(f)}
        </span>
      </a>
      {f.home && f.away ? (
        <button
          type="button"
          data-ui="lead-match-board"
          aria-label={t`Match details`}
          onClick={() => navigate(matchPath(f))}
        >
          <span>
            <TeamCrest team={f.home} size="lg" />
            <b>{f.home.shortName}</b>
          </span>
          <strong>
            {played
              ? hidden
                ? '– –'
                : `${f.homeScore} – ${f.awayScore}`
              : 'v'}
          </strong>
          <span>
            <TeamCrest team={f.away} size="lg" />
            <b>{f.away.shortName}</b>
          </span>
        </button>
      ) : (
        <button
          type="button"
          data-ui="lead-match-board"
          onClick={() => navigate(matchPath(f))}
        >
          <strong>{f.title}</strong>
        </button>
      )}
      {soon && <WatchMatch feeds={feeds} />}
    </section>
  );
}
