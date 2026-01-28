/**
 * Badge - Figma Design System Badge Component
 * 
 * Figma specs:
 * - Default accent: var(--figma-accent-primary) bg, var(--figma-accent-text) text
 * - Border radius: pill (9999px)
 * - Padding: 2px 6px (sm), 2px 8px (md)
 */
import { JSX, splitProps, ParentProps } from "solid-js";

export interface BadgeProps extends ParentProps {
  variant?: "default" | "accent" | "success" | "warning" | "error" | "muted";
  size?: "sm" | "md";
  style?: JSX.CSSProperties;
}

export function Badge(props: BadgeProps) {
  const [local, rest] = splitProps(props, ["variant", "size", "style", "children"]);

  const variant = () => local.variant || "default";
  const size = () => local.size || "sm";

  const sizeStyles: Record<string, JSX.CSSProperties> = {
    sm: { "font-size": "10px", padding: "1px 6px" },
    md: { "font-size": "11px", padding: "2px 8px" },
  };

  const variantStyles: Record<string, JSX.CSSProperties> = {
    default: {
      background: "var(--figma-bg-hover)",
      color: "var(--figma-text-primary)",
    },
    accent: {
      background: "var(--figma-accent-primary)",
      color: "var(--figma-accent-text)",
    },
    success: {
      background: "var(--figma-success-bg)",
      color: "var(--figma-success)",
    },
    warning: {
      background: "var(--figma-warning-bg)",
      color: "var(--figma-warning)",
    },
    error: {
      background: "var(--figma-error-bg)",
      color: "var(--figma-error)",
    },
    muted: {
      background: "var(--figma-bg-primary)",
      color: "var(--figma-text-inactive)",
    },
  };

  const baseStyle: JSX.CSSProperties = {
    display: "inline-flex",
    "align-items": "center",
    "justify-content": "center",
    "border-radius": "var(--figma-radius-full)",
    "font-weight": "500",
    "white-space": "nowrap",
    "flex-shrink": "0",
  };

  const computedStyle = (): JSX.CSSProperties => ({
    ...baseStyle,
    ...sizeStyles[size()],
    ...variantStyles[variant()],
    ...local.style,
  });

  return <span style={computedStyle()}>{local.children}</span>;
}

export interface StatusDotProps {
  status: "idle" | "active" | "success" | "warning" | "error";
  size?: "sm" | "md";
  style?: JSX.CSSProperties;
}

export function StatusDot(props: StatusDotProps) {
  const size = () => props.size || "sm";

  const sizeMap: Record<string, string> = {
    sm: "6px",
    md: "8px",
  };

  const colorMap: Record<string, string> = {
    idle: "var(--figma-bg-active)",
    active: "var(--figma-accent-primary)",
    success: "var(--figma-success)",
    warning: "var(--figma-warning)",
    error: "var(--figma-error)",
  };

  const style: JSX.CSSProperties = {
    width: sizeMap[size()],
    height: sizeMap[size()],
    "border-radius": "var(--figma-radius-full)",
    background: colorMap[props.status],
    "flex-shrink": "0",
    ...props.style,
  };

  return <span style={style} />;
}
