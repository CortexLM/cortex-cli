/**
 * Cortex UI Design System Components
 * 
 * Pixel-perfect implementations of Figma designs for Cortex GUI
 * Theme: Dark mode with Lime (#BFFF00) accent
 * 
 * Usage:
 *   import { CortexLayout, CortexTitleBar, ... } from '@/components/cortex';
 */

// Main Layout
export { CortexLayout, default as CortexLayoutDefault } from "./cortexLayout";
export type { CortexLayoutProps } from "./cortexLayout";

// Desktop Layout (production - connected to contexts)
export { CortexDesktopLayout, default as CortexDesktopLayoutDefault } from "./cortexDesktopLayout";

// Core Components
export { CortexTitleBar, default as CortexTitleBarDefault } from "./cortexTitleBar";
export type { CortexTitleBarProps } from "./cortexTitleBar";

export { CortexActivityBar, default as CortexActivityBarDefault } from "./cortexActivityBar";
export type { CortexActivityBarProps, ActivityBarItem } from "./cortexActivityBar";

export { CortexFileExplorer, default as CortexFileExplorerDefault } from "./cortexFileExplorer";
export type { CortexFileExplorerProps } from "./cortexFileExplorer";

export { CortexCodeEditor, default as CortexCodeEditorDefault } from "./cortexCodeEditor";
export type { CortexCodeEditorProps, EditorTab } from "./cortexCodeEditor";

export { CortexEditorTabs, default as CortexEditorTabsDefault } from "./cortexEditorTabs";
export type { CortexEditorTabsProps, EditorTab as CortexEditorTab } from "./cortexEditorTabs";

export { CortexChatPanel, default as CortexChatPanelDefault } from "./cortexChatPanel";
export type {
  CortexChatPanelProps,
  ChatPanelState,
  ChatMessage,
  ChatAction,
  ChatProgress,
} from "./cortexChatPanel";

export { CortexStatusBar, default as CortexStatusBarDefault } from "./cortexStatusBar";
export type { CortexStatusBarProps, StatusBarItem } from "./cortexStatusBar";

// Primitives
export {
  CortexIcon,
  CORTEX_ICON_SIZES,
  CortexButton,
  CortexToggle,
  CortexThemeToggle,
  CortexModeToggle,
  CortexInput,
  CortexPromptInput,
  CortexTooltip,
  CortexTreeItem,
  IndentGuide,
} from "./primitives";

export type {
  CortexIconProps,
  CortexIconSize,
  CortexButtonProps,
  CortexButtonVariant,
  CortexButtonSize,
  CortexToggleProps,
  CortexThemeToggleProps,
  CortexModeToggleProps,
  CortexInputProps,
  CortexPromptInputProps,
  CortexTooltipProps,
  CortexTooltipPosition,
  CortexTreeItemProps,
  TreeItemData,
  IndentGuideProps,
} from "./primitives";


