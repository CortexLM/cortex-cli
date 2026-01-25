import { JSX, splitProps, ParentProps } from "solid-js";

export interface BadgeProps extends ParentProps {
  variant?: "default" | "primary" | "success" | "warning" | "error";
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
      background: "var(--surface-hover)",
      color: "var(--text-primary)",
    },
    primary: {
      background: "var(--surface-hover)",
      color: "var(--text-title)",
    },
    success: {
      background: "color-mix(in srgb, var(--state-success) 20%, transparent)",
      color: "var(--state-success)",
    },
    warning: {
      background: "color-mix(in srgb, var(--state-warning) 20%, transparent)",
      color: "var(--state-warning)",
    },
    error: {
      background: "color-mix(in srgb, var(--state-error) 20%, transparent)",
      color: "var(--state-error)",
    },
  };

  const baseStyle: JSX.CSSProperties = {
    display: "inline-flex",
    "align-items": "center",
    "justify-content": "center",
    "border-radius": "var(--jb-radius-sm)",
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
    idle: "var(--surface-active)",
    active: "var(--accent-primary)",
    success: "var(--state-success)",
    warning: "var(--state-warning)",
    error: "var(--state-error)",
  };

  const style: JSX.CSSProperties = {
    width: sizeMap[size()],
    height: sizeMap[size()],
    "border-radius": "50%",
    background: colorMap[props.status],
    "flex-shrink": "0",
    ...props.style,
  };

  return <span style={style} />;
}
