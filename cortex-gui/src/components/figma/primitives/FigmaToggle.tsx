/**
 * FigmaToggle - Pixel-perfect toggle/switch component for Figma design system
 * Used for theme toggle and other binary switches
 */

import { Component, JSX, splitProps } from "solid-js";
import { FigmaIcon } from "./FigmaIcon";

export interface FigmaToggleProps {
  checked?: boolean;
  onChange?: (checked: boolean) => void;
  disabled?: boolean;
  size?: "sm" | "md" | "lg";
  leftIcon?: string;
  rightIcon?: string;
  leftLabel?: string;
  rightLabel?: string;
  class?: string;
  style?: JSX.CSSProperties;
}

const SIZE_SPECS = {
  sm: {
    track: { width: 32, height: 16 },
    thumb: { size: 12, offset: 2 },
    travel: 16,
  },
  md: {
    track: { width: 44, height: 24 },
    thumb: { size: 18, offset: 3 },
    travel: 20,
  },
  lg: {
    track: { width: 56, height: 28 },
    thumb: { size: 22, offset: 3 },
    travel: 28,
  },
};

export const FigmaToggle: Component<FigmaToggleProps> = (props) => {
  const [local, others] = splitProps(props, [
    "checked",
    "onChange",
    "disabled",
    "size",
    "leftIcon",
    "rightIcon",
    "leftLabel",
    "rightLabel",
    "class",
    "style",
  ]);

  const size = () => local.size || "md";
  const specs = () => SIZE_SPECS[size()];

  const trackStyle = (): JSX.CSSProperties => ({
    position: "relative",
    display: "flex",
    "align-items": "center",
    width: `${specs().track.width}px`,
    height: `${specs().track.height}px`,
    background: local.checked
      ? "var(--figma-switch-bg-on, #BFFF00)"
      : "var(--figma-switch-bg-off, #262626)",
    "border-radius": "var(--figma-radius-full, 9999px)",
    border: local.checked
      ? "1px solid transparent"
      : "1px solid var(--figma-switch-border, rgba(255,255,255,0.1))",
    cursor: local.disabled ? "not-allowed" : "pointer",
    opacity: local.disabled ? "0.5" : "1",
    transition: "all var(--figma-transition-normal, 150ms ease)",
    "flex-shrink": "0",
    ...local.style,
  });

  const thumbStyle = (): JSX.CSSProperties => ({
    position: "absolute",
    width: `${specs().thumb.size}px`,
    height: `${specs().thumb.size}px`,
    background: "var(--figma-switch-thumb, #FFFFFF)",
    "border-radius": "50%",
    "box-shadow": "0 1px 3px rgba(0, 0, 0, 0.3)",
    transform: local.checked
      ? `translateX(${specs().travel}px)`
      : "translateX(0)",
    left: `${specs().thumb.offset}px`,
    transition: "transform var(--figma-transition-slow, 300ms) cubic-bezier(0.4, 0, 0.2, 1)",
  });

  const handleClick = () => {
    if (local.disabled) return;
    local.onChange?.(!local.checked);
  };

  return (
    <button
      type="button"
      class={local.class}
      style={trackStyle()}
      onClick={handleClick}
      disabled={local.disabled}
      aria-pressed={local.checked}
      role="switch"
      {...others}
    >
      <div style={thumbStyle()} />
    </button>
  );
};

/**
 * FigmaThemeToggle - Specialized theme toggle with sun/moon icons
 * Figma: x:1247, y:12, 100×28px
 * ASYMMETRIC DESIGN:
 * - Sun Container: x:2, y:0, 48×28px (full height)
 * - Moon Container: x:50, y:2, 48×24px (shorter, offset by 2px)
 */
export interface FigmaThemeToggleProps {
  isDark?: boolean;
  onChange?: (isDark: boolean) => void;
  class?: string;
  style?: JSX.CSSProperties;
}

export const FigmaThemeToggle: Component<FigmaThemeToggleProps> = (props) => {
  const [local, others] = splitProps(props, [
    "isDark",
    "onChange",
    "class",
    "style",
  ]);

  // Container: 100×28px with pill shape
  const containerStyle = (): JSX.CSSProperties => ({
    display: "flex",
    width: "100px",
    height: "28px",
    background: "var(--figma-bg-tertiary, #262626)",
    "border-radius": "var(--figma-radius-full, 9999px)",
    position: "relative",
    ...local.style,
  });

  // Sliding indicator - matches active button size
  const indicatorStyle = (): JSX.CSSProperties => ({
    position: "absolute",
    width: "48px",
    height: local.isDark ? "24px" : "28px", // Sun: 28px, Moon: 24px
    background: "var(--figma-bg-hover, #2A2A2A)",
    "border-radius": "var(--figma-radius-full, 9999px)",
    transition: "all var(--figma-transition-slow, 300ms) cubic-bezier(0.4, 0, 0.2, 1)",
    transform: local.isDark ? "translateX(50px)" : "translateX(2px)",
    top: local.isDark ? "2px" : "0px", // Moon at y:2, Sun at y:0
    left: "0px",
  });

  // Sun button: 48×28px at x:2 (full height)
  const sunButtonStyle = (isActive: boolean): JSX.CSSProperties => ({
    position: "absolute",
    left: "2px",
    top: "0px",
    display: "flex",
    "align-items": "center",
    "justify-content": "center",
    width: "48px",
    height: "28px",
    background: "transparent",
    border: "none",
    cursor: "pointer",
    "z-index": "1",
    color: isActive
      ? "var(--figma-accent-primary, #BFFF00)"
      : "var(--figma-text-muted, #808080)",
    transition: "color var(--figma-transition-normal, 150ms ease)",
  });

  // Moon button: 48×24px at x:50, y:2 (shorter, offset)
  const moonButtonStyle = (isActive: boolean): JSX.CSSProperties => ({
    position: "absolute",
    left: "50px",
    top: "2px",
    display: "flex",
    "align-items": "center",
    "justify-content": "center",
    width: "48px",
    height: "24px",
    background: "transparent",
    border: "none",
    cursor: "pointer",
    "z-index": "1",
    color: isActive
      ? "var(--figma-accent-primary, #BFFF00)"
      : "var(--figma-text-muted, #808080)",
    transition: "color var(--figma-transition-normal, 150ms ease)",
  });

  return (
    <div class={local.class} style={containerStyle()} {...others}>
      <div style={indicatorStyle()} />
      
      {/* Sun button: 48×28px at x:2 */}
      <button
        type="button"
        style={sunButtonStyle(!local.isDark)}
        onClick={() => local.onChange?.(false)}
        aria-label="Light mode"
      >
        <FigmaIcon name="sun" size={16} />
      </button>
      
      {/* Moon button: 48×24px at x:50, y:2 */}
      <button
        type="button"
        style={moonButtonStyle(local.isDark ?? false)}
        onClick={() => local.onChange?.(true)}
        aria-label="Dark mode"
      >
        <FigmaIcon name="moon" size={16} />
      </button>
    </div>
  );
};

/**
 * FigmaModeToggle - Vibe/IDE mode toggle from Figma design
 * Figma: x:60, y:14, 75×28px pill toggle
 * Text dimensions: "Vibe" 27×17px, "IDE" 22×17px → ~12-13px font
 */
export interface FigmaModeToggleProps {
  mode: "vibe" | "ide";
  onChange?: (mode: "vibe" | "ide") => void;
  class?: string;
  style?: JSX.CSSProperties;
}

export const FigmaModeToggle: Component<FigmaModeToggleProps> = (props) => {
  const [local, others] = splitProps(props, [
    "mode",
    "onChange",
    "class",
    "style",
  ]);

  // Container: 75×28px with pill shape (border-radius: 14px = half of 28px height)
  const containerStyle = (): JSX.CSSProperties => ({
    display: "flex",
    "align-items": "center",
    width: "75px",
    height: "28px",
    background: "var(--figma-bg-tertiary, #262626)",
    "border-radius": "14px", // Pill shape (half of height)
    padding: "5px 8px",
    gap: "2px",
    ...local.style,
  });

  // Label style: 12px font per Figma text dimensions
  const labelStyle = (isActive: boolean): JSX.CSSProperties => ({
    "font-family": "var(--figma-font-sans, Inter, sans-serif)",
    "font-size": "12px", // Per Figma: ~27px width for "Vibe" suggests 12px font
    "font-weight": isActive ? "500" : "400",
    color: isActive
      ? "var(--figma-text-primary, #FFFFFF)"
      : "var(--figma-text-muted, #808080)",
    cursor: "pointer",
    transition: "color var(--figma-transition-normal, 150ms ease)",
    "line-height": "17px",
  });

  return (
    <div class={local.class} style={containerStyle()} {...others}>
      <span
        style={labelStyle(local.mode === "vibe")}
        onClick={() => local.onChange?.("vibe")}
      >
        Vibe
      </span>
      <span
        style={labelStyle(local.mode === "ide")}
        onClick={() => local.onChange?.("ide")}
      >
        IDE
      </span>
    </div>
  );
};

export default FigmaToggle;
