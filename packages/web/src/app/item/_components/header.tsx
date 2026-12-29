import { createWerkIcon } from '@aiostreams/ui/icons';
import { useQueryClient } from '@tanstack/react-query';
import React from 'react';
import { t } from '@lingui/core/macro';
import { Button, IconButton } from '@aiostreams/ui/button';
import { Drawer } from '@aiostreams/ui/drawer';
import { Skeleton } from '@aiostreams/ui/skeleton';
import { cn } from '@aiostreams/ui/core/styling';
import { useMediaQuery } from '@aiostreams/ui/hooks/media-query';
import { useSession } from '@/lib/jellyfin/session';
import {
  useEpisodes,
  useNextUpFor,
  useFetchNextUp,
  useSeasons,
} from '@/lib/jellyfin/queries';
import { offersFavourite } from '@/lib/jellyfin/watch-state';
import { landscapeUrls, logoUrl, posterUrl } from '@/lib/artwork/urls';
import {
  clock,
  dayLabel,
  duration,
  episodeCode,
  genreName,
  ticksToMs,
  untilLabel,
} from '@/lib/format';
import { Overview } from '@/components/media/overview';
import { Scores, scoresOf } from '@/components/media/scores';
import { ExternalLinks, shownLinks } from '@/components/media/external-links';
import {
  useNextVersion,
  usePreloadVersions,
  useVersionPicker,
} from '@/features/versions/version-picker';
import {
  timeLeftMs,
  versionAudio,
  versionPicture,
} from '@/lib/playback/play-summary';
import { audioCodes } from '@/lib/playback/track-picks';
import { useShowPrefs } from '@/lib/playback/remembered-tracks';
import { tagName } from '@/lib/languages';
import type { BaseItemDto } from '@/lib/jellyfin/types';
import { useHold } from '@/hooks/use-hold';
import { focusDialog, useDialogStart } from '@/lib/input';
import { CachedImage } from '@/components/cached-image';
import { trailersOf } from '@/lib/playback/trailers';
import {
  PRELOADED_MS,
  usePlaybackInfoOptions,
} from '@/lib/jellyfin/playback-info';
import { PlayerPage } from '@/pages';
import { useSpoilers } from '@/lib/spoilers';
import {
  Captioned,
  QuickShown,
  SecondaryActions,
  useQuickActions,
} from './actions';

const BiDotsHorizontalRounded = createWerkIcon('more_horiz');
const IoPlay = createWerkIcon('play_arrow');
const LuRotateCcw = createWerkIcon('replay');

export function HeaderSkeleton() {
  return (
    <div className="max-w-3xl space-y-4 max-sm:flex max-sm:flex-col max-sm:items-center">
      <Skeleton className="h-12 w-2/3" />
      <Skeleton className="h-5 w-1/2" />
      <Skeleton className="h-12 w-full" />
      <div className="flex w-full items-center gap-4 pt-1">
        <Skeleton className="h-14 w-full rounded-full sm:w-52" />
        <Skeleton className="hidden h-14 w-60 rounded-2xl sm:block" />
      </div>
    </div>
  );
}

function Dot() {
  return (
    <span data-ui="meta-separator" className="text-gray-500">
      •
    </span>
  );
}

/** Everything about the title on one line: years, rating, length, scores, genres, next airing. */
const MetaRow = React.memo(function MetaRow({ item }: { item: BaseItemDto }) {
  const { hidesLength } = useSpoilers();
  const parts: [string, React.ReactNode][] = [];
  const start = item.ProductionYear;
  const end = item.EndDate ? new Date(item.EndDate).getFullYear() : null;
  if (item.Type === 'Series' && start) {
    parts.push([
      'year',
      item.Status === 'Continuing'
        ? `${start}–`
        : end && end !== start
          ? `${start}–${end}`
          : start,
    ]);
  } else if (start) parts.push(['year', start]);
  if (item.OfficialRating) {
    parts.push([
      'age-rating',
      <span className="rounded border border-white/30 px-1.5 py-px text-xs">
        {item.OfficialRating}
      </span>,
    ]);
  }
  const runtime = ticksToMs(item.RunTimeTicks);
  if (runtime && item.Type !== 'Series' && !hidesLength(item)) {
    parts.push(['runtime', duration(runtime)]);
  }
  if (scoresOf(item).length) parts.push(['score', <Scores item={item} />]);
  const genres = item.Genres?.slice(0, 2).map(genreName).join(', ');
  if (genres) parts.push(['genres', genres]);
  const airing = item.Type === 'Series' && item.Status === 'Continuing';
  if (!parts.length && !airing) return null;
  return (
    <div
      data-ui="item-meta"
      className="flex flex-wrap items-center gap-x-2.5 gap-y-1 text-sm text-gray-200 max-sm:justify-center sm:flex-nowrap"
    >
      {parts.map(([name, part], i) => (
        <React.Fragment key={name}>
          {i > 0 && <Dot />}
          <span
            data-name={name}
            className={name === 'genres' ? 'min-w-0 truncate' : 'flex-none'}
          >
            {part}
          </span>
        </React.Fragment>
      ))}
      {airing && <NextAiring series={item} separated={parts.length > 0} />}
    </div>
  );
});

/** The show's links, with the selected season's own in place of the show's. */
function linksFor(item: BaseItemDto, season?: BaseItemDto) {
  const own = season?.ExternalUrls ?? [];
  if (!own.length) return item.ExternalUrls;
  const byName = new Map(own.map((link) => [link.Name, link]));
  const shown = (item.ExternalUrls ?? []).map(
    (link) => byName.get(link.Name) ?? link
  );
  return [...shown, ...own.filter((link) => !shown.includes(link))];
}

export function Header({
  item,
  season,
  hero,
}: {
  item: BaseItemDto;
  season?: BaseItemDto;
  /** The page has art across its top. */
  hero: boolean;
}) {
  const { client } = useSession();
  const picker = useVersionPicker();
  const nextUp = useNextUpFor(item.Id!, item.Type === 'Series');
  const fetchNextUp = useFetchNextUp();
  // Play holds its place, and focus, while a show's next episode is on its way.
  const nextUpPending = item.Type === 'Series' && nextUp.isPending;
  const logo = logoUrl(client, item, { maxWidth: 416 });
  const [logoFailed, setLogoFailed] = React.useState(false);
  // A collection without art across the top shows its poster beside its name.
  const badge =
    item.Type === 'BoxSet' && !hero && !(logo && !logoFailed)
      ? posterUrl(client, item, { maxWidth: 160 })
      : null;
  const name =
    logo && !logoFailed ? (
      <CachedImage
        data-ui="item-logo"
        src={logo}
        alt={item.Name ?? ''}
        onError={() => setLogoFailed(true)}
        className="max-h-24 max-w-[min(26rem,85%)] object-contain object-left max-sm:mx-auto max-sm:object-center lg:max-h-32"
      />
    ) : (
      <h1
        data-ui="item-title"
        className="text-3xl font-bold leading-tight max-sm:text-center sm:text-4xl lg:text-5xl"
      >
        {item.Name}
      </h1>
    );
  const links = React.useMemo(
    () => shownLinks(linksFor(item, season)),
    [item, season]
  );
  const overviewImage = React.useMemo(
    () => landscapeUrls(client, item, { maxWidth: 480 }),
    [client, item]
  );

  const target =
    item.Type === 'Series'
      ? nextUp.data?.Items?.[0]
      : item.Type === 'Movie'
        ? item
        : undefined;
  usePreloadVersions(target);
  const { hidesLength } = useSpoilers();
  const resumeMs = ticksToMs(target?.UserData?.PlaybackPositionTicks);
  const code =
    target?.Type === 'Episode'
      ? episodeCode(target.ParentIndexNumber, target.IndexNumber)
      : '';
  // A replay with spoilers hidden says neither where you stopped nor what's left.
  const hideLength = hidesLength(target);
  const resumeAt = hideLength ? '' : clock(resumeMs);
  const runtimeMs = ticksToMs(target?.RunTimeTicks);
  const leftMs = hideLength ? 0 : timeLeftMs(resumeMs, runtimeMs);
  const left = duration(leftMs);
  const playMain = resumeMs
    ? code
      ? t`Resume ${code}`
      : t`Resume`
    : code
      ? t`Play ${code}`
      : t`Play`;
  const playSub = resumeMs
    ? left
      ? t`${left} left`
      : resumeAt
        ? t`From ${resumeAt}`
        : ''
    : '';
  const playLabel = playSub ? `${playMain}, ${playSub}` : playMain;
  const watchedPercent =
    resumeMs && runtimeMs && !hideLength
      ? Math.min(100, Math.max(2, (resumeMs / runtimeMs) * 100))
      : 0;
  const playHint = usePlayHint(target, resumeMs);
  const queryClient = useQueryClient();
  const infoOptions = usePlaybackInfoOptions();
  // Play is about to be pressed: have its versions and the player ready.
  const readyPlay = () => {
    if (target?.Id)
      void queryClient.prefetchQuery({
        ...infoOptions(target.Id),
        staleTime: PRELOADED_MS,
      });
    void PlayerPage.preload().catch(() => undefined);
  };
  const holdPlay = useHold(
    target
      ? () => picker.play(target, { startMs: resumeMs, held: true })
      : undefined
  );
  // A collection may offer nothing besides its links, which then stay in line.
  const labelled =
    item.Type !== 'BoxSet' ||
    offersFavourite(item.Type, !!item.UserData?.IsFavorite) ||
    !!trailersOf(item).length;
  const actions = useQuickActions(item, target);
  const restart = !!resumeMs && !!target;
  const hasMore =
    actions.total > actions.shown.length || restart || !!links?.length;
  const phone = useMediaQuery('(max-width: 639px)');
  const [more, setMore] = React.useState(false);
  const moreBox = React.useRef<HTMLDivElement>(null);
  useDialogStart(moreBox, more);
  const holdRestart = useHold(
    target ? () => picker.play(target, { startMs: 0, held: true }) : undefined
  );

  return (
    <div data-ui="item-header" data-nav-top className="max-w-3xl space-y-5">
      <div data-ui="item-heading" className="space-y-3">
        {badge ? (
          <div
            data-ui="item-name"
            className="flex items-center gap-4 max-sm:justify-center"
          >
            <CachedImage
              data-ui="item-badge"
              src={badge}
              alt=""
              className="aspect-[2/3] h-20 flex-none rounded-lg object-cover ring-1 ring-white/10"
            />
            {name}
          </div>
        ) : (
          name
        )}
        <MetaRow item={item} />
        <Overview
          title={item.Name ?? ''}
          line={[
            item.ProductionYear,
            item.Genres?.slice(0, 3).map(genreName).join(', '),
          ]
            .filter(Boolean)
            .join(' · ')}
          overview={item.Overview}
          image={overviewImage}
          clampClass="max-h-[3em] supports-[height:1lh]:max-h-[2lh]"
          className="text-sm leading-relaxed text-gray-300 sm:text-base"
        />
      </div>
      <div
        data-ui="item-actions"
        className="flex flex-col gap-4 sm:flex-row sm:flex-wrap sm:items-center sm:gap-x-6"
      >
        {(target || nextUpPending) && (
          <div className="flex w-full sm:w-auto">
            <Button
              data-ui="item-action"
              data-name="play"
              data-nav-start
              data-resume={resumeMs ? true : undefined}
              intent="white"
              className={cn(
                'relative h-14 flex-1 justify-start overflow-hidden rounded-full px-7 text-lg font-semibold max-sm:justify-center sm:min-w-[12rem] sm:flex-none',
                watchedPercent > 0 && 'pb-2'
              )}
              leftIcon={<IoPlay className="text-2xl" />}
              aria-label={playLabel}
              onClick={() =>
                target
                  ? picker.play(target, { startMs: resumeMs })
                  : void fetchNextUp(item.Id!).then(
                      (episode) =>
                        episode &&
                        picker.play(episode, {
                          startMs: ticksToMs(
                            episode.UserData?.PlaybackPositionTicks
                          ),
                        })
                    )
              }
              {...holdPlay}
              onFocus={readyPlay}
              onPointerEnter={readyPlay}
              aria-describedby={playHint ? 'item-play-hint' : undefined}
            >
              <span className="flex min-w-0 flex-col items-start text-start leading-tight">
                <span data-name="label" className="max-w-full truncate">
                  {playMain}
                </span>
                {playSub && (
                  <span
                    data-name="left"
                    className="text-xs font-medium opacity-70"
                  >
                    {playSub}
                  </span>
                )}
              </span>
              {watchedPercent > 0 && (
                <span
                  data-ui="item-play-progress"
                  aria-hidden
                  className="pointer-events-none absolute inset-x-7 bottom-2 h-1 overflow-hidden rounded-full"
                >
                  <span className="absolute inset-0 bg-current opacity-[0.15]" />
                  <span
                    data-ui="item-play-progress-fill"
                    className="relative block h-full rounded-full bg-brand-500"
                    style={{ width: `${watchedPercent}%` }}
                  />
                </span>
              )}
            </Button>
          </div>
        )}
        {labelled ? (
          <div
            data-ui="item-quick-actions"
            className="grid auto-cols-fr grid-flow-col gap-1 sm:flex sm:gap-2 sm:[&>*]:w-[4.75rem]"
          >
            <QuickShown.Provider value={actions.shown}>
              <SecondaryActions
                item={item}
                season={season}
                target={target}
                resumeMs={resumeMs}
                caption="item-quick-action"
              />
            </QuickShown.Provider>
            {hasMore && (
              <Captioned
                ui="item-quick-action"
                name="more"
                label={t`More`}
                order={actions.shown.length}
              >
                <IconButton
                  data-ui="item-action"
                  data-name="more"
                  intent="gray-subtle"
                  className="rounded-full"
                  icon={<BiDotsHorizontalRounded />}
                  aria-label={t`More`}
                  aria-haspopup="dialog"
                  onClick={() => setMore(true)}
                />
              </Captioned>
            )}
          </div>
        ) : (
          !!links?.length && <ExternalLinks links={links} />
        )}
      </div>
      {playHint && (
        <p
          id="item-play-hint"
          data-ui="play-hint"
          className="-mt-2 text-sm text-[--muted] max-sm:text-center"
        >
          {playHint}
        </p>
      )}
      {labelled && hasMore && (
        <Drawer
          data-ui="dialog"
          data-name="item-more"
          open={more}
          onOpenChange={setMore}
          onOpenAutoFocus={focusDialog}
          title={item.Name ?? ''}
          side={phone ? 'bottom' : 'right'}
          size="sm"
        >
          <div
            ref={moreBox}
            data-nav-start
            className="grid grid-cols-4 gap-x-1 gap-y-4 py-2"
          >
            {restart && (
              <Captioned
                ui="item-more-action"
                name="restart"
                label={t`From the start`}
                order={-1}
              >
                <IconButton
                  data-ui="item-action"
                  data-name="restart"
                  intent="gray-subtle"
                  className="rounded-full"
                  icon={<LuRotateCcw />}
                  aria-label={t`Play from the start`}
                  onClick={() => {
                    setMore(false);
                    if (target) picker.play(target, { startMs: 0 });
                  }}
                  {...holdRestart}
                />
              </Captioned>
            )}
            <QuickShown.Provider value={actions.shown}>
              <SecondaryActions
                item={item}
                season={season}
                target={target}
                resumeMs={resumeMs}
                caption="item-more-action"
              />
            </QuickShown.Provider>
          </div>
          {!!links?.length && (
            <div className="mt-4 border-t border-white/10 pt-4">
              <ExternalLinks links={links} />
            </div>
          )}
        </Drawer>
      )}
    </div>
  );
}

/** The picture and sound of the version Play opens, or that it lists them. */
function usePlayHint(
  target: BaseItemDto | undefined,
  startMs: number
): string | null {
  const next = useNextVersion(target, startMs);
  const prefs = useShowPrefs(target);
  if (next === null) return t`You choose a version when you press Play`;
  if (!next) return null;
  const audio = versionAudio(next, prefs ? audioCodes(prefs, next) : []);
  const parts = [
    versionPicture(next),
    audio && (tagName(audio) ?? audio),
  ].filter(Boolean);
  return parts.length ? parts.join(' · ') : null;
}

/** The next episode of a show still airing, from its latest season, where a metadata addon lists what is scheduled. */
function NextAiring({
  series,
  separated,
}: {
  series: BaseItemDto;
  separated: boolean;
}) {
  const seasons = useSeasons(series.Id!, true);
  const latest = React.useMemo(
    () =>
      (seasons.data?.Items ?? [])
        .filter((s) => (s.IndexNumber ?? 0) > 0)
        .sort((a, b) => (b.IndexNumber ?? 0) - (a.IndexNumber ?? 0))[0],
    [seasons.data]
  );
  const episodes = useEpisodes(series.Id!, latest?.Id ?? undefined);
  const next = episodes.data?.Items?.find(
    (e) => e.PremiereDate && Date.parse(e.PremiereDate) > Date.now()
  );
  if (!next?.PremiereDate) return null;
  const code = episodeCode(next.ParentIndexNumber, next.IndexNumber);
  const when = untilLabel(next.PremiereDate);
  return (
    <>
      {separated && <Dot />}
      <span
        data-ui="item-next-airing"
        data-name="next-airing"
        className="flex-none"
        title={dayLabel(next.PremiereDate)}
      >
        {t({
          comment: 'The next episode of a show, as in S02E05 airs tomorrow',
          message: `${code} airs ${when}`,
        })}
      </span>
    </>
  );
}
