import React from 'react';
import { Trans } from '@lingui/react/macro';
import { werkIconSvg } from '@aiostreams/ui/icons';
import { Button as M3Button } from '@aiostreams/ui/m3e';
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
      {children && (
        <p className="text-[var(--mtrl-sys-color-on-surface-variant)]">
          {children}
        </p>
      )}
      {(action || retry) && (
        <div data-ui="empty-state-actions" data-nav-row>
          {retry && (
            <M3Button
              variant="filled"
              icon={werkIconSvg('refresh', { size: 18 })}
              onClick={retry}
            >
              <Trans>Retry</Trans>
            </M3Button>
          )}
          {action && (
            <M3Button
              variant={retry ? 'tonal' : 'filled'}
              onClick={action.onClick}
            >
              {action.icon}
              {action.label}
            </M3Button>
          )}
        </div>
      )}
    </div>
  );
}
