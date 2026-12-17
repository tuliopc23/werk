import { t } from '@lingui/core/macro';
import { useSession } from '@/lib/jellyfin/session';
import { landscapeUrls, posterUrl } from '@/lib/artwork/urls';
import { clockTime } from '@/lib/format';
import { airedShare, airingAt, endOf } from './live-tv';
import type { BaseItemDto } from '@/lib/jellyfin/types';
import { CachedImage } from '@/components/cached-image';
import { WideCard } from '@/components/media/cards';
import { ItemMenu } from '@/components/media/item-menu';
import { useVersionPicker } from '@/features/versions/version-picker';

/**
 * A channel's card, programme first: what is on now leads, with its picture
 * and title, and the channel follows as its logo on the picture and its name
 * underneath. A channel with no guide shows its logo and its name.
 */
export function ChannelCard({
  channel,
  programmes,
  now,
}: {
  channel: BaseItemDto;
  programmes: BaseItemDto[] | undefined;
  now: number;
}) {
  const { client } = useSession();
  const picker = useVersionPicker();
  const programme =
    (programmes && airingAt(programmes, now)) ??
    (channel.CurrentProgram && airingAt([channel.CurrentProgram], now));
  const logo = posterUrl(client, channel, { maxWidth: 240 });
  const name = channel.Name ?? '';
  const number = channel.ChannelNumber ?? '';
  const ends = programme ? endOf(programme) : NaN;
  const until = Number.isFinite(ends) ? clockTime(ends) : '';
  const channelLine = [number, name].filter(Boolean).join(' · ');
  return (
    <ItemMenu item={channel}>
      <WideCard
        onClick={() => picker.play(channel)}
        image={(width) =>
          programme
            ? [
                ...landscapeUrls(client, programme, { maxWidth: width }),
                posterUrl(client, programme, { maxWidth: width }),
              ].filter((url): url is string => !!url)
            : []
        }
        standIn={
          <div
            data-ui="channel-card-logo"
            className="absolute inset-0 flex items-center justify-center bg-gray-900 p-6"
          >
            {logo && (
              <CachedImage
                src={logo}
                alt=""
                className="max-h-full max-w-full object-contain"
              />
            )}
          </div>
        }
        title={programme?.Name ?? name}
        subtitle={programme ? channelLine : number || undefined}
        meta={until ? t`Until ${until}` : undefined}
        progress={programme ? airedShare(programme, now) * 100 : null}
        badge={
          programme && logo ? (
            <span data-ui="channel-card-mark">
              <CachedImage src={logo} alt={name} />
            </span>
          ) : undefined
        }
      />
    </ItemMenu>
  );
}
