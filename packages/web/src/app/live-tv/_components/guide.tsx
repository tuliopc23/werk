import { createWerkIcon } from '@aiostreams/ui/icons';
import { t } from '@lingui/core/macro';
import React from 'react';
import { cn } from '@aiostreams/ui/core/styling';
import { airTime, clockTime } from '@/lib/format';
import { move, runAction } from '@/lib/input';
import {
  airedShare,
  caughtUp,
  endOf,
  startOf,
} from '@/features/live-tv/live-tv';
import { epgToneOf, splitChannelMeta } from '@/features/live-tv/epg-theme';
import type { BaseItemDto } from '@/lib/jellyfin/types';
import { OVERSCAN, useKeyFocus } from '@/features/live-tv/channel-list';
import { useOpenItemMenu } from '@/components/media/item-menu';
import { ChannelTile } from './channel-details';

const BiBell = createWerkIcon('notifications');
const BiReset = createWerkIcon('replay');

const ROW = 68;
const RULER = 36;
const CHANNEL_COLUMN = 268;
const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;
const HALF_HOUR = 30 * MINUTE;
/** Programmes are drawn a chunk at a time, so a scroll redraws rows only now and then. */
const CHUNK_PX = 640;
/** Room kept between the active programme and the edges as keys move it. */
const EDGE_PX = 88;
const EDGE_ROWS = 2;
const DRAG_THRESHOLD_PX = 6;

const xOf = (at: number, dayStart: number, pxPerMinute: number) =>
  ((at - dayStart) / MINUTE) * pxPerMinute;

/** Where the keys are: a row, and a time its programme is found at. */
export interface GuideFocus {
  row: number;
  at: number;
}

/** Programme lengths, in half hours. */
const PLACEHOLDER_ROWS = [
  [2, 1, 3, 2, 2],
  [1, 2, 2, 3, 1],
  [3, 1, 2, 1, 2],
  [2, 2, 1, 2, 3],
];

export function GuidePlaceholder({
  pxPerMinute = 5,
  className,
}: {
  pxPerMinute?: number;
  className?: string;
}) {
  const halfHour = 30 * pxPerMinute;
  return (
    <div
      aria-hidden
      data-ui="guide-placeholder"
      className={cn('animate-pulse overflow-hidden', className)}
    >
      <div style={{ height: RULER }} />
      {Array.from({ length: 10 }, (_, i) => (
        <div key={i} className="flex" style={{ height: ROW }}>
          <div
            className="flex flex-none items-center gap-2.5 px-3"
            style={{ width: CHANNEL_COLUMN }}
          >
            <div className="h-10 w-14 flex-none rounded-lg bg-[--subtle]" />
            <div className="h-3.5 flex-1 rounded-full bg-[--subtle]" />
          </div>
          {PLACEHOLDER_ROWS[i % PLACEHOLDER_ROWS.length].map((length, j) => (
            <div
              key={j}
              className="my-1.5 flex-none px-1"
              style={{ width: length * halfHour }}
            >
              <div className="h-full rounded-xl bg-[--subtle]" />
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}

/** The programme at `at`, or the next one after it. */
export function programmeAt(
  programmes: BaseItemDto[] | undefined,
  at: number
): BaseItemDto | undefined {
  return programmes?.find((p) => endOf(p) > at);
}

/**
 * UHF-inspired color-coded EPG grid paired with Werk's live preview header.
 * Supports mouse drag-to-scroll, wheel/Shift+wheel panning, zoom, and TV remote navigation.
 */
export function Guide({
  channels,
  total,
  schedules,
  dayStart,
  now,
  placed,
  playingId,
  pxPerMinute = 5,
  onZoom,
  onFocus,
  onPlay,
  onRange,
  onLeaveUp,
  reminded,
  className,
}: {
  channels: BaseItemDto[];
  total: number;
  schedules: Map<string, BaseItemDto[]>;
  dayStart: number;
  now: number;
  placed: GuideFocus;
  playingId?: string;
  pxPerMinute?: number;
  onZoom?(direction: 1 | -1): void;
  onFocus(focus: GuideFocus): void;
  onPlay(channel: BaseItemDto, programme?: BaseItemDto): void;
  onRange(first: number, last: number): void;
  /** Up from the first row, which the page sends on to what is above. */
  onLeaveUp(): void;
  reminded: ReadonlySet<string>;
  className?: string;
}) {
  const scroller = React.useRef<HTMLDivElement>(null);
  const [dragging, setDragging] = React.useState(false);
  const dragState = React.useRef<{
    active: boolean;
    moved: boolean;
    startX: number;
    startY: number;
    scrollLeft: number;
    scrollTop: number;
  }>({
    active: false,
    moved: false,
    startX: 0,
    startY: 0,
    scrollLeft: 0,
    scrollTop: 0,
  });
  const suppressClick = React.useRef(false);

  const [view, setView] = React.useState({
    top: 0,
    left: 0,
    width: 0,
    height: 0,
  });
  const openMenu = useOpenItemMenu();
  const dayEnd = dayStart + DAY;
  const width = CHANNEL_COLUMN + xOf(dayEnd, dayStart, pxPerMinute);
  const [keys, setFocus] = useKeyFocus(placed, onFocus);
  const focus = {
    row: Math.max(0, Math.min(keys.row, channels.length - 1)),
    at: keys.at,
  };

  React.useLayoutEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const measure = () => {
      // eslint-disable-next-line lingui/no-unlocalized-strings -- a CSS variable
      el.style.setProperty('--guide-scroll', `${el.scrollLeft}px`);
      // Rows and cells are drawn a chunk at a time, so only a chunk change
      // needs a render; a scroll pixel must not re-render the guide, which
      // on a 2020 TV is the difference between smooth and frozen.
      setView((last) =>
        Math.floor(last.top / ROW) === Math.floor(el.scrollTop / ROW) &&
        Math.floor(last.left / CHUNK_PX) ===
          Math.floor(el.scrollLeft / CHUNK_PX) &&
        last.width === el.clientWidth &&
        last.height === el.clientHeight
          ? last
          : {
              top: el.scrollTop,
              left: el.scrollLeft,
              width: el.clientWidth,
              height: el.clientHeight,
            }
      );
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    el.addEventListener('scroll', measure, { passive: true });
    return () => {
      observer.disconnect();
      el.removeEventListener('scroll', measure);
    };
  }, []);

  // Re-anchor timeline center when zoom scale changes.
  const prevScale = React.useRef(pxPerMinute);
  React.useLayoutEffect(() => {
    const el = scroller.current;
    if (!el || prevScale.current === pxPerMinute) return;
    const visibleW = Math.max(0, el.clientWidth - CHANNEL_COLUMN);
    const centerMinutes = (el.scrollLeft + visibleW / 2) / prevScale.current;
    prevScale.current = pxPerMinute;
    el.scrollLeft = Math.max(0, centerMinutes * pxPerMinute - visibleW / 2);
  }, [pxPerMinute]);

  // Support Ctrl/Cmd+wheel zoom and Shift+wheel horizontal scroll.
  const onWheel = (e: React.WheelEvent) => {
    const el = scroller.current;
    if (!el) return;
    if ((e.ctrlKey || e.metaKey) && onZoom) {
      e.preventDefault();
      if (Math.abs(e.deltaY) > 4) onZoom(e.deltaY < 0 ? 1 : -1);
      return;
    }
    if (e.shiftKey && Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
      e.preventDefault();
      el.scrollLeft += e.deltaY;
    }
  };

  // Drag-to-scroll for effortless mouse navigation across time and channels.
  const onPointerDown = (e: React.PointerEvent) => {
    if (e.pointerType !== 'mouse' || e.button !== 0) return;
    const el = scroller.current;
    if (!el) return;
    dragState.current = {
      active: true,
      moved: false,
      startX: e.clientX,
      startY: e.clientY,
      scrollLeft: el.scrollLeft,
      scrollTop: el.scrollTop,
    };
  };
  const onPointerMove = (e: React.PointerEvent) => {
    const drag = dragState.current;
    const el = scroller.current;
    if (!drag.active || !el) return;
    const dx = e.clientX - drag.startX;
    const dy = e.clientY - drag.startY;
    if (!drag.moved && Math.hypot(dx, dy) > DRAG_THRESHOLD_PX) {
      drag.moved = true;
      setDragging(true);
    }
    if (drag.moved) {
      el.scrollLeft = drag.scrollLeft - dx;
      el.scrollTop = drag.scrollTop - dy;
    }
  };
  const endDrag = () => {
    if (dragState.current.moved) {
      suppressClick.current = true;
      setTimeout(() => {
        suppressClick.current = false;
      }, 60);
    }
    dragState.current.active = false;
    dragState.current.moved = false;
    setDragging(false);
  };

  const first = Math.max(0, Math.floor(view.top / ROW) - OVERSCAN);
  const last = Math.min(
    total - 1,
    Math.ceil((view.top + view.height) / ROW) + OVERSCAN
  );
  const latestRange = React.useRef(onRange);
  latestRange.current = onRange;
  React.useEffect(() => {
    latestRange.current(first, last);
  }, [first, last]);

  // A day opens on the time the focus is at, which is now for today.
  React.useLayoutEffect(() => {
    const el = scroller.current;
    if (el)
      el.scrollLeft = Math.max(
        0,
        xOf(focus.at - HALF_HOUR, dayStart, pxPerMinute)
      );
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dayStart]);

  const focusChannel = channels[focus.row];
  const focused = programmeAt(
    focusChannel && schedules.get(focusChannel.Id!),
    focus.at
  );
  const focusStart = focused ? Math.max(startOf(focused), dayStart) : focus.at;
  const focusEnd = focused ? Math.min(endOf(focused), dayEnd) : focus.at;
  const focusSpan = React.useRef({ start: focusStart, end: focusEnd });
  focusSpan.current = { start: focusStart, end: focusEnd };

  // Follows the focus only as it moves: a scroll that loads other rows' programmes leaves it be.
  React.useLayoutEffect(() => {
    const el = scroller.current;
    if (!el || !el.clientHeight) return;
    const top = focus.row * ROW;
    const margin = EDGE_ROWS * ROW;
    const visible = el.clientHeight - RULER;
    if (top - margin < el.scrollTop) el.scrollTop = Math.max(0, top - margin);
    else if (top + ROW + margin > el.scrollTop + visible)
      el.scrollTop = top + ROW + margin - visible;
    // Only a programme out of sight moves the time, so up and down keep it.
    const from = xOf(focusSpan.current.start, dayStart, pxPerMinute);
    const to = xOf(focusSpan.current.end, dayStart, pxPerMinute);
    const shown = el.clientWidth - CHANNEL_COLUMN;
    if (to < el.scrollLeft + EDGE_PX || from > el.scrollLeft + shown - EDGE_PX)
      el.scrollLeft = Math.max(0, from - EDGE_PX);
  }, [focus.row, focus.at, dayStart, pxPerMinute]);

  const go = (row: number, at = focus.at) =>
    setFocus({ row: Math.max(0, Math.min(total - 1, row)), at });
  const step = (sign: number) => {
    const programmes = focusChannel && schedules.get(focusChannel.Id!);
    if (!programmes?.length || !focused) {
      const at = focus.at + sign * HALF_HOUR;
      if (at < dayStart) return move('left');
      if (at < dayEnd) go(focus.row, at);
      return;
    }
    const index = programmes.indexOf(focused);
    const next = programmes[index + sign];
    if (!next || endOf(next) <= dayStart || startOf(next) >= dayEnd) {
      if (sign < 0) move('left');
      return;
    }
    go(focus.row, Math.max(startOf(next), dayStart));
  };
  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    const pageRows = Math.max(1, Math.floor((view.height - RULER) / ROW) - 1);
    switch (e.key) {
      case 'ArrowDown':
        if (focus.row < total - 1) go(focus.row + 1);
        break;
      case 'ArrowUp':
        if (focus.row > 0) go(focus.row - 1);
        else onLeaveUp();
        break;
      case 'ArrowLeft':
        step(-1);
        break;
      case 'ArrowRight':
        step(1);
        break;
      case 'PageDown':
        go(focus.row + pageRows);
        break;
      case 'PageUp':
        go(focus.row - pageRows);
        break;
      case 'Enter':
      case ' ':
        if (focusChannel) onPlay(focusChannel, focused);
        break;
      case 'Escape':
        runAction('back');
        break;
      default:
        return;
    }
    e.preventDefault();
  };

  const pointed = (target: EventTarget) => {
    const cell = (target as Element).closest<HTMLElement>('[data-row]');
    if (!cell) return null;
    const row = Number(cell.dataset.row);
    const at = cell.dataset.at ? Number(cell.dataset.at) : focus.at;
    return { row, at };
  };

  const left = (Math.floor(view.left / CHUNK_PX) - 1) * CHUNK_PX;
  const right = (Math.ceil((view.left + view.width) / CHUNK_PX) + 1) * CHUNK_PX;
  const rows: React.ReactNode[] = [];
  for (let i = first; i <= last; i++) {
    const channel = channels[i];
    rows.push(
      <GuideRow
        key={channel?.Id ?? `loading-${i}`}
        index={i}
        channel={channel}
        programmes={channel && schedules.get(channel.Id!)}
        dayStart={dayStart}
        pxPerMinute={pxPerMinute}
        left={left}
        right={right}
        now={now}
        focusAt={i === focus.row ? focusStart : undefined}
        playing={!!channel && channel.Id === playingId}
        reminded={reminded}
      />
    );
  }

  const nowX =
    now >= dayStart && now < dayEnd ? xOf(now, dayStart, pxPerMinute) : null;
  return (
    <div
      data-ui="guide-frame"
      className={cn(
        'relative flex min-h-0 flex-1 overflow-hidden rounded-2xl',
        className
      )}
    >
      <div
        ref={scroller}
        data-ui="guide"
        data-dragging={dragging || undefined}
        // Time runs left to right, as cells are placed from the left.
        dir="ltr"
        role="grid"
        tabIndex={0}
        data-focus="own"
        aria-label={t`Guide`}
        aria-rowcount={total}
        className={cn(
          'relative min-h-0 w-full flex-1 overflow-auto overscroll-contain [scrollbar-width:thin]',
          dragging ? 'cursor-grabbing select-none' : 'cursor-grab'
        )}
        onWheel={onWheel}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={endDrag}
        onPointerLeave={endDrag}
        onPointerCancel={endDrag}
        onKeyDown={onKeyDown}
        onClick={(e) => {
          if (suppressClick.current) return;
          const at = pointed(e.target);
          const channel = at && channels[at.row];
          if (!at || !channel) return;
          go(at.row, at.at);
          onPlay(channel, programmeAt(schedules.get(channel.Id!), at.at));
        }}
        onContextMenu={(e) => {
          const at = pointed(e.target);
          const channel = channels[at?.row ?? focus.row];
          if (!channel || !openMenu) return;
          e.preventDefault();
          openMenu({ item: channel }, e);
        }}
      >
        <div
          className="relative"
          style={{ width, height: RULER + total * ROW }}
        >
          <Ruler
            dayStart={dayStart}
            pxPerMinute={pxPerMinute}
            left={left}
            right={right}
            now={now}
            nowX={nowX}
          />
          {rows}
          {nowX !== null && (
            <div
              data-ui="guide-now"
              aria-hidden
              className="pointer-events-none absolute z-[1]"
              style={{
                left: CHANNEL_COLUMN + nowX,
                top: RULER,
                height: total * ROW,
              }}
            />
          )}
        </div>
      </div>
    </div>
  );
}

const Ruler = React.memo(function Ruler({
  dayStart,
  pxPerMinute,
  left,
  right,
  now,
  nowX,
}: {
  dayStart: number;
  pxPerMinute: number;
  left: number;
  right: number;
  now: number;
  nowX: number | null;
}) {
  const halfWidth = xOf(dayStart + HALF_HOUR, dayStart, pxPerMinute);
  const marks: React.ReactNode[] = [];
  for (let at = dayStart; at < dayStart + DAY; at += HALF_HOUR) {
    const x = xOf(at, dayStart, pxPerMinute);
    if (x + halfWidth < left || x > right) continue;
    const isHour = new Date(at).getMinutes() === 0;
    marks.push(
      <span
        key={at}
        data-hour={isHour || undefined}
        className={cn(
          'absolute top-0 flex h-full items-center border-s ps-2 text-xs tabular-nums',
          isHour
            ? 'border-[--border] font-semibold text-[--werk-ink]'
            : 'border-[--subtle-highlight] text-[--muted]'
        )}
        style={{ left: CHANNEL_COLUMN + x }}
      >
        {clockTime(at)}
      </span>
    );
  }
  return (
    <div
      data-ui="guide-ruler"
      className="sticky top-0 z-[3]"
      style={{ height: RULER }}
    >
      {marks}
      {nowX !== null && (
        <span
          data-ui="guide-now-pill"
          className="pointer-events-none absolute top-1/2 z-[1] -translate-x-1/2 -translate-y-1/2 rounded-full px-2 py-0.5 text-[11px] font-bold tabular-nums"
          style={{ left: CHANNEL_COLUMN + nowX }}
        >
          {clockTime(now)}
        </span>
      )}
      <div
        data-ui="guide-corner"
        className="sticky start-0 z-[2] flex h-full items-center px-3 text-xs font-semibold text-[--muted-highlight]"
        style={{ width: CHANNEL_COLUMN }}
      >
        {t`Channel`}
      </div>
    </div>
  );
});

const GuideRow = React.memo(function GuideRow({
  index,
  channel,
  programmes,
  dayStart,
  pxPerMinute,
  left,
  right,
  now,
  focusAt,
  playing,
  reminded,
}: {
  index: number;
  channel: BaseItemDto | undefined;
  programmes: BaseItemDto[] | undefined;
  dayStart: number;
  pxPerMinute: number;
  left: number;
  right: number;
  now: number;
  /** The start of the programme the keys are on, in this row. */
  focusAt?: number;
  playing: boolean;
  reminded: ReadonlySet<string>;
}) {
  const dayEnd = dayStart + DAY;
  const meta = channel ? splitChannelMeta(channel.Name) : undefined;
  const cells: React.ReactNode[] = [];
  for (const p of programmes ?? []) {
    const start = Math.max(startOf(p), dayStart);
    const end = Math.min(endOf(p), dayEnd);
    if (end <= start) continue;
    const x = xOf(start, dayStart, pxPerMinute);
    const w = xOf(end, dayStart, pxPerMinute) - x;
    if (x + w < left || x > right) continue;
    const airing = startOf(p) <= now && now < endOf(p);
    const hasCatchup = caughtUp(p);
    const gone = endOf(p) <= now && !hasCatchup;
    const focused = focusAt === start;
    const isReminded = reminded.has(p.Id!);
    const tone = epgToneOf(p, channel);
    const showOverview = w >= 280 && !!p.Overview;
    cells.push(
      <div
        key={p.Id}
        role="gridcell"
        aria-selected={focused}
        data-ui="guide-cell"
        data-tone={tone}
        data-row={index}
        data-at={start}
        data-airing={airing || undefined}
        data-catchup={hasCatchup || undefined}
        data-reminder={isReminded || undefined}
        data-active={focused || undefined}
        data-focus-frame={focused || undefined}
        data-past={gone || undefined}
        className="absolute inset-y-1.5 overflow-hidden rounded-xl px-2.5 py-1.5 text-start"
        style={
          {
            left: CHANNEL_COLUMN + x + 3,
            width: Math.max(0, w - 6),
            '--x': `${x}px`,
            '--w': `${w}px`,
          } as React.CSSProperties
        }
      >
        <div
          data-name="text"
          className="relative z-[1] flex h-full flex-col justify-center"
        >
          <div className="flex items-center gap-1.5 text-[11px] font-medium leading-none opacity-80">
            <span className="tabular-nums">
              {p.StartDate && airTime(p.StartDate)}
            </span>
            {airing && (
              <span
                data-ui="guide-live-dot"
                className="size-1.5 rounded-full"
              />
            )}
            {hasCatchup && (
              <BiReset aria-label={t`From the start`} className="size-3.5" />
            )}
            {isReminded && (
              <BiBell aria-label={t`Reminder`} className="size-3" />
            )}
          </div>
          <p className="mt-0.5 truncate text-[13px] font-semibold leading-snug">
            {p.Name}
          </p>
          {showOverview && (
            <p className="truncate text-[11px] leading-tight opacity-75">
              {p.Overview}
            </p>
          )}
        </div>
        {airing && (
          <div
            data-ui="guide-cell-progress"
            aria-hidden
            className="pointer-events-none absolute inset-x-0 bottom-0 h-[3px]"
          >
            <div
              data-ui="guide-cell-progress-fill"
              className="h-full"
              style={{ width: `${airedShare(p, now) * 100}%` }}
            />
          </div>
        )}
      </div>
    );
  }
  const empty = channel && !programmes?.length;
  const rowWidth = xOf(dayEnd, dayStart, pxPerMinute);
  return (
    <div
      role="row"
      data-ui="guide-row"
      data-playing={playing || undefined}
      className="absolute inset-x-0"
      style={{ top: RULER + index * ROW, height: ROW }}
    >
      <div
        data-ui="guide-channel"
        data-row={index}
        className="sticky start-0 z-[2] flex h-full items-center gap-2.5 px-2.5"
        style={{ width: CHANNEL_COLUMN }}
      >
        {channel ? (
          <>
            <span className="w-7 flex-none text-end text-[11px] tabular-nums text-[--muted]">
              {channel.ChannelNumber}
            </span>
            <ChannelTile channel={channel} size="md" playing={playing} />
            <div className="min-w-0 flex-1">
              <p className="truncate text-[13px] font-semibold leading-tight">
                {meta?.name}
              </p>
              {(meta?.region || !!meta?.badges.length) && (
                <div className="mt-0.5 flex flex-wrap items-center gap-1">
                  {meta?.region && (
                    <span data-ui="guide-quality-chip">{meta.region}</span>
                  )}
                  {meta?.badges.slice(0, 2).map((badge) => (
                    <span key={badge} data-ui="guide-quality-chip">
                      {badge}
                    </span>
                  ))}
                </div>
              )}
            </div>
          </>
        ) : (
          <div className="h-10 w-full animate-pulse rounded-xl bg-[--subtle]" />
        )}
      </div>
      {cells}
      {empty && (
        <div
          role="gridcell"
          data-ui="guide-cell"
          data-tone={0}
          data-empty="true"
          data-row={index}
          data-active={focusAt !== undefined || undefined}
          data-focus-frame={focusAt !== undefined || undefined}
          className="absolute inset-y-1.5 flex items-center overflow-hidden rounded-xl px-3 text-sm"
          style={
            {
              left: CHANNEL_COLUMN + 3,
              width: Math.max(0, rowWidth - 6),
              '--x': '0px',
              '--w': `${rowWidth}px`,
            } as React.CSSProperties
          }
        >
          <span data-name="text" className="truncate opacity-70">
            {meta?.name ?? channel?.Name}
          </span>
        </div>
      )}
    </div>
  );
});
