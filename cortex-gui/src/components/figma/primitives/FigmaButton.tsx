/**
 * FigmaButton - Pixel-perfect button component for Figma design system
 * Supports primary (lime), secondary, ghost, and danger variants
 */

import { Component, JSX, splitProps, Show } from "solid-js";
import { FigmaIcon } from "./FigmaIcon";

export type FigmaButtonVariant = "primary" | "secondary" | "ghost" | "danger";
export type FigmaButtonSize = "xs" | "sm" | "md" | "lg";

export interface FigmaButtonProps {
  variant?: FigmaButtonVariant;
  size?: FigmaButtonSize;
  disabled?: boolean;
  loading?: boolean;
  icon?: string;
  iconPosition?: "left" | "right";
  fullWidth?: boolean;
  class?: string;
  style?: JSX.CSSProperties;
  onClick?: (e: MouseEvent) => void;
  children?: JSX.Element;
  type?: "button" | "submit" | "reset";
  title?: string;
}

const SIZE_STYLES: Record<FigmaButtonSize, JSX.CSSProperties> = {
  xs: {
    height: "24px", // Figma: Import Options buttons 24px height
    padding: "0 8px",
    "font-size": "12px",
    gap: "4px",
  },
  sm: {
    height: "32px",
    padding: "0 12px",
    "font-size": "14px",
    gap: "6px",
  },
  md: {
    height: "40px",
    padding: "0 16px",
    "font-size": "14px",
    gap: "8px",
  },
  lg: {
    height: "48px",
    padding: "0 24px",
    "font-size": "16px",
    gap: "10px",
  },
};

const ICON_SIZES: Record<FigmaButtonSize, number> = {
  xs: 12,
  sm: 14,
  md: 16,
  lg: 18,
};

export const FigmaButton: Component<FigmaButtonProps> = (props) => {
  const [local, others] = splitProps(props, [
    "variant",
    "size",
    "disabled",
    "loading",
    "icon",
    "iconPosition",
    "fullWidth",
    "class",
    "style",
    "onClick",
    "children",
    "type",
    "title",
  ]);

  const variant = () => local.variant || "primary";
  const size = () => local.size || "md";
  const iconPos = () => local.iconPosition || "left";

  const baseStyle = (): JSX.CSSProperties => ({
    display: "inline-flex",
    "align-items": "center",
    "justify-content": "center",
    border: "1px solid transparent",
    "border-radius": "var(--figma-radius-md, 8px)",
    "font-family": "var(--figma-font-sans, Inter, sans-serif)",
    "font-weight": "500",
    cursor: local.disabled ? "not-allowed" : "pointer",
    opacity: local.disabled ? "0.5" : "1",
    transition: "all var(--figma-transition-normal, 150ms ease)",
    "white-space": "nowrap",
    "user-select": "none",
    width: local.fullWidth ? "100%" : "auto",
    ...SIZE_STYLES[size()],
    ...local.style,
  });

  const variantStyle = (): JSX.CSSProperties => {
    switch (variant()) {
      case "primary":
        return {
          background: "var(--figma-btn-primary-bg, var(--figma-accent-primary))",
          color: "var(--figma-btn-primary-text, var(--figma-bg-secondary))",
          border: "1px solid var(--figma-btn-primary-border, transparent)",
        };
      case "secondary":
        return {
          background: "var(--figma-btn-secondary-bg, transparent)",
          color: "var(--figma-btn-secondary-text, var(--figma-text-primary))",
          border: "1px solid var(--figma-btn-secondary-border, rgba(255,255,255,0.1))",
        };
      case "ghost":
        return {
          background: "var(--figma-btn-ghost-bg, transparent)",
          color: "var(--figma-btn-ghost-text, var(--figma-text-primary))",
          border: "1px solid var(--figma-btn-ghost-border, transparent)",
        };
      case "danger":
        return {
          background: "var(--figma-btn-danger-bg, var(--figma-error))",
          color: "var(--figma-btn-danger-text, var(--figma-text-primary))",
          border: "1px solid var(--figma-btn-danger-border, transparent)",
        };
      default:
        return {};
    }
  };

  const handleMouseEnter = (e: MouseEvent) => {
    if (local.disabled) return;
    const target = e.currentTarget as HTMLElement;
    
    switch (variant()) {
      case "primary":
        target.style.background = "var(--figma-btn-primary-bg-hover, var(--figma-accent-primary))";
        break;
      case "secondary":
        target.style.background = "var(--figma-btn-secondary-bg-hover, rgba(255,255,255,0.05))";
        break;
      case "ghost":
        target.style.background = "var(--figma-btn-ghost-bg-hover, rgba(255,255,255,0.05))";
        break;
      case "danger":
        target.style.background = "var(--figma-btn-danger-bg-hover, var(--figma-error))";
        break;
    }
  };

  const handleMouseLeave = (e: MouseEvent) => {
    const target = e.currentTarget as HTMLElement;
    
    switch (variant()) {
      case "primary":
        target.style.background = "var(--figma-btn-primary-bg, var(--figma-accent-primary))";
        break;
      case "secondary":
        target.style.background = "var(--figma-btn-secondary-bg, transparent)";
        break;
      case "ghost":
        target.style.background = "var(--figma-btn-ghost-bg, transparent)";
        break;
      case "danger":
        target.style.background = "var(--figma-btn-danger-bg, var(--figma-error))";
        break;
    }
  };

  const handleClick = (e: MouseEvent) => {
    if (local.disabled || local.loading) return;
    local.onClick?.(e);
  };

  return (
    <button
      type={local.type || "button"}
      class={local.class}
      style={{ ...baseStyle(), ...variantStyle() }}
      disabled={local.disabled || local.loading}
      onClick={handleClick}
      onMouseEnter={handleMouseEnter}
      onMouseLeave={handleMouseLeave}
      title={local.title}
      {...others}
    >
      <Show when={local.loading}>
        <span
          style={{
            width: `${ICON_SIZES[size()]}px`,
            height: `${ICON_SIZES[size()]}px`,
            border: "2px solid currentColor",
            "border-top-color": "transparent",
            "border-radius": "var(--figma-radius-full)",
            animation: "figma-spin 0.8s linear infinite",
          }}
        />
      </Show>
      
      <Show when={!local.loading && local.icon && iconPos() === "left"}>
        <FigmaIcon name={local.icon!} size={ICON_SIZES[size()]} />
      </Show>
      
      <Show when={local.children}>
        <span>{local.children}</span>
      </Show>
      
      <Show when={!local.loading && local.icon && iconPos() === "right"}>
        <FigmaIcon name={local.icon!} size={ICON_SIZES[size()]} />
      </Show>
    </button>
  );
};

export default FigmaButton;
