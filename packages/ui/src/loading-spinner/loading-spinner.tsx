import { cva } from 'class-variance-authority';
import React from 'react';
import { uiText } from '../core/text';
import { cn, ComponentAnatomy, defineStyleAnatomy } from '../core/styling';
import './werk-loader.css';

const COORDS = [18, 50, 82] as const;

/* -------------------------------------------------------------------------------------------------
 * Anatomy
 * -----------------------------------------------------------------------------------------------*/

export const LoadingSpinnerAnatomy = defineStyleAnatomy({
  container: cva([
    'UI-LoadingSpinner__container',
    'flex flex-col w-full items-center h-28 justify-center gap-3',
  ]),
  icon: cva([
    'UI-LoadingSpinner__icon',
    'inline-flex items-center justify-center',
  ]),
  title: cva([
    'UI-LoadingSpinner__title',
    'font-[var(--mtrl-ref-typeface-plain)] text-sm font-medium tracking-[-0.005em] text-[var(--mtrl-sys-color-on-surface-variant)]',
  ]),
});

/* -------------------------------------------------------------------------------------------------
 * WerkDotMatrixSvg — Core 3×3 Braun/Rams diagonal wave mark
 * -----------------------------------------------------------------------------------------------*/

interface WerkDotMatrixSvgProps {
  size: number;
  className?: string;
}

function WerkDotMatrixSvg({ size, className }: WerkDotMatrixSvgProps) {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 100 100"
      width={size}
      height={size}
      className={cn('werk-loader-svg', className)}
    >
      {COORDS.flatMap((cy, row) =>
        COORDS.map((cx, col) => {
          const isSignal = row === 0 && col === 2;
          // Diagonal wave from bottom-left (row=2, col=0 -> 0ms) up to top-right signal dot
          const diag = 2 - row + col;
          return (
            <circle
              key={`${row}-${col}`}
              className="werk-dot"
              data-signal={isSignal ? 'true' : undefined}
              cx={cx}
              cy={cy}
              r={isSignal ? 9.6 : 8.6}
              style={{ animationDelay: `${diag * 95}ms` }}
            />
          );
        })
      )}
    </svg>
  );
}

/* -------------------------------------------------------------------------------------------------
 * LoadingSpinner
 * -----------------------------------------------------------------------------------------------*/

export type LoadingSpinnerProps = React.ComponentPropsWithRef<'div'> &
  ComponentAnatomy<typeof LoadingSpinnerAnatomy> & {
    spinner?: React.ReactNode;
    size?: number;
    contained?: boolean;
  };

export const LoadingSpinner = React.forwardRef<
  HTMLDivElement,
  LoadingSpinnerProps
>((props, ref) => {
  const {
    children,
    className,
    containerClass,
    iconClass,
    spinner,
    title,
    size = 48,
    contained = true,
    ...rest
  } = props;

  return (
    <div
      role="status"
      aria-live="polite"
      className={cn(LoadingSpinnerAnatomy.container(), containerClass, className)}
      {...rest}
      ref={ref}
    >
      {spinner ? (
        spinner
      ) : (
        <Spinner size={size} contained={contained} className={iconClass} />
      )}
      {title ? (
        <p className={LoadingSpinnerAnatomy.title()}>{title}</p>
      ) : (
        <span className="sr-only">{uiText.loading}</span>
      )}
    </div>
  );
});

LoadingSpinner.displayName = 'LoadingSpinner';

/* -------------------------------------------------------------------------------------------------
 * Spinner (Werk × M3 Expressive Branded 3×3 Dot-Matrix Loader)
 * -----------------------------------------------------------------------------------------------*/

export interface SpinnerProps extends React.HTMLAttributes<HTMLSpanElement> {
  size?: number;
  contained?: boolean;
  children?: React.ReactNode;
}

export const Spinner = React.forwardRef<HTMLSpanElement, SpinnerProps>(
  (props, ref) => {
    const {
      className,
      size = 36,
      contained = true,
      children: _children,
      style,
      ...rest
    } = props;

    const svgSize = contained ? Math.round(size * 0.56) : size;

    return (
      <span
        ref={ref}
        aria-hidden="true"
        className={cn(
          LoadingSpinnerAnatomy.icon(),
          contained && 'werk-loader-vessel',
          className
        )}
        style={{
          width: `${size}px`,
          height: `${size}px`,
          ...style,
        }}
        {...rest}
      >
        <WerkDotMatrixSvg size={svgSize} />
      </span>
    );
  }
);

Spinner.displayName = 'Spinner';
