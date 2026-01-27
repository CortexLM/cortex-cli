/**
 * Figma Design System Components
 * 
 * Pixel-perfect implementations of Figma designs for Cortex GUI
 * Theme: Dark mode with Lime (#BFFF00) accent
 * 
 * Usage:
 *   import { FigmaLayout, FigmaTitleBar, ... } from '@/components/figma';
 */

// Main Layout
export { FigmaLayout, default as FigmaLayoutDefault } from "./FigmaLayout";
export type { FigmaLayoutProps } from "./FigmaLayout";

// Desktop Layout (production - connected to contexts)
export { FigmaDesktopLayout, default as FigmaDesktopLayoutDefault } from "./FigmaDesktopLayout";

// Core Components
export { FigmaTitleBar, default as FigmaTitleBarDefault } from "./FigmaTitleBar";
export type { FigmaTitleBarProps } from "./FigmaTitleBar";

export { FigmaActivityBar, default as FigmaActivityBarDefault } from "./FigmaActivityBar";
export type { FigmaActivityBarProps, ActivityBarItem } from "./FigmaActivityBar";

export { FigmaFileExplorer, default as FigmaFileExplorerDefault } from "./FigmaFileExplorer";
export type { FigmaFileExplorerProps } from "./FigmaFileExplorer";

export { FigmaCodeEditor, default as FigmaCodeEditorDefault } from "./FigmaCodeEditor";
export type { FigmaCodeEditorProps, EditorTab } from "./FigmaCodeEditor";

export { FigmaEditorTabs, default as FigmaEditorTabsDefault } from "./FigmaEditorTabs";
export type { FigmaEditorTabsProps, EditorTab as FigmaEditorTab } from "./FigmaEditorTabs";

export { FigmaChatPanel, default as FigmaChatPanelDefault } from "./FigmaChatPanel";
export type {
  FigmaChatPanelProps,
  ChatPanelState,
  ChatMessage,
  ChatAction,
  ChatProgress,
} from "./FigmaChatPanel";

export { FigmaStatusBar, default as FigmaStatusBarDefault } from "./FigmaStatusBar";
export type { FigmaStatusBarProps, StatusBarItem } from "./FigmaStatusBar";

// Primitives
export {
  FigmaIcon,
  FIGMA_ICON_SIZES,
  FigmaButton,
  FigmaToggle,
  FigmaThemeToggle,
  FigmaModeToggle,
  FigmaInput,
  FigmaPromptInput,
  FigmaTooltip,
  FigmaTreeItem,
  IndentGuide,
} from "./primitives";

export type {
  FigmaIconProps,
  FigmaIconSize,
  FigmaButtonProps,
  FigmaButtonVariant,
  FigmaButtonSize,
  FigmaToggleProps,
  FigmaThemeToggleProps,
  FigmaModeToggleProps,
  FigmaInputProps,
  FigmaPromptInputProps,
  FigmaTooltipProps,
  FigmaTooltipPosition,
  FigmaTreeItemProps,
  TreeItemData,
  IndentGuideProps,
} from "./primitives";
