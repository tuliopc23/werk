import React from 'react';
import { t } from '@lingui/core/macro';
import { cn } from '@aiostreams/ui/core/styling';

/**
 * The one filter bar every browsing page uses: what narrows the list at the
 * start (kind, state, genre, group), and what orders or switches it at the
 * end (catalog, sort, view). It wraps on wide screens and scrolls sideways
 * on narrow ones, so no control is ever hidden.
 */
export function FilterBar({
  children,
  end,
  name,
  className,
}: {
  children?: React.ReactNode;
  end?: React.ReactNode;
  /** Tells bars apart for custom CSS. */
  name?: string;
  className?: string;
}) {
  if (!hasContent(children) && !hasContent(end)) return null;
  return (
    <div
      data-ui="filter-bar"
      data-name={name}
      role="toolbar"
      aria-label={t`Filters`}
      className={cn(className)}
    >
      {hasContent(children) && <div data-ui="filter-bar-main">{children}</div>}
      {hasContent(end) && <div data-ui="filter-bar-end">{end}</div>}
    </div>
  );
}

function hasContent(node: React.ReactNode): boolean {
  return React.Children.toArray(node).some(
    (child) =>
      !!child &&
      (!React.isValidElement(child) ||
        child.type !== React.Fragment ||
        hasContent((child.props as { children?: React.ReactNode }).children))
  );
}
