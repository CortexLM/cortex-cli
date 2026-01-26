/**
 * FigmaTitleBar - Pixel-perfect title bar matching Figma design
 * Dimensions: Full width × 53px height (per Figma node 0:138)
 * 
 * Elements (Figma exact positions):
 * - Logo Container: x:8, y:8, 40×40px
 * - Mode Toggle Vibe/IDE: x:60, y:14, 75×28px
 * - Breadcrumbs: x:147, y:15, 230×27px
 * - Theme Toggle: x:1247, y:12, 100×28px
 * - Vertical Separator: x:1371, height:52px
 * - Window Controls: x:1375, y:0, 168×53px (3 buttons × 56px)
 * - Horizontal Separator: y:53
 */

import { Component, JSX, splitProps, Show, createSignal } from "solid-js";
import { FigmaIcon, FigmaModeToggle, FigmaThemeToggle, FigmaTooltip } from "./primitives";

export interface FigmaTitleBarProps {
  appName?: string;
  currentPage?: string;
  isDraft?: boolean;
  mode?: "vibe" | "ide";
  onModeChange?: (mode: "vibe" | "ide") => void;
  isDarkMode?: boolean;
  onThemeChange?: (isDark: boolean) => void;
  onMinimize?: () => void;
  onMaximize?: () => void;
  onClose?: () => void;
  onMenuClick?: () => void; // Hamburger menu click
  class?: string;
  style?: JSX.CSSProperties;
}

// Figma Logo SVG Component
const FigmaLogo: Component<{ size?: number }> = (props) => {
  const size = props.size || 40;
  
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 40 40"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
    >
      {/* Geometric logo matching the Figma design - lime green */}
      <g filter="url(#glow)">
        <path
          d="M20 8L28 14L28 26L20 32L12 26L12 14L20 8Z"
          fill="#BFFF00"
        />
        <path
          d="M20 12L25 16L25 24L20 28L15 24L15 16L20 12Z"
          fill="#0D0D0D"
        />
        <path
          d="M20 16L23 18.5L23 23.5L20 26L17 23.5L17 18.5L20 16Z"
          fill="#BFFF00"
        />
      </g>
      <defs>
        <filter id="glow" x="-50%" y="-50%" width="200%" height="200%">
          <feGaussianBlur stdDeviation="2" result="blur" />
          <feMerge>
            <feMergeNode in="blur" />
            <feMergeNode in="SourceGraphic" />
          </feMerge>
        </filter>
      </defs>
    </svg>
  );
};

export const FigmaTitleBar: Component<FigmaTitleBarProps> = (props) => {
  const [local, others] = splitProps(props, [
    "appName",
    "currentPage",
    "isDraft",
    "mode",
    "onModeChange",
    "isDarkMode",
    "onThemeChange",
    "onMinimize",
    "onMaximize",
    "onClose",
    "onMenuClick",
    "class",
    "style",
  ]);

  const [isCloseHovered, setIsCloseHovered] = createSignal(false);
  const [isMenuHovered, setIsMenuHovered] = createSignal(false);

  // Main container - Full width × 53px (Figma exact)
  const containerStyle = (): JSX.CSSProperties => ({
    display: "flex",
    "align-items": "center",
    width: "100%",
    height: "53px",
    background: "var(--figma-bg-primary, #0D0D0D)",
    position: "relative",
    "-webkit-app-region": "drag",
    "user-select": "none",
    ...local.style,
  });

  // Logo container - x:8, y:8, 40×40px (Figma: Sidebar Group Container)
  const logoContainerStyle = (): JSX.CSSProperties => ({
    position: "absolute",
    left: "8px",
    top: "8px",
    width: "40px",
    height: "40px",
    display: "flex",
    "align-items": "center",
    "justify-content": "center",
    "-webkit-app-region": "no-drag",
    cursor: "pointer",
  });

  // Mode toggle - x:60, y:14, 75×28px (Figma exact)
  const modeToggleContainerStyle = (): JSX.CSSProperties => ({
    position: "absolute",
    left: "60px",
    top: "14px",
    "-webkit-app-region": "no-drag",
  });

  // Breadcrumb container - After hamburger menu (143 + 28 + 8 gap = 179)
  const breadcrumbContainerStyle = (): JSX.CSSProperties => ({
    position: "absolute",
    left: "179px", // After hamburger menu
    top: "15px",
    display: "flex",
    "align-items": "center",
    height: "27px",
    gap: "0",
  });

  const breadcrumbTextStyle = (): JSX.CSSProperties => ({
    "font-family": "var(--figma-font-sans, Inter, sans-serif)",
    "font-size": "16px",
    "line-height": "16px",
    color: "var(--figma-text-secondary, #A0A0A0)",
  });

  const separatorStyle = (): JSX.CSSProperties => ({
    "font-family": "var(--figma-font-sans, Inter, sans-serif)",
    "font-size": "16px",
    color: "var(--figma-text-muted, #808080)",
    margin: "0 4px",
  });

  // Draft badge - 75×27px - Figma: lime green background
  const draftBadgeStyle = (): JSX.CSSProperties => ({
    display: "flex",
    "align-items": "center",
    gap: "2px",
    height: "27px",
    padding: "3.5px 10px",
    background: "var(--figma-accent-primary, #BFFF00)", // Lime background per Figma
    "border-radius": "var(--figma-radius-md, 8px)",
    "margin-left": "8px",
    "-webkit-app-region": "no-drag",
    cursor: "pointer",
  });

  const draftTextStyle = (): JSX.CSSProperties => ({
    "font-family": "var(--figma-font-sans, Inter, sans-serif)",
    "font-size": "16px",
    color: "#0D0D0D", // Dark text on lime background
  });

  // Hamburger menu button - after mode toggle, before breadcrumbs
  const hamburgerStyle = (): JSX.CSSProperties => ({
    position: "absolute",
    left: "143px", // After mode toggle (60 + 75 + 8 gap)
    top: "14px",
    width: "28px",
    height: "28px",
    display: "flex",
    "align-items": "center",
    "justify-content": "center",
    background: isMenuHovered() ? "rgba(255,255,255,0.05)" : "transparent",
    "border-radius": "6px",
    border: "none",
    cursor: "pointer",
    "-webkit-app-region": "no-drag",
    transition: "background 100ms ease",
  });

  // Theme toggle - x:1247, y:12, 100×28px (Figma exact)
  const themeToggleContainerStyle = (): JSX.CSSProperties => ({
    position: "absolute",
    right: "296px", // 1543 - 1247 = 296px from right
    top: "12px",
    "-webkit-app-region": "no-drag",
  });

  // Vertical separator - x:1371, height:52px (Figma exact)
  const verticalSeparatorStyle = (right: number): JSX.CSSProperties => ({
    position: "absolute",
    right: `${right}px`,
    top: "0",
    width: "1px",
    height: "52px",
    background: "var(--figma-border-default, rgba(255,255,255,0.1))",
  });

  // Window controls - x:1375, 168×53px (3 buttons × 56px = 168px)
  const windowControlsStyle = (): JSX.CSSProperties => ({
    position: "absolute",
    right: "0",
    top: "0",
    display: "flex",
    height: "53px",
    "align-items": "center",
    "-webkit-app-region": "no-drag",
  });

  // Window button - 56×56px (Figma exact, centered in 53px header)
  const windowButtonStyle = (isClose: boolean = false): JSX.CSSProperties => ({
    width: "56px",
    height: "53px",
    display: "flex",
    "align-items": "center",
    "justify-content": "center",
    background: isClose && isCloseHovered()
      ? "var(--figma-error, #EF4444)"
      : "transparent",
    border: "none",
    cursor: "pointer",
    color: isClose && isCloseHovered()
      ? "#FFFFFF"
      : "var(--figma-text-muted, #808080)",
    transition: "all var(--figma-transition-fast, 100ms ease)",
  });

  // Bottom horizontal separator - Line 1216: x:8, y:53 (at bottom of 53px header)
  const bottomSeparatorStyle = (): JSX.CSSProperties => ({
    position: "absolute",
    left: "8px",
    bottom: "0",
    width: "calc(100% - 8px)",
    height: "1px",
    background: "var(--figma-border-default, rgba(255,255,255,0.1))",
  });



  return (
    <header class={local.class} style={containerStyle()} {...others}>
      {/* Logo Container */}
      <div style={logoContainerStyle()}>
        <FigmaLogo size={40} />
      </div>

      {/* Mode Toggle (Vibe/IDE) */}
      <div style={modeToggleContainerStyle()}>
        <FigmaModeToggle
          mode={local.mode || "vibe"}
          onChange={local.onModeChange}
        />
      </div>

      {/* Hamburger Menu - Click to open dropdown menu */}
      <FigmaTooltip content="Menu" position="bottom">
        <button
          style={hamburgerStyle()}
          onClick={local.onMenuClick}
          onMouseEnter={() => setIsMenuHovered(true)}
          onMouseLeave={() => setIsMenuHovered(false)}
        >
          <FigmaIcon name="menu" size={20} color="var(--figma-text-muted, #808080)" />
        </button>
      </FigmaTooltip>

      {/* Breadcrumbs */}
      <div style={breadcrumbContainerStyle()}>
        <span style={breadcrumbTextStyle()}>
          {local.appName || "Webcore App"}
        </span>
        <span style={separatorStyle()}>/</span>
        <span style={breadcrumbTextStyle()}>
          {local.currentPage || "Home"}
        </span>

        {/* Draft Badge */}
        <Show when={local.isDraft !== false}>
          <div style={draftBadgeStyle()}>
            <span style={draftTextStyle()}>Draft</span>
            <FigmaIcon name="chevron-down" size={16} color="#0D0D0D" />
          </div>
        </Show>
      </div>

      {/* Theme Toggle */}
      <div style={themeToggleContainerStyle()}>
        <FigmaThemeToggle
          isDark={local.isDarkMode ?? true}
          onChange={local.onThemeChange}
        />
      </div>

      {/* Separator before window controls - 172px from right (1543 - 1371 = 172) */}
      <div style={verticalSeparatorStyle(172)} />

      {/* Window Controls - 168px wide (3 × 56px) */}
      <div style={windowControlsStyle()}>
        {/* Minimize - 56×53px with 24×24px icon */}
        <FigmaTooltip content="Minimize" position="bottom">
          <button
            style={windowButtonStyle()}
            onClick={local.onMinimize}
            onMouseEnter={(e) => {
              (e.currentTarget as HTMLElement).style.background = "var(--figma-bg-hover, rgba(255,255,255,0.05))";
              (e.currentTarget as HTMLElement).style.color = "var(--figma-text-primary, #FFFFFF)";
            }}
            onMouseLeave={(e) => {
              (e.currentTarget as HTMLElement).style.background = "transparent";
              (e.currentTarget as HTMLElement).style.color = "var(--figma-text-muted, #808080)";
            }}
          >
            <FigmaIcon name="minus" size={24} />
          </button>
        </FigmaTooltip>

        {/* Maximize - 56×53px with 24×24px icon */}
        <FigmaTooltip content="Maximize" position="bottom">
          <button
            style={windowButtonStyle()}
            onClick={local.onMaximize}
            onMouseEnter={(e) => {
              (e.currentTarget as HTMLElement).style.background = "var(--figma-bg-hover, rgba(255,255,255,0.05))";
              (e.currentTarget as HTMLElement).style.color = "var(--figma-text-primary, #FFFFFF)";
            }}
            onMouseLeave={(e) => {
              (e.currentTarget as HTMLElement).style.background = "transparent";
              (e.currentTarget as HTMLElement).style.color = "var(--figma-text-muted, #808080)";
            }}
          >
            <FigmaIcon name="copy" size={24} />
          </button>
        </FigmaTooltip>

        {/* Close - 56×53px with 24×24px icon */}
        <FigmaTooltip content="Close" position="bottom">
          <button
            style={windowButtonStyle(true)}
            onClick={local.onClose}
            onMouseEnter={() => setIsCloseHovered(true)}
            onMouseLeave={() => setIsCloseHovered(false)}
          >
            <FigmaIcon name="x" size={24} />
          </button>
        </FigmaTooltip>
      </div>

      {/* Bottom Separator */}
      <div style={bottomSeparatorStyle()} />
    </header>
  );
};

export default FigmaTitleBar;
