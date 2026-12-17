import { cva } from 'class-variance-authority';
import React from 'react';
import { uiText } from '../core/text';
import { cn, ComponentAnatomy, defineStyleAnatomy } from '../core/styling';

/* -------------------------------------------------------------------------------------------------
 * Anatomy
 * -----------------------------------------------------------------------------------------------*/

export const LoadingSpinnerAnatomy = defineStyleAnatomy({
  container: cva([
    'UI-LoadingSpinner__container',
    'flex flex-col w-full items-center h-24 justify-center',
  ]),
  icon: cva([
    'UI-LoadingSpinner__icon',
    'inline w-10 h-10 me-2',
    'text-gray-500',
  ]),
  title: cva([
    'UI-LoadingSpinner__title',
    'text-base font-medium text-[--foreground] py-2',
  ]),
});

/* -------------------------------------------------------------------------------------------------
 * LoadingSpinner
 * -----------------------------------------------------------------------------------------------*/

export type LoadingSpinnerProps = React.ComponentPropsWithRef<'div'> &
  ComponentAnatomy<typeof LoadingSpinnerAnatomy> & {
    spinner?: React.ReactNode;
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
    ...rest
  } = props;

  return (
    <div
      role="status"
      aria-live="polite"
      className={cn(LoadingSpinnerAnatomy.container(), containerClass)}
      {...rest}
      ref={ref}
    >
      {spinner ? spinner : <Spinner className={iconClass} />}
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
 * Spinner
 * -----------------------------------------------------------------------------------------------*/

interface SpinnerProps extends React.ComponentPropsWithRef<'svg'> {
  children?: React.ReactNode;
}

export const Spinner = React.forwardRef<SVGSVGElement, SpinnerProps>(
  (props, ref) => {
    const { children, className, ...rest } = props;

    return (
      <svg
        aria-hidden="true"
        className={cn(LoadingSpinnerAnatomy.icon(), className)}
        viewBox="0 0 100 100"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        ref={ref}
        {...rest}
      >
        <circle
          style={{ animationDelay: `${0 * 120}ms` }}
          cx="18"
          cy="18"
          r="9"
          fill="currentColor"
        />
        <circle
          style={{ animationDelay: `${1 * 120}ms` }}
          cx="50"
          cy="18"
          r="9"
          fill="currentColor"
        />
        <circle
          data-signal="true"
          style={{ animationDelay: `${2 * 120}ms` }}
          cx="82"
          cy="18"
          r="9"
          fill="currentColor"
        />
        <circle
          style={{ animationDelay: `${1 * 120}ms` }}
          cx="18"
          cy="50"
          r="9"
          fill="currentColor"
        />
        <circle
          style={{ animationDelay: `${2 * 120}ms` }}
          cx="50"
          cy="50"
          r="9"
          fill="currentColor"
        />
        <circle
          style={{ animationDelay: `${3 * 120}ms` }}
          cx="82"
          cy="50"
          r="9"
          fill="currentColor"
        />
        <circle
          style={{ animationDelay: `${2 * 120}ms` }}
          cx="18"
          cy="82"
          r="9"
          fill="currentColor"
        />
        <circle
          style={{ animationDelay: `${3 * 120}ms` }}
          cx="50"
          cy="82"
          r="9"
          fill="currentColor"
        />
        <circle
          style={{ animationDelay: `${4 * 120}ms` }}
          cx="82"
          cy="82"
          r="9"
          fill="currentColor"
        />
      </svg>
    );
  }
);
