import * as React from 'react';
import { WERK_ICON_PATHS, type WerkIconName } from './registry';

export type { WerkIconName } from './registry';
export { WERK_ICON_PATHS } from './registry';

export interface WerkIconSvgOptions {
  filled?: boolean;
  size?: number;
}

/**
 * Returns a clean, self-hosted Material Symbols Rounded (weight 500) SVG string
 * for `md3.io` Shadow DOM `icon`, `selectedIcon`, `leadingIcon`, and `trailingIcon` props.
 */
export function werkIconSvg(
  name: WerkIconName,
  options: WerkIconSvgOptions = {}
): string {
  const { filled = false, size = 24 } = options;
  const entry = WERK_ICON_PATHS[name] ?? WERK_ICON_PATHS.help;
  const d = filled && entry[1] ? entry[1] : entry[0];
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 -960 960 960" width="${size}" height="${size}" fill="currentColor" aria-hidden="true"><path d="${d}"/></svg>`;
}

export interface WerkIconProps
  extends Omit<React.SVGProps<SVGSVGElement>, 'name'> {
  name: WerkIconName;
  filled?: boolean;
  size?: number | string;
}

/**
 * Light-DOM React component rendering the exact same Material Symbols Rounded (weight 500)
 * SVG path as `werkIconSvg()`.
 */
export const WerkIcon = React.forwardRef<SVGSVGElement, WerkIconProps>(
  ({ name, filled = false, size = '1em', className, ...props }, ref) => {
    const entry = WERK_ICON_PATHS[name] ?? WERK_ICON_PATHS.help;
    const d = filled && entry[1] ? entry[1] : entry[0];
    return (
      <svg
        ref={ref}
        xmlns="http://www.w3.org/2000/svg"
        viewBox="0 -960 960 960"
        width={size}
        height={size}
        fill="currentColor"
        aria-hidden="true"
        className={className}
        {...props}
      >
        <path d={d} />
      </svg>
    );
  }
);

WerkIcon.displayName = 'WerkIcon';

/**
 * Factory for places expecting a React icon component type (`React.ComponentType<{ className?: string }>`).
 */
export function createWerkIcon(
  name: WerkIconName,
  defaultFilled = false
): (props: Omit<WerkIconProps, 'name'>) => React.JSX.Element {
  const BoundIcon = ({
    filled = defaultFilled,
    ...props
  }: Omit<WerkIconProps, 'name'>): React.JSX.Element => (
    <WerkIcon name={name} filled={filled} {...props} />
  );
  BoundIcon.displayName = `WerkIcon(${name})`;
  return BoundIcon;
}
