import React from 'react';
import { cn } from '@aiostreams/ui/core/styling';
import { WerkLoadingIndicator } from '@aiostreams/ui/m3e';

/**
 * The single, canonical full-screen loading state for the whole app
 * (configure, dashboard, route guards). Uses Werk-branded Signal Orange
 * M3 Expressive LoadingIndicator on Warm Carbon / Archival Paper canvas.
 */
export function LoadingOverlayWithLogo({ title }: { title?: string }) {
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-[var(--mtrl-sys-color-background)]">
      <div
        className={cn(
          'flex flex-col items-center gap-5 transition-opacity duration-200 ease-out',
          'opacity-100'
        )}
      >
        <WerkLoadingIndicator
          contained
          size={48}
          ariaLabel={title || 'Loading'}
        />
        {title && (
          <p className="font-[var(--mtrl-ref-typeface-brand)] text-xl font-bold tracking-[-0.018em] text-[var(--mtrl-sys-color-on-surface)]">
            {title}
          </p>
        )}
      </div>
    </div>
  );
}
