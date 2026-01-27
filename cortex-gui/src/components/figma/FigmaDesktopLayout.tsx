/**
 * FigmaDesktopLayout - Production layout connecting Figma components to Cortex contexts
 * 
 * This replaces the old Layout.tsx with pixel-perfect Figma design implementation.
 * Connects to: EditorContext, SDKContext, TerminalsContext, SettingsContext, etc.
 */

import {
  JSX,
  ParentProps,
  createSignal,
  createEffect,
  createMemo,
  onMount,
  onCleanup,
  Show,
  For,
  lazy,
  Suspense,
} from "solid-js";
import { getCurrentWindow } from "@tauri-apps/api/window";

// Figma Components
import FigmaTitleBar from "./FigmaTitleBar";
import FigmaActivityBar from "./FigmaActivityBar";
import FigmaChatPanel, { ChatPanelState, ChatMessage } from "./FigmaChatPanel";
// FigmaStatusBar removed

// Existing Contexts
import { useEditor } from "@/context/EditorContext";
import { useSDK } from "@/context/SDKContext";

// Lazy load heavy panels
const GitPanel = lazy(() => import("@/components/git/GitPanel").then(m => ({ default: m.GitPanel })));
const ExtensionsPanel = lazy(() => import("@/components/extensions").then(m => ({ default: m.ExtensionsPanel })));
const SearchSidebar = lazy(() => import("@/components/SearchSidebar").then(m => ({ default: m.SearchSidebar })));
const DebuggerPanel = lazy(() => import("@/components/debugger/DebuggerPanel").then(m => ({ default: m.DebuggerPanel })));
const AgentPanel = lazy(() => import("@/components/ai/AgentPanel").then(m => ({ default: m.AgentPanel })));
const AgentFactory = lazy(() => import("@/components/factory/AgentFactory").then(m => ({ default: m.AgentFactory })));

// Monaco editor wrapper
const EditorPanel = lazy(() => import("@/components/editor/EditorPanel").then(m => ({ default: m.EditorPanel })));

// Real file explorer
const RealFileExplorer = lazy(() => import("@/components/FileExplorer").then(m => ({ default: m.FileExplorer })));

// ============================================================================
// Types
// ============================================================================

type SidebarTab = "files" | "search" | "git" | "debug" | "extensions" | "agents" | "factory";
type ViewMode = "vibe" | "ide";

interface LayoutState {
  mode: ViewMode;
  sidebarTab: SidebarTab;
  sidebarCollapsed: boolean;
  sidebarWidth: number;
  chatState: ChatPanelState;
  isDarkMode: boolean;
}

// Storage keys
const STORAGE_KEYS = {
  mode: "figma_layout_mode",
  sidebarTab: "figma_layout_sidebar_tab",
  sidebarCollapsed: "figma_layout_sidebar_collapsed",
  sidebarWidth: "figma_layout_sidebar_width",
  chatState: "figma_layout_chat_state",
} as const;

// ============================================================================
// Layout State Persistence
// ============================================================================

function loadLayoutState(): LayoutState {
  return {
    mode: (localStorage.getItem(STORAGE_KEYS.mode) as ViewMode) || "ide", // Default to IDE mode with ActivityBar visible
    sidebarTab: (localStorage.getItem(STORAGE_KEYS.sidebarTab) as SidebarTab) || "files",
    sidebarCollapsed: localStorage.getItem(STORAGE_KEYS.sidebarCollapsed) === "true",
    sidebarWidth: parseInt(localStorage.getItem(STORAGE_KEYS.sidebarWidth) || "317", 10),
    chatState: (localStorage.getItem(STORAGE_KEYS.chatState) as ChatPanelState) || "minimized",
    isDarkMode: true, // Always dark for Figma design
  };
}

function saveLayoutState(state: Partial<LayoutState>): void {
  if (state.mode !== undefined) localStorage.setItem(STORAGE_KEYS.mode, state.mode);
  if (state.sidebarTab !== undefined) localStorage.setItem(STORAGE_KEYS.sidebarTab, state.sidebarTab);
  if (state.sidebarCollapsed !== undefined) localStorage.setItem(STORAGE_KEYS.sidebarCollapsed, String(state.sidebarCollapsed));
  if (state.sidebarWidth !== undefined) localStorage.setItem(STORAGE_KEYS.sidebarWidth, String(state.sidebarWidth));
  if (state.chatState !== undefined) localStorage.setItem(STORAGE_KEYS.chatState, state.chatState);
}

// ============================================================================
// Sidebar Panel Skeleton
// ============================================================================

function SidebarSkeleton() {
  return (
    <div style={{
      flex: "1",
      display: "flex",
      "align-items": "center",
      "justify-content": "center",
      color: "var(--figma-text-muted, #808080)",
    }}>
      <div style={{
        width: "24px",
        height: "24px",
        border: "2px solid currentColor",
        "border-top-color": "transparent",
        "border-radius": "50%",
        animation: "spin 0.8s linear infinite",
      }} />
    </div>
  );
}

// ============================================================================
// Figma Menu Dropdown - Hamburger menu with Figma theme styling
// ============================================================================

interface FigmaMenuDropdownProps {
  onClose: () => void;
  activeMenu?: string | null;
  onMenuChange?: (menu: string | null) => void;
}

interface MenuItem {
  label: string;
  shortcut?: string;
  action?: () => void;
  separator?: boolean;
  icon?: string;
}

function FigmaMenuDropdown(props: FigmaMenuDropdownProps) {
  // Use external activeMenu if provided, otherwise use local state
  const [localActiveMenu, setLocalActiveMenu] = createSignal<string | null>(props.activeMenu || null);
  const activeMenu = () => props.activeMenu !== undefined ? props.activeMenu : localActiveMenu();
  const setActiveMenu = (menu: string | null) => {
    if (props.onMenuChange) {
      props.onMenuChange(menu);
    } else {
      setLocalActiveMenu(menu);
    }
  };
  
  // Menu structure matching VS Code/IDE layout
  const menus: { label: string; items: MenuItem[] }[] = [
    {
      label: "File",
      items: [
        { label: "New File", shortcut: "Ctrl+N", action: () => window.dispatchEvent(new CustomEvent("file:new")) },
        { label: "New Window", shortcut: "Ctrl+Shift+N", action: () => window.dispatchEvent(new CustomEvent("window:new")) },
        { separator: true, label: "" },
        { label: "Open File...", shortcut: "Ctrl+O", action: () => window.dispatchEvent(new CustomEvent("file:open")) },
        { label: "Open Folder...", shortcut: "Ctrl+K Ctrl+O", action: () => window.dispatchEvent(new CustomEvent("folder:open")) },
        { separator: true, label: "" },
        { label: "Save", shortcut: "Ctrl+S", action: () => window.dispatchEvent(new CustomEvent("file:save")) },
        { label: "Save As...", shortcut: "Ctrl+Shift+S", action: () => window.dispatchEvent(new CustomEvent("file:save-as")) },
        { label: "Save All", shortcut: "Ctrl+K S", action: () => window.dispatchEvent(new CustomEvent("file:save-all")) },
        { separator: true, label: "" },
        { label: "Close", shortcut: "Ctrl+W", action: () => window.dispatchEvent(new CustomEvent("file:close")) },
        { label: "Close Folder", action: () => window.dispatchEvent(new CustomEvent("folder:close")) },
      ],
    },
    {
      label: "Edit",
      items: [
        { label: "Undo", shortcut: "Ctrl+Z", action: () => window.dispatchEvent(new CustomEvent("edit:undo")) },
        { label: "Redo", shortcut: "Ctrl+Shift+Z", action: () => window.dispatchEvent(new CustomEvent("edit:redo")) },
        { separator: true, label: "" },
        { label: "Cut", shortcut: "Ctrl+X", action: () => window.dispatchEvent(new CustomEvent("edit:cut")) },
        { label: "Copy", shortcut: "Ctrl+C", action: () => window.dispatchEvent(new CustomEvent("edit:copy")) },
        { label: "Paste", shortcut: "Ctrl+V", action: () => window.dispatchEvent(new CustomEvent("edit:paste")) },
        { separator: true, label: "" },
        { label: "Find", shortcut: "Ctrl+F", action: () => window.dispatchEvent(new CustomEvent("edit:find")) },
        { label: "Replace", shortcut: "Ctrl+H", action: () => window.dispatchEvent(new CustomEvent("edit:replace")) },
        { label: "Find in Files", shortcut: "Ctrl+Shift+F", action: () => window.dispatchEvent(new CustomEvent("search:find-in-files")) },
      ],
    },
    {
      label: "Selection",
      items: [
        { label: "Select All", shortcut: "Ctrl+A", action: () => window.dispatchEvent(new CustomEvent("selection:select-all")) },
        { label: "Expand Selection", shortcut: "Shift+Alt+→", action: () => window.dispatchEvent(new CustomEvent("selection:expand")) },
        { label: "Shrink Selection", shortcut: "Shift+Alt+←", action: () => window.dispatchEvent(new CustomEvent("selection:shrink")) },
        { separator: true, label: "" },
        { label: "Copy Line Up", shortcut: "Shift+Alt+↑", action: () => window.dispatchEvent(new CustomEvent("selection:copy-line-up")) },
        { label: "Copy Line Down", shortcut: "Shift+Alt+↓", action: () => window.dispatchEvent(new CustomEvent("selection:copy-line-down")) },
        { label: "Move Line Up", shortcut: "Alt+↑", action: () => window.dispatchEvent(new CustomEvent("selection:move-line-up")) },
        { label: "Move Line Down", shortcut: "Alt+↓", action: () => window.dispatchEvent(new CustomEvent("selection:move-line-down")) },
      ],
    },
    {
      label: "View",
      items: [
        { label: "Command Palette...", shortcut: "Ctrl+Shift+P", action: () => window.dispatchEvent(new CustomEvent("command-palette:open")) },
        { label: "Quick Open...", shortcut: "Ctrl+P", action: () => window.dispatchEvent(new CustomEvent("quick-open:show")) },
        { separator: true, label: "" },
        { label: "Explorer", shortcut: "Ctrl+Shift+E", action: () => window.dispatchEvent(new CustomEvent("view:explorer")) },
        { label: "Search", shortcut: "Ctrl+Shift+F", action: () => window.dispatchEvent(new CustomEvent("view:search")) },
        { label: "Source Control", shortcut: "Ctrl+Shift+G", action: () => window.dispatchEvent(new CustomEvent("view:git")) },
        { label: "Extensions", shortcut: "Ctrl+Shift+X", action: () => window.dispatchEvent(new CustomEvent("view:extensions")) },
        { separator: true, label: "" },
        { label: "Terminal", shortcut: "Ctrl+`", action: () => window.dispatchEvent(new CustomEvent("terminal:toggle")) },
        { label: "Toggle Sidebar", shortcut: "Ctrl+B", action: () => window.dispatchEvent(new CustomEvent("sidebar:toggle")) },
      ],
    },
    {
      label: "Go",
      items: [
        { label: "Go to File...", shortcut: "Ctrl+P", action: () => window.dispatchEvent(new CustomEvent("goto:file")) },
        { label: "Go to Symbol...", shortcut: "Ctrl+Shift+O", action: () => window.dispatchEvent(new CustomEvent("goto:symbol")) },
        { label: "Go to Line...", shortcut: "Ctrl+G", action: () => window.dispatchEvent(new CustomEvent("goto:line")) },
        { separator: true, label: "" },
        { label: "Go to Definition", shortcut: "F12", action: () => window.dispatchEvent(new CustomEvent("goto:definition")) },
        { label: "Go to References", shortcut: "Shift+F12", action: () => window.dispatchEvent(new CustomEvent("goto:references")) },
        { separator: true, label: "" },
        { label: "Go Back", shortcut: "Alt+←", action: () => window.dispatchEvent(new CustomEvent("goto:back")) },
        { label: "Go Forward", shortcut: "Alt+→", action: () => window.dispatchEvent(new CustomEvent("goto:forward")) },
      ],
    },
    {
      label: "Terminal",
      items: [
        { label: "New Terminal", shortcut: "Ctrl+Shift+`", action: () => window.dispatchEvent(new CustomEvent("terminal:new")) },
        { label: "Split Terminal", action: () => window.dispatchEvent(new CustomEvent("terminal:split")) },
        { separator: true, label: "" },
        { label: "Run Task...", action: () => window.dispatchEvent(new CustomEvent("task:run")) },
        { label: "Run Build Task", shortcut: "Ctrl+Shift+B", action: () => window.dispatchEvent(new CustomEvent("task:build")) },
      ],
    },
    {
      label: "Help",
      items: [
        { label: "Welcome", action: () => window.dispatchEvent(new CustomEvent("help:welcome")) },
        { label: "Documentation", action: () => window.dispatchEvent(new CustomEvent("help:docs")) },
        { label: "Release Notes", action: () => window.dispatchEvent(new CustomEvent("help:release-notes")) },
        { separator: true, label: "" },
        { label: "Keyboard Shortcuts", shortcut: "Ctrl+K Ctrl+S", action: () => window.dispatchEvent(new CustomEvent("help:keybindings")) },
        { separator: true, label: "" },
        { label: "About", action: () => window.dispatchEvent(new CustomEvent("help:about")) },
      ],
    },
  ];

  const handleMenuClick = (label: string) => {
    if (activeMenu() === label) {
      setActiveMenu(null);
    } else {
      setActiveMenu(label);
    }
  };

  const handleItemClick = (item: MenuItem) => {
    if (item.action) {
      item.action();
      props.onClose();
    }
  };

  return (
    <>
      {/* Backdrop to close menu */}
      <div 
        style={{
          position: "fixed",
          top: "0",
          left: "0",
          right: "0",
          bottom: "0",
          "z-index": "2400",
        }}
        onClick={props.onClose}
      />
      
      {/* Menu Container - styled with Figma theme */}
      <div 
        style={{
          position: "fixed",
          top: "53px",
          left: "143px", // Aligned with hamburger menu position
          "z-index": "2500",
          display: "flex",
          "align-items": "flex-start",
          gap: "2px",
          background: "var(--figma-bg-secondary, #1A1A1A)",
          "border-radius": "var(--figma-radius-md, 8px)",
          border: "1px solid var(--figma-border-default, rgba(255,255,255,0.1))",
          padding: "6px",
          "box-shadow": "0 4px 24px rgba(0,0,0,0.5)",
        }}
        onClick={(e) => e.stopPropagation()}
      >
        {/* Menu Bar Items */}
        <For each={menus}>
          {(menu) => (
            <div style={{ position: "relative" }}>
              <button
                onClick={() => handleMenuClick(menu.label)}
                style={{
                  height: "28px",
                  padding: "0 12px",
                  "font-size": "13px",
                  "font-family": "var(--figma-font-sans, Inter, sans-serif)",
                  "font-weight": "400",
                  color: activeMenu() === menu.label 
                    ? "var(--figma-accent-primary, #BFFF00)" 
                    : "var(--figma-text-secondary, #A0A0A0)",
                  background: activeMenu() === menu.label 
                    ? "rgba(191, 255, 0, 0.1)" 
                    : "transparent",
                  border: "none",
                  "border-radius": "var(--figma-radius-sm, 6px)",
                  cursor: "pointer",
                  transition: "all 100ms ease",
                  "white-space": "nowrap",
                }}
                onMouseEnter={(e) => {
                  if (activeMenu() !== menu.label) {
                    (e.currentTarget as HTMLElement).style.color = "var(--figma-text-primary, #FFFFFF)";
                    (e.currentTarget as HTMLElement).style.background = "rgba(255,255,255,0.05)";
                  }
                  // If any menu is open, switch to this one on hover
                  if (activeMenu() !== null) {
                    setActiveMenu(menu.label);
                  }
                }}
                onMouseLeave={(e) => {
                  if (activeMenu() !== menu.label) {
                    (e.currentTarget as HTMLElement).style.color = "var(--figma-text-secondary, #A0A0A0)";
                    (e.currentTarget as HTMLElement).style.background = "transparent";
                  }
                }}
              >
                {menu.label}
              </button>
              
              {/* Dropdown Menu */}
              <Show when={activeMenu() === menu.label}>
                <div
                  style={{
                    position: "absolute",
                    top: "calc(100% + 4px)",
                    left: "0",
                    "min-width": "220px",
                    background: "var(--figma-bg-secondary, #1A1A1A)",
                    "border-radius": "var(--figma-radius-md, 8px)",
                    border: "1px solid var(--figma-border-default, rgba(255,255,255,0.1))",
                    padding: "6px 0",
                    "box-shadow": "0 8px 32px rgba(0,0,0,0.5)",
                    "z-index": "1",
                  }}
                >
                  <For each={menu.items}>
                    {(item) => (
                      <Show
                        when={!item.separator}
                        fallback={
                          <div 
                            style={{ 
                              height: "1px", 
                              background: "var(--figma-border-default, rgba(255,255,255,0.1))",
                              margin: "6px 0",
                            }} 
                          />
                        }
                      >
                        <button
                          onClick={() => handleItemClick(item)}
                          style={{
                            width: "100%",
                            display: "flex",
                            "align-items": "center",
                            "justify-content": "space-between",
                            height: "28px",
                            padding: "0 12px",
                            "font-size": "13px",
                            "font-family": "var(--figma-font-sans, Inter, sans-serif)",
                            "font-weight": "400",
                            color: "var(--figma-text-secondary, #A0A0A0)",
                            background: "transparent",
                            border: "none",
                            cursor: "pointer",
                            transition: "all 100ms ease",
                            "text-align": "left",
                          }}
                          onMouseEnter={(e) => {
                            (e.currentTarget as HTMLElement).style.color = "var(--figma-text-primary, #FFFFFF)";
                            (e.currentTarget as HTMLElement).style.background = "rgba(191, 255, 0, 0.1)";
                          }}
                          onMouseLeave={(e) => {
                            (e.currentTarget as HTMLElement).style.color = "var(--figma-text-secondary, #A0A0A0)";
                            (e.currentTarget as HTMLElement).style.background = "transparent";
                          }}
                        >
                          <span>{item.label}</span>
                          <Show when={item.shortcut}>
                            <span 
                              style={{ 
                                "font-size": "11px",
                                color: "var(--figma-text-muted, #808080)",
                                "font-family": "ui-monospace, SFMono-Regular, 'SF Mono', Menlo, Monaco, Consolas, monospace",
                              }}
                            >
                              {item.shortcut}
                            </span>
                          </Show>
                        </button>
                      </Show>
                    )}
                  </For>
                </div>
              </Show>
            </div>
          )}
        </For>
      </div>
    </>
  );
}

// ============================================================================
// Main Layout Component
// ============================================================================

export function FigmaDesktopLayout(props: ParentProps) {
  // Contexts
  const editor = useEditor();
  const sdk = useSDK();
  
  // Layout state
  const initialState = loadLayoutState();
  const [mode, setMode] = createSignal<ViewMode>(initialState.mode);
  const [sidebarTab, setSidebarTab] = createSignal<SidebarTab>(initialState.sidebarTab);
  const [sidebarCollapsed, setSidebarCollapsed] = createSignal(initialState.sidebarCollapsed);
  const [sidebarWidth, setSidebarWidth] = createSignal(initialState.sidebarWidth);
  const [chatState, setChatState] = createSignal<ChatPanelState>(initialState.chatState);
  const [isResizing, setIsResizing] = createSignal(false);
  
  // Chat state - connected to SDK
  const [chatInput, setChatInput] = createSignal("");
  
  // Derive chat messages from SDK state
  const chatMessages = createMemo((): ChatMessage[] => {
    // Use messages from SDK state directly
    const messages = sdk.state.messages;
    if (!messages || messages.length === 0) return [];
    
    return messages.map((msg) => {
      // Extract text content from message parts
      const textContent = msg.parts
        .filter((part): part is { type: "text"; content: string } => part.type === "text")
        .map(part => part.content)
        .join("\n");
      
      return {
        id: msg.id,
        type: msg.role === "user" ? "user" as const : "agent" as const,
        content: textContent || "",
        timestamp: msg.timestamp ? new Date(msg.timestamp) : undefined,
      };
    });
  });
  
  // Derive processing state from SDK
  const isChatProcessing = () => sdk.state.isStreaming;
  
  // Menu state
  const [isMenuOpen, setIsMenuOpen] = createSignal(false);
  const [activeMenuLabel, setActiveMenuLabel] = createSignal<string | null>(null);
  
  // Tauri window
  let appWindow: Awaited<ReturnType<typeof getCurrentWindow>> | null = null;

  // Derived state
  const projectPath = createMemo(() => sdk.state.config.cwd || null);
  const projectName = createMemo(() => {
    const path = projectPath();
    if (!path || path === ".") return "Cortex";
    return path.replace(/\\/g, "/").split("/").pop() || "Cortex";
  });

  // Current file info for status bar
  const activeFile = createMemo(() => 
    editor.state.openFiles.find(f => f.id === editor.state.activeFileId)
  );

  // Save state on changes
  createEffect(() => {
    saveLayoutState({
      mode: mode(),
      sidebarTab: sidebarTab(),
      sidebarCollapsed: sidebarCollapsed(),
      sidebarWidth: sidebarWidth(),
      chatState: chatState(),
    });
  });

  // Window management
  onMount(async () => {
    try {
      appWindow = await getCurrentWindow();
    } catch {
      // Not in Tauri context
    }

    // Listen for mode change events
    const handleModeChange = (e: CustomEvent<{ mode: ViewMode }>) => {
      setMode(e.detail.mode);
    };
    window.addEventListener("viewmode:change", handleModeChange as EventListener);

    // Listen for chat toggle
    const handleChatToggle = () => {
      setChatState(prev => prev === "expanded" ? "minimized" : "expanded");
    };
    window.addEventListener("chat:toggle", handleChatToggle);

    onCleanup(() => {
      window.removeEventListener("viewmode:change", handleModeChange as EventListener);
      window.removeEventListener("chat:toggle", handleChatToggle);
    });
  });

  // Window control handlers
  const handleMinimize = async () => {
    if (appWindow) await appWindow.minimize();
  };

  const handleMaximize = async () => {
    if (appWindow) {
      const isMax = await appWindow.isMaximized();
      if (isMax) {
        await appWindow.unmaximize();
      } else {
        await appWindow.maximize();
      }
    }
  };

  const handleClose = async () => {
    if (appWindow) await appWindow.close();
  };

  // Mode change handler
  const handleModeChange = (newMode: ViewMode) => {
    setMode(newMode);
    if (newMode === "vibe") {
      setChatState("home");
    } else {
      setChatState("minimized");
    }
  };

  // Navigation handlers (ActivityBar is only visible in IDE mode)
  const handleNavItemClick = (id: string) => {
    // Handle special actions
    if (id === "home") {
      // Switch to Vibe mode
      setMode("vibe");
      setChatState("home");
      return;
    }
    
    if (id === "new") {
      // Dispatch new file event
      window.dispatchEvent(new CustomEvent("file:new"));
      return;
    }

    const tabId = id as SidebarTab;
    
    if (tabId === "factory") {
      // Factory is full-screen mode
      setSidebarTab("factory");
      setSidebarCollapsed(false);
      return;
    }

    // For sidebar tabs (files, git, debug, extensions, agents, etc.)
    if (sidebarCollapsed()) {
      setSidebarCollapsed(false);
      setSidebarTab(tabId);
    } else if (sidebarTab() === tabId) {
      setSidebarCollapsed(true);
    } else {
      setSidebarTab(tabId);
    }
  };

  // File selection handler
  const handleFileSelect = (filePath: string) => {
    editor.openFile(filePath);
  };

  // Chat handlers
  const handleChatSubmit = async (value: string) => {
    if (!value.trim()) return;
    
    // Send message via SDK
    try {
      await sdk.sendMessage(value);
      setChatInput("");
      
      // Switch to expanded state to show messages
      if (mode() === "vibe") {
        // Stay in vibe mode but messages will show
      } else {
        setChatState("expanded");
      }
    } catch (e) {
      console.error("[FigmaDesktopLayout] Failed to send message:", e);
    }
  };

  // Styles
  const rootStyle = (): JSX.CSSProperties => ({
    display: "flex",
    "flex-direction": "column",
    width: "100vw",
    height: "100vh",
    background: "var(--figma-bg-primary, #131217)",
    overflow: "hidden",
    "font-family": "var(--figma-font-sans, Inter, sans-serif)",
    color: "var(--figma-text-primary, #FFFFFF)",
  });

  const mainStyle = (): JSX.CSSProperties => ({
    display: "flex",
    flex: "1",
    overflow: "hidden",
    position: "relative",
  });

  const contentStyle = (): JSX.CSSProperties => ({
    display: "flex",
    flex: "1",
    overflow: "hidden",
  });

  // Sidebar as "card" style per Figma design (Rectangle 23503)
  // Figma: x:60, y:69, 317×882px
  // Gap calculation: x:60 - (ActivityBar x:8 + width:40) = 12px gap
  const sidebarStyle = (): JSX.CSSProperties => ({
    width: sidebarCollapsed() ? "0" : `${sidebarWidth()}px`,
    height: "calc(100% - 16px)", // Full height minus top/bottom margins
    "margin-top": "8px",
    "margin-bottom": "8px",
    "margin-left": "12px", // 12px gap from ActivityBar
    "flex-shrink": "0",
    overflow: "hidden",
    transition: isResizing() ? "none" : "width 150ms ease, opacity 150ms ease",
    background: "var(--figma-bg-secondary, #1A1A1A)",
    "border-radius": "12px",
    border: "1px solid var(--figma-border-default, rgba(255,255,255,0.1))",
    opacity: sidebarCollapsed() ? "0" : "1",
    display: "flex",
    "flex-direction": "column",
  });

  // Editor/Content as "card" style per Figma design (Rectangle 23504)
  // Figma: x:389, y:69, 1146×882px
  // Gap calculation: x:389 - (Sidebar x:60 + width:317) = 12px gap
  const editorContainerStyle = (): JSX.CSSProperties => ({
    flex: "1",
    display: "flex",
    "flex-direction": "column",
    overflow: "hidden",
    "min-width": "0",
    height: "calc(100% - 16px)",
    "margin-top": "8px",
    "margin-bottom": "8px",
    "margin-left": "12px", // 12px gap from sidebar
    "margin-right": "8px", // 8px from right edge
    background: "var(--figma-bg-secondary, #1A1A1A)",
    "border-radius": "12px",
    border: "1px solid var(--figma-border-default, rgba(255,255,255,0.1))",
  });

  return (
    <div style={rootStyle()}>
      {/* Title Bar - 53px height (Figma exact) */}
      <FigmaTitleBar
        appName={projectName()}
        currentPage={activeFile()?.name || "Home"}
        isDraft={activeFile()?.modified}
        mode={mode()}
        onModeChange={handleModeChange}
        isDarkMode={true}
        onMinimize={handleMinimize}
        onMaximize={handleMaximize}
        onClose={handleClose}
        isMenuOpen={isMenuOpen()}
        onMenuToggle={() => setIsMenuOpen(!isMenuOpen())}
        activeMenu={activeMenuLabel()}
        onMenuSelect={setActiveMenuLabel}
      />

      {/* Main Content Area - Activity Bar + Content + StatusBar always visible */}
      <main style={mainStyle()}>
        {/* Activity Bar - 40px width, only in IDE mode */}
        <Show when={mode() === "ide"}>
          <FigmaActivityBar
            activeId={sidebarCollapsed() ? null : sidebarTab()}
            onItemClick={handleNavItemClick}
          />
        </Show>

        {/* Content Area */}
        <div style={contentStyle()}>
          {/* Sidebar - Only in IDE mode */}
          <Show when={mode() === "ide" && !sidebarCollapsed()}>
            <aside style={sidebarStyle()}>
              {/* Sidebar Content based on active tab */}
              <Show when={sidebarTab() === "files"}>
                <Suspense fallback={<SidebarSkeleton />}>
                  <RealFileExplorer
                    rootPath={projectPath()}
                    onFileSelect={handleFileSelect}
                  />
                </Suspense>
              </Show>
              
              <Show when={sidebarTab() === "search"}>
                <Suspense fallback={<SidebarSkeleton />}>
                  <SearchSidebar />
                </Suspense>
              </Show>
              
              <Show when={sidebarTab() === "git"}>
                <Suspense fallback={<SidebarSkeleton />}>
                  <GitPanel />
                </Suspense>
              </Show>
              
              <Show when={sidebarTab() === "debug"}>
                <Suspense fallback={<SidebarSkeleton />}>
                  <DebuggerPanel />
                </Suspense>
              </Show>
              
              <Show when={sidebarTab() === "extensions"}>
                <Suspense fallback={<SidebarSkeleton />}>
                  <ExtensionsPanel />
                </Suspense>
              </Show>
              
              <Show when={sidebarTab() === "agents"}>
                <Suspense fallback={<SidebarSkeleton />}>
                  <AgentPanel />
                </Suspense>
              </Show>
              
              <Show when={sidebarTab() === "factory"}>
                <Suspense fallback={<SidebarSkeleton />}>
                  <AgentFactory />
                </Suspense>
              </Show>
            </aside>

            {/* Resize Handle */}
            <div
              style={{
                width: "4px",
                cursor: "col-resize",
                background: "transparent",
                transition: "background 150ms",
              }}
              onMouseDown={(e) => {
                e.preventDefault();
                setIsResizing(true);
                const startX = e.clientX;
                const startWidth = sidebarWidth();
                
                const onMouseMove = (e: MouseEvent) => {
                  const delta = startX - e.clientX;
                  setSidebarWidth(Math.max(200, Math.min(600, startWidth - delta)));
                };
                
                const onMouseUp = () => {
                  setIsResizing(false);
                  document.removeEventListener("mousemove", onMouseMove);
                  document.removeEventListener("mouseup", onMouseUp);
                };
                
                document.addEventListener("mousemove", onMouseMove);
                document.addEventListener("mouseup", onMouseUp);
              }}
              onMouseEnter={(e) => {
                (e.currentTarget as HTMLElement).style.background = "var(--figma-accent-primary, #BFFF00)";
              }}
              onMouseLeave={(e) => {
                (e.currentTarget as HTMLElement).style.background = "transparent";
              }}
            />
          </Show>

          {/* Main Content: Editor (always shown) */}
          <div style={editorContainerStyle()}>
              <Suspense fallback={
                <div style={{
                  flex: "1",
                  display: "flex",
                  "align-items": "center",
                  "justify-content": "center",
                  background: "var(--figma-bg-primary, #131217)",
                }}>
                  <div style={{
                    width: "32px",
                    height: "32px",
                    border: "2px solid var(--figma-text-muted)",
                    "border-top-color": "var(--figma-accent-primary, #BFFF00)",
                    "border-radius": "50%",
                    animation: "spin 0.8s linear infinite",
                  }} />
                </div>
              }>
                <EditorPanel />
              </Suspense>
          </div>
        </div>

        {/* Chat Panel Overlay (IDE mode only, minimized/expanded) */}
        <Show when={mode() === "ide" && chatState() !== "home"}>
          <FigmaChatPanel
            state={chatState()}
            messages={chatMessages()}
            inputValue={chatInput()}
            onInputChange={setChatInput}
            onSubmit={handleChatSubmit}
            isProcessing={isChatProcessing()}
            modelName="Claude 3.5 Sonnet"
            style={{
              position: "absolute",
              right: "16px",
              bottom: "44px",
              "z-index": "100",
            }}
          />
        </Show>
      </main>

      {/* Route children (dialogs, modals, pages) - only rendered in IDE mode, or always for dialogs */}
      <Show when={mode() === "ide"}>
        {props.children}
      </Show>
    </div>
  );
}

export default FigmaDesktopLayout;
