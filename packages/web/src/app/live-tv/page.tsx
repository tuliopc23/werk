import { createWerkIcon } from '@aiostreams/ui/icons';
import { t } from '@lingui/core/macro';
import { Trans } from '@lingui/react/macro';
import React from 'react';
import { cn } from '@aiostreams/ui/core/styling';
import { useMediaQuery } from '@aiostreams/ui/hooks/media-query';
import { Skeleton } from '@aiostreams/ui/skeleton';
import { useLiveTvView } from '@/lib/jellyfin/queries';
import {
  ALL,
  FAVOURITES,
  RECENT,
  airingAt,
  endOf,
  lastGroup,
  lastChannelId,
  lastView,
  rememberChannel,
  rememberGroup,
  rememberView,
  setLineup,
  startOf,
  caughtUp,
  useChannelByNumber,
  useChannelGroups,
  useGuideRange,
  useReminders,
  useSchedules,
  useChannelPages,
  useLiveLineup,
  useNow,
  type LiveView,
} from '@/features/live-tv/live-tv';
import {
  feedGroupsOf,
  hasNumber,
  type Lineup,
} from '@/features/live-tv/lineup';
import { setFeedGroups } from '@/features/live-tv/failover';
import { Button, IconButton } from '@aiostreams/ui/button';
import { currentHost } from '@/lib/hosts';
import { airTime, dayLabel } from '@/lib/format';
import { toast } from 'sonner';
import { lastVersions } from '@/lib/playback/sources';
import {
  canPreview,
  expandPlayback,
  playDocked,
  titleOf,
  usePlayback,
} from '@/lib/playback/session';
import { navigate, to } from '@/lib/paths';
import {
  focusOn,
  isTextField,
  moveTo,
  navSide,
  pickOnFocus,
  useAction,
  type Direction,
} from '@/lib/input';
import { NumberEntry, useNumberEntry } from '@/features/live-tv/channel-number';
import type { BaseItemDto } from '@/lib/jellyfin/types';
import {
  FIT_WINDOW,
  PAGE_TOP,
  PageHeader,
  PageMessage,
} from '@/components/shell/page';
import { SectionSwitch } from '@/components/shell/nav/sections';
import { fitsAsPills, PillTabs } from '@/components/pill-tabs';
import { FilterBar } from '@/components/filter-bar';
import { EmptyState } from '@/components/empty-state';
import { Combobox } from '@aiostreams/ui/combobox';
import { Select } from '@aiostreams/ui/select';
import { useVersionPicker } from '@/features/versions/version-picker';
import {
  BATCH,
  ChannelList,
  useRowSchedules,
} from '@/features/live-tv/channel-list';
import {
  ChannelDetails,
  LiveActionRail,
  Preview,
  ProgrammeDetails,
} from './_components/channel-details';
import { Guide, GuidePlaceholder, programmeAt } from './_components/guide';

const BiMinus = createWerkIcon('remove');
const BiPlus = createWerkIcon('add');
const BiSearch = createWerkIcon('search');
const BiTime = createWerkIcon('history');
const BiX = createWerkIcon('close');

const WIDE = '(min-width: 1024px)';
const OWN_GROUPS = new Set([FAVOURITES, RECENT, ALL]);
/** How many more pages a typed number, or a return, loads to find its channel. */
const NUMBER_PAGES = 20;
const DAY_MS = 86_400_000;
/** The days ahead the guide offers, as far as servers keep programmes. */
const GUIDE_DAYS = 7;
/** Moving through the list waits this long before the details follow. */
const DETAILS_DELAY_MS = 150;

const PAGE = cn(
  'relative z-[1] flex flex-col gap-4 px-4 lg:ps-0 lg:pe-10',
  PAGE_TOP,
  FIT_WINDOW
);

const midnight = (at: number) => new Date(at).setHours(0, 0, 0, 0);

function dayName(offset: number, dayStart: number): string {
  if (offset === 0) return t`Today`;
  if (offset === 1) return t`Tomorrow`;
  if (offset === -1) return t`Yesterday`;
  return dayLabel(new Date(dayStart).toISOString());
}

/** Days from today the guide covers, by the server's range where it has one. */
function dayOffsets(
  today: number,
  range: { from: number; to: number } | undefined
): number[] {
  const count = (from: number, to: number) => Math.round((to - from) / DAY_MS);
  const back =
    range && range.from < today ? count(midnight(range.from), today) : 0;
  const ahead = range && range.to > today ? count(today, range.to) : GUIDE_DAYS;
  return Array.from({ length: back + ahead }, (_, i) => i - back);
}

function DayPicker({
  days,
  value,
  onChange,
}: {
  days: { value: number; label: string }[];
  value: number;
  onChange(offset: number): void;
}) {
  return (
    <div className="w-44">
      <Select
        data-ui="live-day-picker"
        aria-label={t`Day`}
        className="rounded-full"
        options={days.map((d) => ({ value: String(d.value), label: d.label }))}
        value={String(value)}
        onValueChange={(next) => next && onChange(Number(next))}
      />
    </div>
  );
}

export function LiveTvPage({
  group: requested,
  view: requestedView,
}: {
  group?: string;
  view?: string;
}) {
  const view = useLiveTvView();
  const { groups, isLoading: groupsLoading } = useChannelGroups();
  const wanted = requested ?? lastGroup();
  const group = groups.some((g) => g.id === wanted)
    ? wanted
    : groupsLoading
      ? wanted
      : ALL;
  // The picker's last group, which it picks again as the keys come back to it.
  const [addonGroup, setAddonGroup] = React.useState<string>();
  if (
    group !== addonGroup &&
    !OWN_GROUPS.has(group) &&
    groups.some((g) => g.id === group)
  )
    setAddonGroup(group);
  const live = useLiveLineup(group, { enabled: !!view.data });
  const { pages, lineup, arrange } = live;
  const { hasNextPage, isFetchingNextPage, fetchNextPage } = pages;
  const channels = lineup.channels;
  const total = live.total;
  React.useEffect(() => {
    setLineup(lineup.channels);
    // A channel listed by several sources hands on to the next if it fails.
    setFeedGroups('lineup', feedGroupsOf(lineup));
  }, [lineup]);
  const now = useNow();
  const playback = titleOf(usePlayback());
  const docked = !!playback?.mini;
  const playingId = docked ? playback.itemId : undefined;
  const wide = useMediaQuery(WIDE);
  const picker = useVersionPicker();

  // The grid wants a wide screen, and is a TV's only once measured on one.
  const shownView: LiveView =
    requestedView === 'guide' || requestedView === 'list'
      ? requestedView
      : (lastView() ?? (currentHost().tv ? 'list' : 'guide'));
  // Without a guide every row would be empty. A guide catalog marks the view, and
  // programmes from channels' own metas show on the lineup's first page.
  const lineupStart = useChannelPages(ALL, { enabled: !!view.data });
  const guideCatalog =
    (view.data as { aiostreams?: { guide?: boolean } } | null | undefined)
      ?.aiostreams?.guide === true;
  const firstIds = lineupStart.data?.pages[0]?.Items?.map((c) => c.Id!) ?? [];
  const firstSchedules = useSchedules([firstIds], { enabled: !guideCatalog });
  const hasGuide = guideCatalog || firstSchedules.size > 0;
  const guide = wide && shownView === 'guide' && hasGuide;
  const guideRange = useGuideRange().data;
  const reminders = useReminders();
  const reminded = React.useMemo(
    () => new Set(reminders.list.map((r) => r.id)),
    [reminders.list]
  );
  const [dayOffset, setDayOffset] = React.useState(0);
  const [query, setQuery] = React.useState('');
  const ZOOM_LEVELS = [3, 5, 8] as const;
  const [zoomIndex, setZoomIndex] = React.useState(1);
  const pxPerMinute = ZOOM_LEVELS[zoomIndex];
  const stepZoom = React.useCallback(
    (direction: 1 | -1) =>
      setZoomIndex((i) =>
        Math.max(0, Math.min(ZOOM_LEVELS.length - 1, i + direction))
      ),
    []
  );
  const today = midnight(now);
  const dayStart = new Date(today).setDate(
    new Date(today).getDate() + dayOffset
  );
  const [at, setAt] = React.useState(now);

  const [active, setActive] = React.useState(0);
  // The guide and the list move the keys themselves, and the page follows
  // once they rest, so a press redraws only them.
  const following = React.useRef<ReturnType<typeof setTimeout>>(undefined);
  React.useEffect(() => () => clearTimeout(following.current), []);
  // The page puts the keys somewhere on opening, on a typed number and on
  // another day; a view opens where the page last followed them to.
  const [jumps, setJumps] = React.useState(0);
  const place = (row: number, time = at) => {
    clearTimeout(following.current);
    setActive(row);
    setAt(time);
    setJumps((n) => n + 1);
  };
  // eslint-disable-next-line react-hooks/exhaustive-deps -- only a jump or another view moves the keys
  const focusFrom = React.useMemo(() => ({ row: active, at }), [jumps, guide]);
  const follow = (row: number, time = at) => {
    rememberChannel(channels[row]?.Id);
    clearTimeout(following.current);
    following.current = setTimeout(() => {
      setActive(row);
      setAt(time);
    }, DETAILS_DELAY_MS);
  };

  /** The channel's index, loading on to it with `pages` left to read. */
  const indexOf = async (
    match: (c: BaseItemDto, lineup: Lineup) => boolean,
    pages = 0
  ) => {
    let list = lineup;
    let more = hasNextPage;
    let index = list.channels.findIndex((c) => match(c, list));
    for (let page = 0; index < 0 && more && page < pages; page++) {
      const next = await fetchNextPage();
      list = next.data ? arrange(next.data) : list;
      more = next.hasNextPage;
      index = list.channels.findIndex((c) => match(c, list));
    }
    return index;
  };
  // A page kept for Back can be another Live TV.
  const root = React.useRef<HTMLDivElement>(null);
  const find = (selector: string) =>
    root.current?.querySelector<HTMLElement>(selector) ?? null;
  const channelsBox = () => find('[data-ui=guide], [data-ui=channel-list]');
  const focusChannels = () => {
    const grid = channelsBox();
    if (grid) focusOn(grid);
  };
  // Back from the player, the page opens on the channel it was left on, loading
  // on to it; another group looks among what it has, unless a number sent it there.
  const placed = React.useRef<string | null>(null);
  const seeking = React.useRef(false);
  React.useEffect(() => {
    if (live.isLoading || !pages.data || placed.current === group) return;
    const far = placed.current === null || seeking.current;
    const typed = seeking.current;
    placed.current = group;
    seeking.current = false;
    const id = lastChannelId() ?? playingId;
    const isIt = (c: BaseItemDto, list: Lineup) =>
      c.Id === id || !!list.backups.get(c.Id!)?.some((b) => b.Id === id);
    void indexOf(isIt, id && far ? NUMBER_PAGES : 0).then((index) => {
      place(Math.max(0, index));
      if (typed) focusChannels();
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- once per group
  }, [pages.data, live.isLoading, group]);

  const { schedules, onRange, range } = useRowSchedules(channels, {
    ...(guide && { from: dayStart, to: dayStart + DAY_MS }),
    pinned: active,
  });
  React.useEffect(() => {
    if (
      hasNextPage &&
      !isFetchingNextPage &&
      Math.max(range.last, active) >= channels.length - BATCH
    )
      void fetchNextPage();
  }, [
    range.last,
    active,
    channels.length,
    hasNextPage,
    isFetchingNextPage,
    fetchNextPage,
  ]);

  const shown = channels[active] as BaseItemDto | undefined;
  const shownProgrammes = shown ? schedules.get(shown.Id!) : undefined;

  const trimmedQuery = query.trim().toLowerCase();
  const visibleChannels = React.useMemo(() => {
    if (!trimmedQuery) return channels;
    return channels.filter((c) => {
      if ((c.Name ?? '').toLowerCase().includes(trimmedQuery)) return true;
      if ((c.ChannelNumber ?? '').toLowerCase().includes(trimmedQuery))
        return true;
      const progs = schedules.get(c.Id!);
      return !!progs?.some((p) =>
        (p.Name ?? '').toLowerCase().includes(trimmedQuery)
      );
    });
  }, [channels, schedules, trimmedQuery]);

  const play = (channel: BaseItemDto) => {
    if (canPreview())
      playDocked({
        itemId: channel.Id!,
        sourceId: lastVersions.get(channel.Id!)?.id ?? '',
        startMs: 0,
      });
    else picker.play(channel);
  };
  const watch = (channel: BaseItemDto) => {
    if (docked && playingId === channel.Id) expandPlayback();
    else play(channel);
  };
  // Up from the channels lands on the group they are from, which a pill
  // focused on the way would pick instead.
  const leaveUp = () => {
    const target =
      find('[data-name=live-group] [aria-selected=true]') ??
      find('[data-ui=live-group-picker]');
    if (target) focusOn(target);
  };
  // The guide has the programme's details above it, where the list has the groups.
  const leaveGuideUp = () => {
    const target = find('[data-ui=live-top] button');
    if (target) focusOn(target);
    else leaveUp();
  };
  // Down from the picker skips the pills, which would pick another group.
  useAction('nav.down', () => {
    if (document.activeElement !== find('[data-ui=live-group-picker]'))
      return false;
    const grid = channelsBox();
    if (grid) focusOn(grid);
    else return pages.isLoading;
  });
  // Toward the pills, the picker goes to the app's own groups.
  const pillsFrom = (side: Direction) => () => {
    const picker = find('[data-ui=live-group-picker]');
    if (
      !picker ||
      side !== navSide('start') ||
      document.activeElement !== picker
    )
      return false;
    const target =
      find('[data-name=live-group] [aria-selected=true]') ??
      find('[data-name=live-group] [data-ui=pill-tab]:last-child');
    if (!target) return false;
    // Narrow windows put the picker on its own line, at the start.
    const at = target.getBoundingClientRect();
    const from = picker.getBoundingClientRect();
    if (side === 'left' ? at.right > from.left : at.left < from.right)
      return false;
    moveTo(target, side);
  };
  useAction('nav.left', pillsFrom('left'));
  useAction('nav.right', pillsFrom('right'));
  // A remote's digits go to the channel with that number, loading on to it.
  // Numbers run through the whole lineup, so one outside the group opens All
  // channels on it.
  const byNumber = useChannelByNumber();
  const goToNumber = async (number: string) => {
    const index = await indexOf(
      (c, list) => hasNumber(list, c, number),
      NUMBER_PAGES
    );
    if (index >= 0) {
      rememberChannel(channels[index]?.Id);
      place(index);
      focusChannels();
      return true;
    }
    if (group === ALL) return false;
    const channel = await byNumber(number);
    if (!channel) return false;
    rememberChannel(channel.Id);
    seeking.current = true;
    chooseGroup(ALL);
    return true;
  };
  const numbers = useNumberEntry(goToNumber, (text) => toast(text));
  useAction('player.jump', (digit) => {
    if (isTextField(document.activeElement)) return false;
    numbers.type(digit);
  });
  // The guide and the list keep their keys from the actions, digits with them.
  const onDigit = (e: React.KeyboardEvent) => {
    const keyed = (e.target as Element).closest('[role=grid], [role=listbox]');
    if (!keyed || !/^[0-9]$/.test(e.key)) return;
    e.preventDefault();
    numbers.type(e.key);
  };
  // Back to today, at what is on now, on the channel the keys are on.
  const jumpToNow = () => {
    setDayOffset(0);
    place(active, Date.now());
    focusChannels();
  };
  useAction(
    'live.now',
    () => {
      if (isTextField(document.activeElement)) return false;
      jumpToNow();
    },
    guide
  );
  const fromStart = (programme: BaseItemDto) => {
    if (canPreview())
      playDocked({ itemId: programme.Id!, sourceId: '', startMs: 0 });
    else picker.play(programme);
  };
  const remind = (programme: BaseItemDto) => {
    const time = (programme.StartDate && airTime(programme.StartDate)) ?? '';
    if (reminders.toggle(programme))
      toast.success(t`You'll be reminded at ${time}`);
    else toast(t`Reminder removed`);
  };
  // One on now plays its channel, an earlier one from its start where the
  // channel keeps it, and a later one sets a reminder.
  const playFromGuide = (channel: BaseItemDto, programme?: BaseItemDto) => {
    if (!programme || (startOf(programme) <= now && now < endOf(programme)))
      watch(channel);
    else if (startOf(programme) > now) remind(programme);
    else if (caughtUp(programme)) fromStart(programme);
  };

  if (view.isError)
    return (
      <PageMessage>
        <EmptyState
          section="live-tv"
          meta={<Trans>00 / LIVE TV</Trans>}
          title={<Trans>Live TV could not be read</Trans>}
          retry={() => void view.refetch()}
        >
          <Trans>
            The server did not answer. Check the connection and try again.
          </Trans>
        </EmptyState>
      </PageMessage>
    );
  if (!view.isLoading && !view.data)
    return (
      <PageMessage>
        <EmptyState
          section="live-tv"
          meta={<Trans>0 CHANNELS · STANDBY</Trans>}
          title={<Trans>No live TV here</Trans>}
        >
          <Trans>
            Channels show here once your setup has an addon with live TV.
          </Trans>
        </EmptyState>
      </PageMessage>
    );

  const loading = live.isLoading || view.isLoading;
  const days = dayOffsets(today, guideRange).map((offset) => ({
    value: offset,
    label: dayName(
      offset,
      new Date(today).setDate(new Date(today).getDate() + offset)
    ),
  }));
  const ownGroups = groups.filter((g) => OWN_GROUPS.has(g.id));
  const addonGroups = groups.filter((g) => !OWN_GROUPS.has(g.id));
  // Many groups go in a searchable picker, after the app's own.
  const picked = !fitsAsPills(addonGroups.map((g) => g.name));
  const chooseGroup = (next: string) => {
    rememberGroup(next);
    navigate(to.live({ group: next, view: requestedView }), {
      replace: true,
    });
  };
  const empty = !loading && !channels.length && (
    <EmptyState
      section="live-tv"
      meta={<Trans>0 CHANNELS · STANDBY</Trans>}
      action={
        group !== ALL && groups.some((g) => g.id === ALL)
          ? {
              label: <Trans>Show all channels</Trans>,
              onClick: () => chooseGroup(ALL),
            }
          : undefined
      }
    >
      <Trans>No channels in this group.</Trans>
    </EmptyState>
  );
  const numberShown = numbers.typed && (
    <NumberEntry typed={numbers.typed} className="fixed z-50" />
  );
  const header = (
    <header
      data-ui="guide-toolbar"
      className={cn('flex flex-none flex-col', guide ? 'gap-2 pb-1' : 'gap-4')}
    >
      {!guide && (
        <>
          <SectionSwitch />
          <PageHeader title={<Trans>Live TV</Trans>} />
        </>
      )}
      <FilterBar
        name="live"
        end={
          <>
            <div className="relative flex items-center">
              <BiSearch
                aria-hidden
                className="pointer-events-none absolute start-2.5 text-sm text-[--muted]"
              />
              <input
                type="search"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder={t`Search channels or shows`}
                aria-label={t`Search channels or shows`}
                data-ui="guide-search"
                className="h-8 w-44 rounded-full border border-[--border] bg-[--subtle] pe-7 ps-8 text-xs text-[--foreground] placeholder:text-[--muted] focus:border-[--ring] focus:outline-none sm:w-52"
              />
              {query && (
                <button
                  type="button"
                  aria-label={t`Clear`}
                  onClick={() => setQuery('')}
                  className="absolute end-2 text-[--muted] hover:text-[--foreground]"
                >
                  <BiX className="text-sm" />
                </button>
              )}
            </div>
            {picked && (
              <Combobox
                data-ui="live-group-picker"
                aria-label={t`Group`}
                placeholder={t`Groups`}
                emptyMessage={t`Nothing matches.`}
                keepOpenOnSelect={false}
                className="rounded-full"
                fieldClass="sm:w-52"
                options={addonGroups.map((g) => ({
                  value: g.id,
                  label: g.name,
                  textValue: g.name,
                }))}
                value={addonGroups.some((g) => g.id === group) ? [group] : []}
                onValueChange={(next) => next[0] && chooseGroup(next[0])}
                {...pickOnFocus(
                  addonGroup && addonGroup !== group
                    ? () => chooseGroup(addonGroup)
                    : undefined
                )}
              />
            )}
            {guide && (
              <>
                <Button
                  data-ui="live-now"
                  size="sm"
                  intent="gray-subtle"
                  className="rounded-full"
                  leftIcon={<BiTime />}
                  onClick={jumpToNow}
                >
                  <Trans>Now</Trans>
                </Button>
                <div
                  data-ui="guide-zoom"
                  className="flex items-center rounded-full border border-[--border] bg-[--subtle] p-0.5"
                >
                  <IconButton
                    size="xs"
                    intent="gray-basic"
                    className="rounded-full"
                    icon={<BiMinus />}
                    aria-label={t`Zoom out`}
                    disabled={zoomIndex === 0}
                    onClick={() => stepZoom(-1)}
                  />
                  <IconButton
                    size="xs"
                    intent="gray-basic"
                    className="rounded-full"
                    icon={<BiPlus />}
                    aria-label={t`Zoom in`}
                    disabled={zoomIndex === ZOOM_LEVELS.length - 1}
                    onClick={() => stepZoom(1)}
                  />
                </div>
                <DayPicker
                  days={days}
                  value={dayOffset}
                  onChange={(offset) => {
                    setDayOffset(offset);
                    // Another day opens at the same time of day.
                    place(
                      active,
                      new Date(now).setDate(new Date(now).getDate() + offset)
                    );
                  }}
                />
              </>
            )}
          </>
        }
      >
        <PillTabs
          name="live-group"
          options={(picked ? ownGroups : groups).map((g) => ({
            value: g.id,
            label: g.name,
          }))}
          value={group}
          onChange={chooseGroup}
        />
        {wide && hasGuide && (
          <PillTabs
            name="live-view"
            options={[
              { value: 'guide' as const, label: t`Guide` },
              { value: 'list' as const, label: t`Channels` },
            ]}
            value={shownView}
            onChange={(next) => {
              const playingRow = channels.findIndex((c) => c.Id === playingId);
              if (playingRow >= 0) {
                place(
                  playingRow,
                  new Date(now).setDate(new Date(now).getDate() + dayOffset)
                );
              }
              rememberView(next);
              navigate(to.live({ group: requested, view: next }), {
                replace: true,
              });
            }}
          />
        )}
      </FilterBar>
    </header>
  );

  if (guide) {
    const guideChannels = visibleChannels;
    const guideActive = Math.min(active, Math.max(0, guideChannels.length - 1));
    const guideShown = guideChannels[guideActive] ?? shown;
    const guideShownProgs = guideShown
      ? schedules.get(guideShown.Id!)
      : undefined;
    const programme = programmeAt(guideShownProgs, at);
    return (
      <div
        ref={root}
        data-ui="live-tv"
        data-view="guide"
        className={cn(PAGE, 'gap-2.5')}
        onKeyDown={onDigit}
      >
        {numberShown}
        {header}
        {/* Always-visible compact Zaply preview strip — keeps live video preview without crushing the EPG grid. */}
        <div
          data-ui="guide-preview-strip"
          className="flex h-[8.5rem] flex-none items-center gap-4 rounded-2xl p-2.5 sm:h-[9.5rem]"
        >
          <Preview
            channel={guideShown}
            programme={programme}
            playing={docked}
            onPress={() =>
              docked ? expandPlayback() : guideShown && watch(guideShown)
            }
            className="h-full w-auto flex-none rounded-xl"
          />
          {guideShown ? (
            <ProgrammeDetails
              className="flex-1 pe-1"
              channel={guideShown}
              programme={programme}
              now={now}
              playing={docked && playingId === guideShown.Id}
              onWatch={() => watch(guideShown)}
              onFromStart={() => programme && fromStart(programme)}
              reminded={reminders.has(programme?.Id)}
              onRemind={() => programme && remind(programme)}
              backups={lineup.backups.get(guideShown.Id!)?.length}
            />
          ) : (
            <div className="flex-1" />
          )}
        </div>
        {loading ? (
          <GuidePlaceholder
            pxPerMinute={pxPerMinute}
            className="min-h-0 flex-1"
          />
        ) : trimmedQuery && !guideChannels.length ? (
          <EmptyState
            action={{
              label: <Trans>Clear</Trans>,
              onClick: () => setQuery(''),
            }}
          >
            <Trans>Nothing matches.</Trans>
          </EmptyState>
        ) : (
          empty || (
            <div data-nav-start className="flex min-h-0 flex-1 flex-col pb-3">
              <Guide
                className="min-h-0 flex-1"
                channels={guideChannels}
                total={
                  trimmedQuery
                    ? guideChannels.length
                    : Math.max(total, guideChannels.length)
                }
                schedules={schedules}
                dayStart={dayStart}
                now={now}
                placed={focusFrom}
                playingId={playingId}
                pxPerMinute={pxPerMinute}
                onZoom={stepZoom}
                onFocus={(next) => follow(next.row, next.at)}
                onPlay={playFromGuide}
                onRange={onRange}
                onLeaveUp={leaveGuideUp}
                reminded={reminded}
              />
            </div>
          )
        )}
      </div>
    );
  }

  const listChannels = visibleChannels;
  const list = loading ? (
    <div className="space-y-2 p-1">
      {Array.from({ length: 8 }, (_, i) => (
        <Skeleton key={i} className="h-[68px] w-full rounded-xl" />
      ))}
    </div>
  ) : trimmedQuery && !listChannels.length ? (
    <EmptyState
      action={{
        label: <Trans>Clear</Trans>,
        onClick: () => setQuery(''),
      }}
    >
      <Trans>Nothing matches.</Trans>
    </EmptyState>
  ) : (
    empty || (
      <ChannelList
        className="min-h-0 flex-1"
        channels={listChannels}
        total={
          trimmedQuery
            ? listChannels.length
            : Math.max(total, listChannels.length)
        }
        schedules={schedules}
        now={now}
        placed={focusFrom}
        playingId={playingId}
        onActive={follow}
        onLeaveUp={leaveUp}
        onPlay={watch}
        onRange={onRange}
      />
    )
  );

  const listShown =
    listChannels[Math.min(active, Math.max(0, listChannels.length - 1))] ??
    shown;
  const listShownProgs = listShown ? schedules.get(listShown.Id!) : undefined;
  const listCurrent = listShownProgs
    ? airingAt(listShownProgs, now)
    : undefined;
  return (
    <div
      ref={root}
      data-ui="live-tv"
      data-view="list"
      className={PAGE}
      onKeyDown={onDigit}
    >
      {numberShown}
      {header}
      {!wide && docked && (
        <Preview playing onPress={expandPlayback} className="flex-none" />
      )}
      <div className="flex min-h-0 flex-1 gap-6">
        <div
          data-nav-start
          className="flex min-h-0 min-w-0 flex-1 flex-col lg:max-w-md xl:max-w-lg"
        >
          {list}
        </div>
        {wide && (
          <aside
            data-ui="live-side"
            className="flex min-h-0 min-w-0 flex-1 flex-col gap-4 pb-4"
          >
            {/* Zaply layout: Preview paired side-by-side with stacked action rail. */}
            <div className="flex flex-none items-start gap-3">
              <Preview
                channel={listShown}
                programme={listCurrent}
                playing={docked}
                onPress={() =>
                  docked ? expandPlayback() : listShown && watch(listShown)
                }
                className="min-w-0 flex-1 max-w-[min(100%,56dvh)]"
              />
              {listShown && (
                <LiveActionRail
                  channel={listShown}
                  playing={docked && playingId === listShown.Id}
                  onWatch={() => watch(listShown)}
                  catchupAvailable={caughtUp(listCurrent)}
                  onCatchup={() => listCurrent && fromStart(listCurrent)}
                  className="w-36 flex-none"
                />
              )}
            </div>
            {listShown && (
              <ChannelDetails
                channel={listShown}
                programmes={listShownProgs}
                now={now}
                playing={docked && playingId === listShown.Id}
                onWatch={() => watch(listShown)}
                reminded={reminded}
                onRemind={remind}
                backups={lineup.backups.get(listShown.Id!)?.length}
              />
            )}
          </aside>
        )}
      </div>
    </div>
  );
}
