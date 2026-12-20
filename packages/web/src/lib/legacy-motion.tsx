import React from 'react';

/**
 * Legacy builds only (`motion/react` is aliased here in rsbuild.config.ts):
 * every `motion.*` element is its plain element, entrances/exits do not run,
 * and reduced motion is reported. The real library is most of what a 2020 TV
 * spends its boot parsing, and its springs are the first thing its GPU drops.
 */

/** Props the real library consumes that a plain element must never receive. */
const MOTION_PROPS = new Set([
  'initial',
  'animate',
  'exit',
  'transition',
  'variants',
  'layout',
  'layoutId',
  'layoutRoot',
  'whileHover',
  'whileTap',
  'whileFocus',
  'whileInView',
  'whileDrag',
  'onAnimationStart',
  'onAnimationComplete',
  'onHoverStart',
  'onHoverEnd',
  'onTap',
  'onTapStart',
  'onTapCancel',
  'onDrag',
  'onDragStart',
  'onDragEnd',
  'drag',
  'dragControls',
  'dragListener',
  'dragConstraints',
  'dragElastic',
  'dragMomentum',
  'dragTransition',
  'viewport',
  'velocity',
  'custom',
  'inherit',
  'transformTemplate',
  'onLayoutAnimationStart',
  'onLayoutAnimationComplete',
  'onViewportEnter',
  'onViewportLeave',
  'onPointerHOver',
]);

type AnyProps = Record<string, unknown> & { children?: React.ReactNode };

const cache = new Map<string, React.ComponentType<AnyProps>>();

function plain(tag: string): React.ComponentType<AnyProps> {
  const found = cache.get(tag);
  if (found) return found;
  const component = React.forwardRef<unknown, AnyProps>((props, ref) => {
    const dom: AnyProps = {};
    for (const key of Object.keys(props)) {
      if (key === 'children' || MOTION_PROPS.has(key)) continue;
      dom[key] = props[key];
    }
    // Motion values can hide in `style` (x/y/scale); a plain element would
    // stringify them into the style. Drop non-plain entries.
    if (dom.style && typeof dom.style === 'object') {
      const style: AnyProps = {};
      for (const [key, value] of Object.entries(
        dom.style as Record<string, unknown>
      )) {
        if (
          typeof value === 'string' ||
          typeof value === 'number' ||
          value === undefined
        )
          style[key] = value;
      }
      dom.style = style;
    }
    return React.createElement(
      tag,
      { ...dom, ref } as never,
      props.children as never
    );
  });
  component.displayName = tag;
  cache.set(tag, component as React.ComponentType<AnyProps>);
  return component as React.ComponentType<AnyProps>;
}

/** `motion.div` and kin, as plain elements. */
export const motion: Record<string, React.ComponentType<AnyProps>> =
  new Proxy(
    {},
    {
      get: (_target, tag: string) => plain(tag),
    }
  );

/** Children in, children out: exits are instant on a legacy TV. */
export function AnimatePresence({
  children,
}: {
  children?: React.ReactNode;
}) {
  return <>{children}</>;
}

export function MotionConfig({ children }: { children?: React.ReactNode }) {
  return <>{children}</>;
}

export function LayoutGroup({ children }: { children?: React.ReactNode }) {
  return <>{children}</>;
}

/** Legacy TVs get no motion, by way of the same answer reduced motion gives. */
export function useReducedMotion(): boolean {
  return true;
}

/** The shake on a rejected sign-in, as a resolved no-op. */
export function useAnimate<T extends HTMLElement = HTMLElement>() {
  const ref = React.useRef<T>(null);
  const animate = React.useCallback(
    () =>
      Promise.resolve({
        then: (
          resolve: (value: unknown) => void,
          reject?: (reason: unknown) => void
        ) => Promise.resolve().then(resolve, reject),
      }),
    []
  );
  return [ref, animate] as const;
}
