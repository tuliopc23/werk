import React from 'react';
import { cn } from '@aiostreams/ui/core/styling';

export interface GlowCardProps {
  className?: string;
  children: React.ReactNode;
  /** @deprecated Preserved for API compatibility; M3E uses tonal containment. */
  glowSize?: string;
  /** @deprecated Preserved for API compatibility; M3E uses tonal containment. */
  glowOpacity?: number;
  /** @deprecated Preserved for API compatibility. */
  transitionDuration?: string;
}

/**
 * Clean M3 Expressive tonal surface card (replaces legacy purple radial glow card).
 */
export function GlowCard({ className, children }: GlowCardProps) {
  return (
    <div
      className={cn(
        'relative overflow-hidden rounded-[20px] bg-[var(--mtrl-sys-color-surface-container-low)] text-[var(--mtrl-sys-color-on-surface)] transition-colors duration-150 hover:bg-[var(--mtrl-sys-color-surface-container-high)]',
        className
      )}
    >
      {children}
    </div>
  );
}
