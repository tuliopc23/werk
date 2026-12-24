import { cn } from '@aiostreams/ui/core/styling';
import React from 'react';

type SettingsCardProps = {
  title?: string;
  description?: React.ReactNode;
  children: React.ReactNode;
  action?: React.ReactNode;
  id?: string;
  danger?: boolean;
};

/** The heading of the group a section is in, which the section then doesn't repeat. */
export const SectionGroup = React.createContext<string | null>(null);

export function SettingsCard({
  title,
  description,
  children,
  action,
  id,
  danger,
}: SettingsCardProps) {
  if (title === React.useContext(SectionGroup)) title = undefined;
  return (
    <section
      id={id}
      data-settings-card
      className="werk-density-compact scroll-mt-24 space-y-2.5"
    >
      {(title || description || action) && (
        <div className="flex flex-wrap items-end justify-between gap-x-4 gap-y-2 px-1">
          <div className="min-w-0 flex-[1_1_16rem]">
            {title && (
              <h3
                className={cn(
                  'font-[var(--mtrl-ref-typeface-brand)] text-base font-bold tracking-[-0.015em]',
                  danger
                    ? 'text-[var(--mtrl-sys-color-error)]'
                    : 'text-[var(--mtrl-sys-color-on-surface)]'
                )}
              >
                {title}
              </h3>
            )}
            {description && (
              <div className="mt-0.5 text-xs text-[var(--mtrl-sys-color-on-surface-variant)]">
                {description}
              </div>
            )}
          </div>
          {action && <div className="shrink-0">{action}</div>}
        </div>
      )}
      <div
        className={cn(
          'space-y-3 rounded-[20px] p-4 transition-colors',
          danger
            ? 'bg-[var(--mtrl-sys-color-error-container)] text-[var(--mtrl-sys-color-on-error-container)]'
            : 'bg-[var(--mtrl-sys-color-surface-container-low)] text-[var(--mtrl-sys-color-on-surface)]'
        )}
      >
        {children}
      </div>
    </section>
  );
}

/** Edge-to-edge rows in a section. */
export function SettingsRows({ children }: { children: React.ReactNode }) {
  return (
    <div className="-m-4 divide-y divide-[var(--mtrl-sys-color-outline-variant)]">
      {children}
    </div>
  );
}

export function SettingsPageHeader({
  title,
  description,
  icon: Icon,
}: {
  title: string;
  description: string;
  icon: React.ElementType;
}) {
  return (
    <div className="flex items-center gap-3.5">
      <div className="flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl bg-[var(--mtrl-sys-color-primary-container)] text-[var(--mtrl-sys-color-on-primary-container)]">
        <Icon className="text-2xl text-[var(--mtrl-sys-color-primary)]" />
      </div>
      <div>
        <h3 className="font-[var(--mtrl-ref-typeface-brand)] text-xl font-bold tracking-[-0.018em] text-[var(--mtrl-sys-color-on-surface)]">
          {title}
        </h3>
        <p className="text-sm text-[var(--mtrl-sys-color-on-surface-variant)]">
          {description}
        </p>
      </div>
    </div>
  );
}
