/**
 * FigmaTooltip - Pixel-perfect tooltip component for Figma design system
 */

import { Component, JSX, splitProps, createSignal, Show, onCleanup } from "solid-js";
import { Portal } from "solid-js/web";

export type FigmaTooltipPosition = "top" | "bottom" | "left" | "right";

export interface FigmaTooltipProps {
  content: string | JSX.Element;
  position?: FigmaTooltipPosition;
  delay?: number;
  disabled?: boolean;
  class?: string;
  style?: JSX.CSSProperties;
  children: JSX.Element;
}

export const FigmaTooltip: Component<FigmaTooltipProps> = (props) => {
  const [local, others] = splitProps(props, [
    "content",
    "position",
    "delay",
    "disabled",
    "class",
    "style",
    "children",
  ]);

  const [isVisible, setIsVisible] = createSignal(false);
  const [tooltipPos, setTooltipPos] = createSignal({ x: 0, y: 0 });
  let triggerRef: HTMLDivElement | undefined;
  let timeoutId: ReturnType<typeof setTimeout> | undefined;

  const position = () => local.position || "top";
  const delay = () => local.delay ?? 300;

  const tooltipStyle = (): JSX.CSSProperties => ({
    position: "fixed",
    left: `${tooltipPos().x}px`,
    top: `${tooltipPos().y}px`,
    "z-index": "var(--figma-z-tooltip, 700)",
    padding: "6px 10px",
    background: "var(--figma-tooltip-bg, var(--figma-bg-elevated))",
    border: "1px solid var(--figma-tooltip-border, rgba(255,255,255,0.1))",
    "border-radius": "var(--figma-tooltip-radius, 4px)",
    "box-shadow": "var(--figma-tooltip-shadow, 0 4px 6px rgba(0,0,0,0.3))",
    color: "var(--figma-tooltip-text, var(--figma-text-primary))",
    "font-family": "var(--figma-font-sans, Inter, sans-serif)",
    "font-size": "12px",
    "line-height": "1.4",
    "white-space": "nowrap",
    "pointer-events": "none",
    opacity: isVisible() ? "1" : "0",
    transform: isVisible() ? "translateY(0)" : "translateY(-4px)",
    transition: "opacity 150ms ease, transform 150ms ease",
    ...local.style,
  });

  const calculatePosition = () => {
    if (!triggerRef) return;

    const rect = triggerRef.getBoundingClientRect();
    const gap = 8;
    let x = 0;
    let y = 0;

    switch (position()) {
      case "top":
        x = rect.left + rect.width / 2;
        y = rect.top - gap;
        break;
      case "bottom":
        x = rect.left + rect.width / 2;
        y = rect.bottom + gap;
        break;
      case "left":
        x = rect.left - gap;
        y = rect.top + rect.height / 2;
        break;
      case "right":
        x = rect.right + gap;
        y = rect.top + rect.height / 2;
        break;
    }

    setTooltipPos({ x, y });
  };

  const handleMouseEnter = () => {
    if (local.disabled) return;
    
    timeoutId = setTimeout(() => {
      calculatePosition();
      setIsVisible(true);
    }, delay());
  };

  const handleMouseLeave = () => {
    if (timeoutId) {
      clearTimeout(timeoutId);
    }
    setIsVisible(false);
  };

  onCleanup(() => {
    if (timeoutId) {
      clearTimeout(timeoutId);
    }
  });

  return (
    <>
      <div
        ref={triggerRef}
        class={local.class}
        style={{ display: "inline-flex" }}
        onMouseEnter={handleMouseEnter}
        onMouseLeave={handleMouseLeave}
        {...others}
      >
        {local.children}
      </div>

      <Show when={isVisible()}>
        <Portal>
          <div style={tooltipStyle()}>{local.content}</div>
        </Portal>
      </Show>
    </>
  );
};

export default FigmaTooltip;
