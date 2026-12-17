import React from 'react';
import { Trans } from '@lingui/react/macro';
import { PiArrowClockwiseBold } from 'react-icons/pi';
import { WerkMark } from '@aiostreams/ui/shared/werk-mark';

export interface EmptyAction {
  label: React.ReactNode;
  onClick: () => void;
  icon?: React.ReactNode;
}

/**
 * The one empty page: the mark, what is missing and, where something can be
 * done about it, the button that does it. A failed load always offers Retry.
 */
export function EmptyState({
  title,
  children,
  action,
  retry,
  className,
}: {
  title?: React.ReactNode;
  children?: React.ReactNode;
  action?: EmptyAction;
  /** Set when the page failed to load, not when it has nothing. */
  retry?: () => void;
  className?: string;
}) {
  return (
    <div
      data-ui="empty-state"
      data-failed={retry ? true : undefined}
      className={className}
    >
      <WerkMark />
      {title && <h2 data-ui="empty-state-title">{title}</h2>}
      {children && <p className="text-[--muted]">{children}</p>}
      {(action || retry) && (
        <div data-ui="empty-state-actions" data-nav-row>
          {retry && (
            <button type="button" data-ui="empty-state-action" onClick={retry}>
              <PiArrowClockwiseBold aria-hidden />
              <Trans>Retry</Trans>
            </button>
          )}
          {action && (
            <button
              type="button"
              data-ui="empty-state-action"
              data-quiet={retry ? true : undefined}
              onClick={action.onClick}
            >
              {action.icon}
              {action.label}
            </button>
          )}
        </div>
      )}
    </div>
  );
}
