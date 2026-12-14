import React from 'react';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import { PiPlayFill } from 'react-icons/pi';
import type {
  Fixture,
  MatchedStream,
  StreamSource,
} from '@aiostreams/core/src/sports/types';
import { useSession } from '@/lib/jellyfin/session';
import { setFeedGroups } from '@/features/live-tv/failover';
import {
  noteChannelPlayed,
  rememberChannel,
  setLineup,
} from '@/features/live-tv/live-tv';
import { useVersionPicker } from '@/features/versions/version-picker';
import { PillTabs } from '@/components/pill-tabs';
import { posterUrl } from '@/lib/artwork/urls';
import type { useFeeds } from '@/lib/sports/data';
import { Empty } from './parts';

const reason = (source: StreamSource) =>
  source === 'guide'
    ? t`In your TV guide`
    : source === 'event'
      ? t`Live event channel`
      : source === 'search'
        ? t`Found by your addons`
        : t`Official broadcaster`;

/** The channels carrying a match, best first. */
export function Feeds({
  fixture,
  feeds,
}: {
  fixture: Fixture;
  feeds: ReturnType<typeof useFeeds>;
}) {
  const { client, user } = useSession();
  const picker = useVersionPicker();
  const [language, setLanguage] = React.useState('');
  if (!feeds.hasLiveTv)
    return (
      <Empty>
        <Trans>
          Add a live TV catalog on your server to watch matches here.
        </Trans>
      </Empty>
    );
  if (feeds.checking)
    return (
      <Empty>
        <Trans>Checking your guide…</Trans>
      </Empty>
    );
  if (feeds.failed || !feeds.data)
    return (
      <Empty>
        <Trans>Your channels could not be read.</Trans>
      </Empty>
    );
  const all = feeds.data.streams;
  const listed = fixture.broadcasts.join(', ');
  if (!all.length)
    return (
      <Empty>
        {fixture.broadcasts.length ? (
          <Trans>
            None of your channels carries this yet. Listed broadcasters:{' '}
            {listed}.
          </Trans>
        ) : (
          <Trans>None of your channels carries this yet.</Trans>
        )}
      </Empty>
    );
  const languages = [
    ...new Set(all.map((s) => s.language).filter((x): x is string => !!x)),
  ];
  const shown = language ? all.filter((s) => s.language === language) : all;

  const play = (stream: MatchedStream) => {
    const channels = shown.map((s) => feeds.data!.channels.get(s.channelId)!);
    // A feed that fails hands on to the next, best first.
    setFeedGroups('match', [channels.map((c) => c.Id!)]);
    setLineup(channels);
    rememberChannel(stream.channelId);
    noteChannelPlayed(user.Id!, stream.channelId);
    picker.play(feeds.data!.channels.get(stream.channelId)!);
  };

  return (
    <div className="space-y-4">
      {languages.length > 1 && (
        <PillTabs
          name="feed-language"
          options={[
            { value: '', label: t`All` },
            ...languages.map((l) => ({ value: l, label: l.toUpperCase() })),
          ]}
          value={language}
          onChange={setLanguage}
        />
      )}
      <div data-ui="feed-list">
        {shown.map((stream) => {
          const channel = feeds.data!.channels.get(stream.channelId)!;
          const logo = posterUrl(client, channel, { maxWidth: 128 });
          return (
            <button
              key={stream.channelId}
              type="button"
              data-ui="feed"
              onClick={() => play(stream)}
            >
              <span data-ui="feed-logo">
                {logo ? (
                  <img src={logo} alt="" loading="lazy" />
                ) : (
                  <PiPlayFill />
                )}
              </span>
              <span className="min-w-0 flex-1">
                <span className="block truncate font-bold">
                  {stream.channelName}
                </span>
                <span className="block truncate text-[--muted]">
                  {[reason(stream.source), stream.programme, stream.badge]
                    .filter(Boolean)
                    .join(' · ')}
                </span>
              </span>
              {stream.qualityBadges.map((badge) => (
                <span key={badge} data-ui="feed-badge">
                  {badge}
                </span>
              ))}
            </button>
          );
        })}
      </div>
    </div>
  );
}
