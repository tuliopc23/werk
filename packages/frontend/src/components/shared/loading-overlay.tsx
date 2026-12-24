import React from 'react';
import { cn } from '@aiostreams/ui/core/styling';
import { Spinner } from '@aiostreams/ui/loading-spinner';

/**
 * Full-screen Werk branded loading state: Werk's 3×3 Braun dot-matrix
 * waking on a diagonal spring wave inside an M3 Expressive tonal vessel.
 */
export function LoadingOverlayWithLogo({ title }: { title?: string }) {
  return (
    <div
      role="status"
      aria-live="polite"
      className="fixed inset-0 z-50 flex items-center justify-center bg-[var(--mtrl-sys-color-background)]"
    >
      <div
        className={cn(
          'flex flex-col items-center gap-5 transition-opacity duration-200 ease-out',
          'opacity-100'
        )}
      >
        <Spinner contained size={60} />
        {title && (
          <p className="font-[var(--mtrl-ref-typeface-brand)] text-xl font-bold tracking-[-0.02em] text-[var(--mtrl-sys-color-on-surface)]">
            {title}
          </p>
        )}
      </div>
    </div>
  );
}
