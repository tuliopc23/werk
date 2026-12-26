import React from 'react';
import { t } from '@lingui/core/macro';
import type { SidebarItem } from '@aiostreams/ui/shared/sidebar';
import { cn } from '@aiostreams/ui/core/styling';
import { BrandLogo } from '@/components/brand-logo';
import { GlassSurface } from '@/components/shell/glass-surface';
import { dateFormat } from '@/lib/format';
import { ENTER_CURRENT, NavEntry } from './common';
import { YouIcon } from './account';

function useSidebarClock() {
  const read = () =>
    dateFormat({ hour: '2-digit', minute: '2-digit' }).format(new Date());
  const [time, setTime] = React.useState(read);
  React.useEffect(() => {
    const id = setInterval(() => setTime(read()), 15_000);
    return () => clearInterval(id);
  }, []);
  return time;
}

/**
 * Apple TV-style morphing rounded floating sidebar (used on TVs and macOS/desktop
 * when Rail is set to Floating). Smoothly expands on D-pad focus or mouse hover
 * to reveal the profile header, live clock, and full-width pill nav labels.
 */
export function TvRail({
  items,
  you,
  open,
  floating = false,
}: {
  items: SidebarItem[];
  /** The avatar, which opens settings. */
  you: SidebarItem;
  /** Always shows the names. */
  open: boolean;
  floating?: boolean;
}) {
  const clock = useSidebarClock();
  const label =
    open || !floating
      ? undefined
      : 'opacity-0 transition-opacity duration-200 group-focus-within/rail:opacity-100 group-hover/rail:opacity-100';
  // Shut, the clear panel is clipped to its icons; its buttons keep pointer events and the icons' width, which focus moves need.
  const reach =
    !open &&
    !floating &&
    'pointer-events-auto w-14 group-focus-within/rail:w-full';
  // Centres the icon in the docked rail's shut width.
  const pad = !floating && 'px-4';
  const entry = (item: SidebarItem) => {
    const Icon = item.iconType;
    return (
      <NavEntry
        key={item.id}
        item={item}
        icon={Icon && <Icon />}
        onClick={item.onClick}
        labelClassName={label}
        className={cn('w-full', reach, pad)}
      />
    );
  };
  const accountName = you.name.replace(/,.*$/, '') || t`You`;
  const account = (
    <NavEntry
      aria-label={you.name}
      item={{
        id: 'account',
        name: floating ? accountName : t`You`,
        isCurrent: you.isCurrent,
      }}
      icon={<YouIcon />}
      onClick={you.onClick}
      labelClassName={label}
      className={cn('w-full', reach, pad)}
    />
  );
  const divider = (
    <div className="mx-3 my-1 h-px flex-none bg-[var(--mtrl-sys-color-outline-variant)]" />
  );
  const shade = !open && (
    <div className="pointer-events-none fixed inset-y-0 start-0 -z-10 w-[30rem] bg-gradient-to-r from-black/75 via-black/40 to-transparent opacity-0 transition-opacity duration-200 will-change-[opacity] group-focus-within/rail:opacity-100 group-hover/rail:opacity-100 rtl:bg-gradient-to-l" />
  );
  if (floating) {
    return (
      <nav
        data-ui="tv-rail"
        data-shape="floating"
        data-nav-enter={ENTER_CURRENT}
        data-nav-back="start"
        // Open, it covers the page's first column.
        data-nav-exit="end"
        className="group/rail fixed inset-y-0 start-0 z-50 flex items-center ps-6"
      >
        {shade}
        <GlassSurface
          className={cn(
            'flex flex-col gap-1.5 overflow-hidden rounded-[2rem] border border-[var(--mtrl-sys-color-outline-variant)] p-2 transition-[width,height] duration-300 ease-out [[data-perf=lite]_&]:transition-none',
            open
              ? 'h-[calc(100vh-3.5rem)] w-[17.5rem]'
              : 'w-[4.25rem] group-focus-within/rail:h-[calc(100vh-3.5rem)] group-focus-within/rail:w-[17.5rem] group-hover/rail:h-[calc(100vh-3.5rem)] group-hover/rail:w-[17.5rem]'
          )}
        >
          <div className="flex items-center justify-between gap-2">
            <div className="min-w-0 flex-1">{account}</div>
            <span
              className={cn(
                'pe-3 font-[var(--werk-font-numeric)] text-xs tabular-nums text-[var(--mtrl-sys-color-on-surface-variant)]',
                open
                  ? 'block'
                  : 'hidden group-focus-within/rail:block group-hover/rail:block'
              )}
            >
              {clock}
            </span>
          </div>
          {divider}
          <div className="flex flex-col gap-1">{items.map(entry)}</div>
        </GlassSurface>
      </nav>
    );
  }
  const logo = (
    <BrandLogo className="mx-4 mb-6 h-8 w-6 flex-none object-contain" />
  );
  const glyph = (
    item: Pick<SidebarItem, 'id' | 'isCurrent'>,
    icon: React.ReactNode
  ) => (
    <span
      key={item.id}
      className={cn(
        'flex h-12 flex-none items-center rounded-full px-4',
        item.isCurrent ? 'bg-white/10 text-white' : 'text-gray-400'
      )}
    >
      <span className="flex w-6 justify-center text-2xl">{icon}</span>
    </span>
  );
  return (
    <nav
      data-ui="tv-rail"
      data-nav-enter={ENTER_CURRENT}
      data-nav-back="start"
      // Open, it covers the page beside it, which can leave nothing in line.
      data-nav-exit="end"
      className={cn(
        'group/rail absolute inset-y-0 start-0',
        open
          ? 'w-full'
          : 'pointer-events-none w-64 focus-within:pointer-events-auto'
      )}
    >
      {shade}
      {!open && (
        // The open panel fades in over these, as a changing width lays the page out every frame.
        <div
          aria-hidden
          className="pointer-events-none absolute inset-y-0 start-0 flex w-20 flex-col gap-1 px-3 py-8 transition-opacity duration-200 will-change-[opacity] group-focus-within/rail:opacity-0"
        >
          {logo}
          {glyph({ id: 'account', isCurrent: you.isCurrent }, <YouIcon />)}
          {divider}
          {items.map((item) => glyph(item, item.iconType && <item.iconType />))}
        </div>
      )}
      <div
        className={cn(
          'flex h-full flex-col gap-1 px-3 py-8',
          !open &&
            'opacity-0 transition-opacity duration-200 will-change-[opacity] [clip-path:inset(0_calc(100%-5rem)_0_0)] group-focus-within/rail:opacity-100 group-focus-within/rail:[clip-path:none]'
        )}
      >
        {logo}
        {account}
        {divider}
        {items.map(entry)}
      </div>
    </nav>
  );
}
