import { createWerkIcon } from '@aiostreams/ui/icons';
import { plural, t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import { Button, IconButton } from '@aiostreams/ui/button';
import { cn } from '@aiostreams/ui/core/styling';
import { useSession } from '@/lib/jellyfin/session';
import { posterUrl } from '@/lib/artwork/urls';
import { airTime, dayLabel, duration, episodeCode } from '@/lib/format';
import { useSetFavorite } from '@/lib/jellyfin/watch-state';
import { useDockRef } from '@/lib/playback/dock';
import {
  airedShare,
  airingAt,
  caughtUp,
  endOf,
  startOf,
} from '@/features/live-tv/live-tv';
import {
  channelMonogram,
  channelToneOf,
  splitChannelMeta,
} from '@/features/live-tv/epg-theme';
import type { BaseItemDto } from '@/lib/jellyfin/types';
import { CachedImage } from '@/components/cached-image';
import React from 'react';

const BiBell = createWerkIcon('notifications');
const BiExpand = createWerkIcon('fullscreen');
const BiHeart = createWerkIcon('favorite');
const BiPlay = createWerkIcon('play_arrow');
const BiReset = createWerkIcon('replay');
const BiSolidBell = createWerkIcon('notifications', true);
const BiSolidHeart = createWerkIcon('favorite', true);

const LATER = 4;

function timeRange(p: BaseItemDto): string {
  const from = p.StartDate ? airTime(p.StartDate) : null;
  const to = p.EndDate ? airTime(p.EndDate) : null;
  return from && to ? `${from} – ${to}` : (from ?? '');
}

/**
 * Adaptive channel logo tile: displays the artwork on a clean backing, or a
 * deterministic colored monogram when no logo is available or loading fails.
 */
export function ChannelTile({
  channel,
  size = 'md',
  playing,
  className,
}: {
  channel: BaseItemDto;
  size?: 'sm' | 'md' | 'lg';
  playing?: boolean;
  className?: string;
}) {
  const { client } = useSession();
  const logo = posterUrl(client, channel, { maxWidth: 128 });
  const [failed, setFailed] = React.useState(false);
  React.useEffect(() => setFailed(false), [logo]);
  const tone = channelToneOf(channel);
  const monogram = channelMonogram(channel.Name);
  const dims =
    size === 'sm'
      ? 'h-9 w-12 rounded-lg text-xs'
      : size === 'lg'
        ? 'h-12 w-16 rounded-xl text-sm'
        : 'h-10 w-14 rounded-lg text-xs';
  return (
    <div
      data-ui="guide-logo-tile"
      data-tone={logo && !failed ? undefined : tone}
      data-has-logo={logo && !failed ? true : undefined}
      className={cn(
        'relative flex flex-none items-center justify-center overflow-hidden font-bold tracking-tight',
        dims,
        className
      )}
    >
      {logo && !failed ? (
        <CachedImage
          src={logo}
          alt=""
          onError={() => setFailed(true)}
          className="h-full w-full object-contain p-1"
        />
      ) : (
        <span aria-hidden>{monogram}</span>
      )}
      {playing && (
        <span
          aria-hidden
          className="absolute end-1 top-1 size-2 rounded-full bg-[#e64415] ring-2 ring-black/40"
        />
      )}
    </div>
  );
}

/**
 * Where the playing channel shows, which the mini player draws its video into.
 * Before anything plays, the channel's artwork or colored monogram stands in.
 */
export function Preview({
  channel,
  programme,
  playing,
  onPress,
  className,
}: {
  channel?: BaseItemDto;
  programme?: BaseItemDto;
  playing: boolean;
  onPress(): void;
  className?: string;
}) {
  const { client } = useSession();
  const dock = useDockRef();
  const art =
    (programme && posterUrl(client, programme, { maxWidth: 640 })) ??
    (channel && posterUrl(client, channel, { maxWidth: 320 }));
  const [failed, setFailed] = React.useState(false);
  React.useEffect(() => setFailed(false), [art]);
  const tone = channelToneOf(channel);
  const monogram = channel ? channelMonogram(channel.Name) : '';
  return (
    <button
      ref={dock}
      type="button"
      data-ui="live-preview"
      data-playing={playing || undefined}
      data-tone={!playing && (!art || failed) && channel ? tone : undefined}
      aria-label={playing ? t`Full screen` : t`Watch`}
      className={cn(
        'group relative aspect-video w-full overflow-hidden rounded-2xl bg-[#101010] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white',
        className
      )}
      onClick={onPress}
    >
      {!playing && art && !failed && (
        <CachedImage
          src={art}
          alt=""
          onError={() => setFailed(true)}
          className={cn(
            'absolute inset-0 h-full w-full transition-transform duration-300 group-hover:scale-[1.03]',
            programme
              ? 'object-cover opacity-70'
              : 'object-contain p-8 opacity-80'
          )}
        />
      )}
      {!playing && (!art || failed) && monogram && (
        <span
          aria-hidden
          className="absolute inset-0 flex items-center justify-center text-3xl font-extrabold tracking-tight opacity-85"
        >
          {monogram}
        </span>
      )}
      {!playing && (
        <span className="absolute inset-0 flex items-center justify-center bg-black/20 transition-colors group-hover:bg-black/35">
          <span className="flex size-12 items-center justify-center rounded-full bg-black/65 text-2xl text-white shadow-lg ring-1 ring-white/25 transition-transform group-hover:scale-105">
            <BiPlay className="ms-0.5" />
          </span>
        </span>
      )}
    </button>
  );
}

/** Zaply-style right-side channel inspector with Preview action rail and interactive UP NEXT list. */
export function ChannelDetails({
  channel,
  programmes,
  now,
  playing,
  onWatch,
  reminded,
  onRemind,
  backups,
}: {
  channel: BaseItemDto;
  programmes: BaseItemDto[] | undefined;
  now: number;
  playing: boolean;
  onWatch(): void;
  reminded?: ReadonlySet<string>;
  onRemind?(programme: BaseItemDto): void;
  /** Other feeds of the channel, which take over if it fails. */
  backups?: number;
}) {
  const current =
    (programmes && airingAt(programmes, now)) ??
    (channel.CurrentProgram && airingAt([channel.CurrentProgram], now));
  const later = (programmes ?? [])
    .filter((p) => startOf(p) > now)
    .slice(0, LATER);
  const left = current ? duration(endOf(current) - now) : '';
  const totalLen =
    current && current.StartDate && current.EndDate
      ? duration(endOf(current) - startOf(current))
      : '';
  const code = current?.IsSeries
    ? episodeCode(current.ParentIndexNumber, current.IndexNumber)
    : '';
  const meta = splitChannelMeta(channel.Name);
  return (
    <section
      data-ui="channel-details"
      className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto pe-1"
    >
      <div className="space-y-1.5">
        <div
          data-name="channel"
          className="flex flex-wrap items-center gap-1.5 text-xs font-semibold text-[--muted-highlight]"
        >
          {channel.ChannelNumber && (
            <span className="tabular-nums opacity-80">
              {channel.ChannelNumber} ·
            </span>
          )}
          {meta.region && (
            <span data-ui="guide-quality-chip">{meta.region}</span>
          )}
          <span className="truncate">{meta.name}</span>
          {meta.badges.map((badge) => (
            <span key={badge} data-ui="guide-quality-chip">
              {badge}
            </span>
          ))}
          <BackupCount count={backups} />
        </div>
        {current ? (
          <>
            <h2
              data-name="now"
              className="line-clamp-2 text-xl font-bold leading-tight tracking-tight"
            >
              {current.Name}
            </h2>
            <p className="text-sm font-medium text-[--muted-highlight]">
              {[code, timeRange(current), totalLen, left && t`${left} left`]
                .filter(Boolean)
                .join(' · ')}
            </p>
            <div className="h-1.5 overflow-hidden rounded-full bg-[--subtle-highlight]">
              <div
                className="h-full rounded-full bg-[#e64415]"
                style={{ width: `${airedShare(current, now) * 100}%` }}
              />
            </div>
            {current.Overview && (
              <p className="line-clamp-3 text-sm leading-relaxed text-[--werk-ink-2]">
                {current.Overview}
              </p>
            )}
          </>
        ) : (
          <h2 className="text-xl font-bold tracking-tight">{meta.name}</h2>
        )}
      </div>
      {later.length > 0 && (
        <div data-ui="channel-later" className="min-h-0 space-y-1.5 pt-1">
          <p className="text-xs font-semibold text-[--muted-highlight]">
            <Trans>Up next</Trans>
          </p>
          <div className="space-y-1.5">
            {later.map((p) => {
              const isReminded = !!(p.Id && reminded?.has(p.Id));
              return (
                <div
                  key={p.Id}
                  data-ui="live-up-next-row"
                  className="flex items-center gap-3 rounded-xl px-3 py-2 text-sm"
                >
                  <span className="w-12 flex-none text-xs font-semibold tabular-nums text-[--muted-highlight]">
                    {p.StartDate && airTime(p.StartDate)}
                  </span>
                  <span className="min-w-0 flex-1 truncate font-medium">
                    {p.Name}
                  </span>
                  {onRemind && (
                    <button
                      type="button"
                      data-ui="live-up-next-bell"
                      data-active={isReminded || undefined}
                      aria-label={isReminded ? t`Reminder set` : t`Remind me`}
                      title={isReminded ? t`Reminder set` : t`Remind me`}
                      onClick={() => onRemind(p)}
                      className="flex size-7 flex-none items-center justify-center rounded-full transition-colors"
                    >
                      {isReminded ? <BiSolidBell /> : <BiBell />}
                    </button>
                  )}
                </div>
              );
            })}
          </div>
        </div>
      )}
    </section>
  );
}

/** Zaply-style stacked action rail beside the live Preview player. */
export function LiveActionRail({
  channel,
  playing,
  onWatch,
  onCatchup,
  catchupAvailable,
  className,
}: {
  channel: BaseItemDto;
  playing: boolean;
  onWatch(): void;
  onCatchup?(): void;
  catchupAvailable?: boolean;
  className?: string;
}) {
  const setFavorite = useSetFavorite();
  const favorite = !!channel.UserData?.IsFavorite;
  return (
    <div
      data-ui="guide-action-rail"
      className={cn('flex flex-col gap-2', className)}
    >
      <Button
        data-ui="live-watch"
        size="md"
        intent="white"
        rounded
        className="w-full flex-none px-4 font-semibold"
        leftIcon={playing ? <BiExpand /> : <BiPlay />}
        onClick={onWatch}
      >
        {playing ? <Trans>Full screen</Trans> : <Trans>Watch</Trans>}
      </Button>
      <div className="flex gap-2">
        <IconButton
          data-ui="live-favourite"
          data-active={favorite || undefined}
          intent={favorite ? 'alert-subtle' : 'gray-subtle'}
          className="flex-1 rounded-xl"
          icon={favorite ? <BiSolidHeart /> : <BiHeart />}
          aria-label={favorite ? t`Remove favourite` : t`Add favourite`}
          title={favorite ? t`Remove favourite` : t`Add favourite`}
          loading={setFavorite.isPending}
          onClick={() =>
            setFavorite.mutate({ itemId: channel.Id!, favorite: !favorite })
          }
        />
        {catchupAvailable && onCatchup && (
          <IconButton
            data-ui="live-from-start"
            intent="gray-subtle"
            className="flex-1 rounded-xl"
            icon={<BiReset />}
            aria-label={t`From the start`}
            title={t`From the start`}
            onClick={onCatchup}
          />
        )}
      </div>
    </div>
  );
}

const sameDay = (a: number, b: number) =>
  new Date(a).toDateString() === new Date(b).toDateString();

/** The programme the guide is on, which may air later. */
function BackupCount({ count }: { count?: number }) {
  if (!count) return null;
  return (
    <span data-name="backups" className="opacity-80">
      {' · '}
      {plural(count, { one: '# backup feed', other: '# backup feeds' })}
    </span>
  );
}

/** Compact Zaply-style inspector strip rendered alongside the live Preview above the EPG Grid. */
export function ProgrammeDetails({
  channel,
  programme,
  now,
  playing,
  onWatch,
  onFromStart,
  reminded,
  onRemind,
  className,
  backups,
}: {
  backups?: number;
  channel: BaseItemDto;
  programme: BaseItemDto | undefined;
  now: number;
  playing: boolean;
  onWatch(): void;
  /** Plays the programme from its start, where the channel keeps it. */
  onFromStart(): void;
  reminded: boolean;
  onRemind(): void;
  className?: string;
}) {
  const setFavorite = useSetFavorite();
  const favorite = !!channel.UserData?.IsFavorite;
  const airing =
    !programme || (startOf(programme) <= now && now < endOf(programme));
  const code = programme?.IsSeries
    ? episodeCode(programme.ParentIndexNumber, programme.IndexNumber)
    : '';
  const day =
    programme?.StartDate && !sameDay(startOf(programme), now)
      ? dayLabel(programme.StartDate)
      : '';
  const left = programme && airing ? duration(endOf(programme) - now) : '';
  const meta = splitChannelMeta(channel.Name);

  return (
    <section
      data-ui="programme-details"
      data-airing={airing || undefined}
      className={cn(
        'flex min-h-0 min-w-0 items-center justify-between gap-4',
        className
      )}
    >
      <div className="flex min-w-0 flex-1 flex-col gap-1">
        <div
          data-name="channel"
          className="flex items-center gap-1.5 truncate text-xs font-semibold text-[--muted-highlight]"
        >
          <ChannelTile channel={channel} size="sm" playing={playing} />
          {channel.ChannelNumber && (
            <span className="ms-1 tabular-nums opacity-80">
              {channel.ChannelNumber} ·
            </span>
          )}
          {meta.region && (
            <span data-ui="guide-quality-chip">{meta.region}</span>
          )}
          <span className="truncate">{meta.name}</span>
          {meta.badges.map((badge) => (
            <span key={badge} data-ui="guide-quality-chip">
              {badge}
            </span>
          ))}
          <BackupCount count={backups} />
        </div>
        <h2
          data-name="programme"
          className="truncate text-lg font-bold leading-snug tracking-tight"
        >
          {programme?.Name ?? meta.name}
        </h2>
        {programme && (
          <p className="truncate text-xs font-medium text-[--muted-highlight]">
            {[code, day, timeRange(programme), left && t`${left} left`]
              .filter(Boolean)
              .join(' · ')}
          </p>
        )}
        {programme && airing && (
          <div className="mt-0.5 h-1 max-w-sm overflow-hidden rounded-full bg-[--subtle-highlight]">
            <div
              className="h-full rounded-full bg-[#e64415]"
              style={{ width: `${airedShare(programme, now) * 100}%` }}
            />
          </div>
        )}
        {programme?.Overview && (
          <p className="line-clamp-1 max-w-2xl text-xs text-[--werk-ink-2]">
            {programme.Overview}
          </p>
        )}
      </div>

      <div className="flex flex-none items-center gap-2">
        {airing && (
          <Button
            data-ui="live-watch"
            size="sm"
            intent="white"
            className="rounded-full px-4"
            leftIcon={playing ? <BiExpand /> : <BiPlay />}
            onClick={onWatch}
          >
            {playing ? <Trans>Full screen</Trans> : <Trans>Watch</Trans>}
          </Button>
        )}
        {caughtUp(programme) && (
          <Button
            data-ui="live-from-start"
            size="sm"
            intent={airing ? 'gray-subtle' : 'white'}
            className="rounded-full px-3"
            leftIcon={airing ? <BiReset /> : <BiPlay />}
            onClick={onFromStart}
          >
            {airing ? <Trans>From the start</Trans> : <Trans>Play</Trans>}
          </Button>
        )}
        {programme && startOf(programme) > now && (
          <Button
            data-ui="live-remind"
            size="sm"
            data-active={reminded || undefined}
            intent={reminded ? 'white' : 'gray-subtle'}
            className="rounded-full px-3"
            leftIcon={reminded ? <BiSolidBell /> : <BiBell />}
            onClick={onRemind}
          >
            {reminded ? <Trans>Reminder set</Trans> : <Trans>Remind me</Trans>}
          </Button>
        )}
        <IconButton
          data-ui="live-favourite"
          data-active={favorite || undefined}
          size="sm"
          intent={favorite ? 'alert-subtle' : 'gray-subtle'}
          className="rounded-full"
          icon={favorite ? <BiSolidHeart /> : <BiHeart />}
          aria-label={favorite ? t`Remove favourite` : t`Add favourite`}
          title={favorite ? t`Remove favourite` : t`Add favourite`}
          loading={setFavorite.isPending}
          onClick={() =>
            setFavorite.mutate({ itemId: channel.Id!, favorite: !favorite })
          }
        />
      </div>
    </section>
  );
}
