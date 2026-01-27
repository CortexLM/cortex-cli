import { JSX, splitProps, ParentProps } from "solid-js";

export interface CardProps extends ParentProps {
  variant?: "default" | "elevated" | "outlined" | "flat";
  padding?: "none" | "sm" | "md" | "lg";
  style?: JSX.CSSProperties;
  class?: string;
  onClick?: () => void;
  hoverable?: boolean;
  /** 
   * When false, card keeps its margins inside SidebarSection (opt-out of full-bleed).
   * Default: true (card will use negative margins in sidebar sections)
   */
  inset?: boolean;
}

export function Card(props: CardProps) {
  const [local, rest] = splitProps(props, [
    "variant",
    "padding",
    "style",
    "class",
    "onClick",
    "hoverable",
    "inset",
    "children",
  ]);

  const variant = () => local.variant || "default";
  const padding = () => local.padding || "md";
  // inset defaults to true (full-bleed in sidebar sections)
  const inset = () => local.inset !== false;

  const paddingMap: Record<string, string> = {
    none: "0",
    sm: "8px",
    md: "12px",
    lg: "16px",
  };

  const baseStyle: JSX.CSSProperties = {
    "border-radius": "var(--jb-radius-lg)",
    padding: paddingMap[padding()],
    transition: "background var(--cortex-transition-fast)",
  };

  const variantStyles: Record<string, JSX.CSSProperties> = {
    default: {
      background: "var(--surface-card)",
      border: "1px solid var(--border-default)",
    },
    elevated: {
      background: "var(--surface-elevated)",
      border: "1px solid var(--border-default)",
      "box-shadow": "var(--shadow-popup)",
    },
    outlined: {
      background: "transparent",
      border: "1px solid var(--border-default)",
    },
    flat: {
      background: "transparent",
      border: "none",
    },
  };

  const computedStyle = (): JSX.CSSProperties => ({
    ...baseStyle,
    ...variantStyles[variant()],
    cursor: local.onClick || local.hoverable ? "pointer" : "default",
    ...local.style,
  });

  const handleMouseEnter = (e: MouseEvent) => {
    if (local.onClick || local.hoverable) {
      (e.currentTarget as HTMLElement).style.background = "var(--surface-hover)";
      (e.currentTarget as HTMLElement).style.borderColor = "var(--border-hover)";
    }
  };

  const handleMouseLeave = (e: MouseEvent) => {
    if (local.onClick || local.hoverable) {
      const bg = variantStyles[variant()].background || "var(--surface-card)";
      (e.currentTarget as HTMLElement).style.background = bg as string;
      (e.currentTarget as HTMLElement).style.borderColor = "var(--border-default)";
    }
  };

  // Build class list: add "card" base class and opt-out class if needed
  const cardClass = () => {
    const classes = ["card"];
    if (local.class) classes.push(local.class);
    if (!inset()) classes.push("card--inset");
    return classes.join(" ");
  };

  return (
    <div
      {...rest}
      data-card
      data-card-inset={inset() ? "true" : "false"}
      class={cardClass()}
      style={computedStyle()}
      onClick={local.onClick}
      onMouseEnter={handleMouseEnter}
      onMouseLeave={handleMouseLeave}
    >
      {local.children}
    </div>
  );
}
