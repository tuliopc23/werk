import { t } from '@lingui/core/macro';
import React from 'react';
import { Badge } from '@aiostreams/ui/badge';
import type { Fixture } from '@aiostreams/core/src/sports/types';
import { competition } from '@aiostreams/core/src/sports/catalog';
import { navigate, to } from '@/lib/paths';
import { settings, useSetting } from '@/lib/settings';
import { isLive, useHub } from '@/lib/sports/data';
import { MediaRow, SeeAll } from '@/components/media/media-row';
import { ROW_PAGE } from '@/components/media/items-row';
import { WideCard } from '@/components/media/cards';
import { ChannelCard } from '@/features/live-tv/channel-card';
import {
  FAVOURITES,
  RECENT,
  useChannelPages,
  useLiveTvShown,
  useNow,
  useSchedules,
} from '@/features/live-tv/live-tv';
import {
  Crest,
  leagueLogo,
  useWerkThemeChange,
  matchPath,
  statusLabel,
  TeamCrest,
  useScores,
} from '@/features/sports/parts';
import { today } from '@/features/sports/days';
import { followsMatch, liveNowMatches } from '@/features/sports/lead';
import { useTeamPins } from '@/features/sports/pins';

/**
 * One row for everything on now: matches being played, then the user's
 * channels with what they are showing, then today's matches still to come.
 * Matches show while sports sit on home; channels while live TV does.
 */
export function LiveNowRow() {
  const channelsShown = useLiveTvShown(true);
  const [sportsPlace] = useSetting(settings.interface.sports);
  const sportsShown = sportsPlace === 'home';

  const favourites = useChannelPages(FAVOURITES, {
    pageSize: ROW_PAGE,
    enabled: channelsShown,
  });
  const recent = useChannelPages(RECENT, { enabled: channelsShown });
  const channels = React.useMemo(() => {
    const seen = new Set<string>();
    return [favourites.data, recent.data]
      .flatMap((data) => data?.pages.flatMap((p) => p.Items ?? []) ?? [])
      .filter((c) => !seen.has(c.Id!) && !!seen.add(c.Id!))
      .slice(0, ROW_PAGE);
  }, [favourites.data, recent.data]);
  const schedules = useSchedules([channels.map((c) => c.Id!)]);
  const now = useNow();

  const [leagues] = useSetting(settings.interface.sportsLeagues);
  const hub = useHub(today(), leagues, sportsShown);
  const follows = followsMatch(useTeamPins().has);
  const { now: playing, later } = liveNowMatches(
    sportsShown ? (hub.data?.groups.flatMap((g) => g.fixtures) ?? []) : [],
    follows
  );

  if (!channelsShown && !sportsShown) return null;
  const shownChannels = channelsShown ? channels : [];
  const cards = [
    ...playing.map((f) => <FixtureTile key={f.id} fixture={f} />),
    ...shownChannels.map((channel) => (
      <ChannelCard
        key={channel.Id}
        channel={channel}
        programmes={schedules.get(channel.Id!)}
        now={now}
      />
    )),
    ...later.map((f) => <FixtureTile key={f.id} fixture={f} />),
  ].slice(0, ROW_PAGE);
  // Its place is held while loading, so the rows under it don't jump.
  const loading =
    (channelsShown && (favourites.isLoading || recent.isLoading)) ||
    (sportsShown && hub.isLoading);
  return (
    <MediaRow
      id="live"
      title={t`Live now`}
      shape="wide"
      loading={loading}
      action={<SeeAll link={channelsShown ? to.live() : to.sports()} />}
    >
      {cards}
    </MediaRow>
  );
}

/** A match as a card like the others: crests and score in the picture. */
function FixtureTile({ fixture: f }: { fixture: Fixture }) {
  const live = isLive(f);
  const status = statusLabel(f);
  return (
    <WideCard
      onClick={() => navigate(matchPath(f))}
      image={() => []}
      standIn={<FixtureFace fixture={f} />}
      unavailable
      title={f.title}
      subtitle={competition(f.competition)?.name}
      badge={
        <Badge size="sm" intent="gray-solid">
          <span
            data-ui="fixture-tile-state"
            data-live={live || undefined}
            className="inline-flex items-center gap-1.5"
          >
            {live && <span data-ui="live-dot" aria-hidden />}
            {status}
          </span>
        </Badge>
      }
    />
  );
}

function FixtureFace({ fixture: f }: { fixture: Fixture }) {
  useWerkThemeChange();
  const { hidden } = useScores(f.id);
  const played = f.homeScore !== undefined;
  const league = competition(f.competition);
  return (
    <div
      data-ui="fixture-face"
      className="absolute inset-0 flex items-center justify-center gap-[7%] px-[8%]"
    >
      {f.home && f.away ? (
        <>
          <TeamCrest team={f.home} size="lg" />
          <b data-ui="fixture-face-score" data-pending={!played || undefined}>
            {played
              ? hidden
                ? '– –'
                : `${f.homeScore} – ${f.awayScore}`
              : 'v'}
          </b>
          <TeamCrest team={f.away} size="lg" />
        </>
      ) : (
        league && (
          <Crest name={league.name} src={leagueLogo(league)} size="lg" />
        )
      )}
    </div>
  );
}
