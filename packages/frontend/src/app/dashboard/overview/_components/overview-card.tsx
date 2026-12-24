import { createWerkIcon } from '@aiostreams/ui/icons';
import React from 'react';
import { Link } from '@tanstack/react-router';
import { Card } from '@aiostreams/ui/card';
import { cn } from '@aiostreams/ui/core/styling';

const BiChevronRight = createWerkIcon('chevron_right');

/** An overview widget; with `to`, the whole card links to its full view. */
export function OverviewCard({
  to,
  icon: Icon,
  title,
  aside,
  className,
  children,
}: {
  to?: string;
  icon: React.ElementType;
  title: string;
  /** Live summary shown at the right of the header, before the chevron. */
  aside?: React.ReactNode;
  className?: string;
  children: React.ReactNode;
}) {
  const card = (
    <Card
      className={cn(
        'flex h-full min-w-0 flex-col gap-3 rounded-[20px] border-0 bg-[var(--mtrl-sys-color-surface-container-low)] p-4 text-[var(--mtrl-sys-color-on-surface)] transition-[background-color,border-radius,transform] duration-200',
        to &&
          'group-hover:bg-[var(--mtrl-sys-color-surface-container-high)] group-active:rounded-[12px] group-active:scale-[0.99]',
        className
      )}
    >
      <div className="flex items-center gap-2.5">
        <Icon
          className={cn(
            'shrink-0 text-[var(--mtrl-sys-color-on-surface-variant)]',
            to &&
              'transition-colors group-hover:text-[var(--mtrl-sys-color-primary)]'
          )}
        />
        <h3 className="truncate font-[var(--mtrl-ref-typeface-brand)] text-sm font-bold tracking-[-0.012em]">
          {title}
        </h3>
        <div className="ml-auto flex shrink-0 items-center gap-1.5 text-xs tabular-nums text-[var(--mtrl-sys-color-on-surface-variant)]">
          {aside}
          {to && (
            <BiChevronRight className="text-base transition-transform group-hover:translate-x-0.5" />
          )}
        </div>
      </div>
      {children}
    </Card>
  );

  if (!to) return card;
  return (
    <Link
      to={to}
      className="group block min-w-0 rounded-[20px] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--mtrl-sys-color-primary)]"
    >
      {card}
    </Link>
  );
}

/**
 * One reading. `ratio` only colours the figure once it is worth noticing; the
 * value itself carries the detail, so there is no track to read against.
 */
export function Reading({
  label,
  value,
  hint,
  ratio,
}: {
  label: string;
  value: React.ReactNode;
  hint?: React.ReactNode;
  ratio?: number;
}) {
  return (
    <div className="min-w-0 space-y-1">
      <div className="text-xs font-medium text-[var(--mtrl-sys-color-on-surface-variant)]">
        {label}
      </div>
      <div
        className={cn(
          'truncate text-lg font-bold tracking-[-0.015em] tabular-nums',
          ratio != null && ratio >= 0.95 && 'text-[var(--mtrl-sys-color-error)]',
          ratio != null &&
            ratio >= 0.85 &&
            ratio < 0.95 &&
            'text-[var(--mtrl-sys-color-tertiary)]'
        )}
      >
        {value}
      </div>
      {hint && <div className="truncate text-xs text-[--muted]">{hint}</div>}
    </div>
  );
}

/** Shared empty/error line so the three cards read the same when quiet. */
export function CardNote({ children }: { children: React.ReactNode }) {
  return <p className="text-xs italic text-[--muted]">{children}</p>;
}
