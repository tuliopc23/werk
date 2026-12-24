import * as React from 'react';
import {
  AppBar,
  Badge,
  BottomSheet,
  Button,
  ButtonGroup,
  ButtonGroupItem,
  Card,
  Chip,
  Chips,
  Dialog,
  Divider,
  IconButton,
  List,
  ListItem,
  LoadingIndicator,
  Menu,
  MenuItem,
  NavigationBar,
  NavigationBarItem,
  NavigationDrawer,
  NavigationDrawerItem,
  NavigationRail,
  NavigationRailItem,
  Progress,
  SideSheet,
  Snackbar,
  SplitButton,
  Tab,
  Tabs,
  Toolbar,
  Tooltip,
} from 'material/react';
import { werkIconSvg, type WerkIconName } from '../icons';

export {
  AppBar,
  Badge,
  BottomSheet,
  Button,
  ButtonGroup,
  ButtonGroupItem,
  Card,
  Chip,
  Chips,
  Dialog,
  Divider,
  IconButton,
  List,
  ListItem,
  LoadingIndicator,
  Menu,
  MenuItem,
  NavigationBar,
  NavigationBarItem,
  NavigationDrawer,
  NavigationDrawerItem,
  NavigationRail,
  NavigationRailItem,
  Progress,
  SideSheet,
  Snackbar,
  SplitButton,
  Tab,
  Tabs,
  Toolbar,
  Tooltip,
};

export interface WerkLoadingIndicatorProps {
  /** Contained puts the morphing Signal Orange shape inside a primary-container circle. */
  contained?: boolean;
  size?: number;
  ariaLabel?: string;
  className?: string;
  style?: React.CSSProperties;
}

/**
 * Werk-branded M3 Expressive 7-shape morphing loader.
 * Inherits --mtrl-sys-color-primary (#e64415 dark / #c8370f light) on
 * --mtrl-sys-color-primary-container (#3a190e dark / #ffe4d6 light).
 */
export function WerkLoadingIndicator({
  contained = true,
  size = 48,
  ariaLabel = 'Loading',
  className,
  style,
}: WerkLoadingIndicatorProps) {
  return (
    <LoadingIndicator
      contained={contained}
      ariaLabel={ariaLabel}
      className={className}
      style={
        {
          width: `${size}px`,
          height: `${size}px`,
          ...style,
        } as React.CSSProperties
      }
    />
  );
}

export interface WerkProgressProps {
  value?: number;
  buffer?: number;
  indeterminate?: boolean;
  variant?: 'linear' | 'circular';
  shape?: 'flat' | 'wavy';
  ariaLabel?: string;
  className?: string;
  style?: React.CSSProperties;
}

/**
 * Werk-branded M3 Expressive Progress indicator (wavy linear or circular)
 * styled strictly in Signal Orange (--mtrl-sys-color-primary).
 */
export function WerkProgress({
  value,
  buffer,
  indeterminate,
  variant = 'linear',
  shape = 'wavy',
  ariaLabel = 'Loading progress',
  className,
  style,
}: WerkProgressProps) {
  return (
    <Progress
      value={value}
      buffer={buffer}
      indeterminate={indeterminate}
      variant={variant}
      shape={shape}
      ariaLabel={ariaLabel}
      className={className}
      style={style}
    />
  );
}

export interface WerkSplitActionItem {
  value: string;
  label: string;
  icon?: WerkIconName;
  onSelect?: () => void;
}

export interface WerkSplitButtonProps {
  label: string;
  icon?: WerkIconName;
  iconFilled?: boolean;
  variant?: 'filled' | 'tonal' | 'outlined' | 'elevated';
  trailingLabel?: string;
  items: WerkSplitActionItem[];
  onClick: () => void;
  disabled?: boolean;
  className?: string;
}

/**
 * Werk M3 Expressive SplitButton: primary action + chevron menu of related choices.
 */
export function WerkSplitButton({
  label,
  icon,
  iconFilled = true,
  variant = 'filled',
  trailingLabel = 'More options',
  items,
  onClick,
  disabled,
  className,
}: WerkSplitButtonProps) {
  return (
    <SplitButton
      variant={variant}
      icon={icon ? werkIconSvg(icon, { filled: iconFilled, size: 20 }) : undefined}
      trailingLabel={trailingLabel}
      disabled={disabled}
      className={className}
      onClick={onClick}
      onSelect={(event: CustomEvent<{ value: string | null }>) => {
        const val = event.detail?.value;
        const match = items.find((i) => i.value === val);
        match?.onSelect?.();
      }}
    >
      {label}
      {items.map((item) => (
        <MenuItem
          key={item.value}
          value={item.value}
          icon={item.icon ? werkIconSvg(item.icon, { size: 18 }) : undefined}
        >
          {item.label}
        </MenuItem>
      ))}
    </SplitButton>
  );
}
