import { cva } from 'class-variance-authority';
import React from 'react';
import { uiText } from '../core/text';
import { cn, ComponentAnatomy, defineStyleAnatomy } from '../core/styling';
import { WerkLoadingIndicator } from '../m3e';

/* -------------------------------------------------------------------------------------------------
 * Anatomy
 * -----------------------------------------------------------------------------------------------*/

export const LoadingSpinnerAnatomy = defineStyleAnatomy({
  container: cva([
    'UI-LoadingSpinner__container',
    'flex flex-col w-full items-center h-24 justify-center gap-2',
  ]),
  icon: cva(['UI-LoadingSpinner__icon', 'inline-flex items-center justify-center']),
  title: cva([
    'UI-LoadingSpinner__title',
    'text-base font-medium text-[var(--mtrl-sys-color-on-surface)] py-1',
  ]),
});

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
    size = 44,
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
        <WerkLoadingIndicator
          contained={contained}
          size={size}
          ariaLabel={typeof title === 'string' ? title : uiText.loading}
          className={iconClass}
        />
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
 * Spinner (inline / compact Werk-branded M3 Expressive LoadingIndicator)
 * -----------------------------------------------------------------------------------------------*/

interface SpinnerProps extends React.HTMLAttributes<HTMLSpanElement> {
  size?: number;
  contained?: boolean;
  children?: React.ReactNode;
}

export const Spinner = React.forwardRef<HTMLSpanElement, SpinnerProps>(
  (props, ref) => {
    const { className, size = 32, contained = true, children: _children, ...rest } = props;

    return (
      <span
        ref={ref}
        aria-hidden="true"
        className={cn(LoadingSpinnerAnatomy.icon(), className)}
        {...rest}
      >
        <WerkLoadingIndicator
          contained={contained}
          size={size}
          ariaLabel={uiText.loading}
        />
      </span>
    );
  }
);

Spinner.displayName = 'Spinner';
