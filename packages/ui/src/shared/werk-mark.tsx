import React from 'react';
import { cn } from '../core/styling';

const GRID = [18, 50, 82];

/** Werk's symbol: a three-by-three matrix with one lit signal dot. Quiet by default; it takes its colour from the text. */
export const WerkMark: React.FC<{ className?: string }> = ({ className }) => (
  <svg
    data-ui="werk-mark"
    aria-hidden="true"
    viewBox="0 0 100 100"
    className={cn('size-16 flex-none', className)}
  >
    {GRID.flatMap((y) =>
      GRID.map((x) => {
        const signal = x === 82 && y === 18;
        return (
          <circle
            key={`${x}-${y}`}
            data-signal={signal ? 'true' : undefined}
            cx={x}
            cy={y}
            r="9"
            fill={signal ? 'var(--werk-signal, #e64415)' : 'currentColor'}
            opacity={signal ? 1 : 0.38}
          />
        );
      })
    )}
  </svg>
);
