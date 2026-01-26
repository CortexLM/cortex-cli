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
  lazy,
  Suspense,
} from "solid-js";
import { getCurrentWindow } from "@tauri-apps/api/window";

// Figma Components
import FigmaTitleBar from "./FigmaTitleBar";
import FigmaActivityBar from "./FigmaActivityBar";
import FigmaChatPanel, { ChatPanelState, ChatMessage } from "./FigmaChatPanel";
import FigmaStatusBar from "./FigmaStatusBar";

// Existing Components
import { MenuBar } from "@/components/MenuBar";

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
    mode: (localStorage.getItem(STORAGE_KEYS.mode) as ViewMode) || "vibe",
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
  
  // Chat state
  const [chatMessages, setChatMessages] = createSignal<ChatMessage[]>([]);
  const [chatInput, setChatInput] = createSignal("");
  const [isChatProcessing, setIsChatProcessing] = createSignal(false);
  
  // Menu state
  const [isMenuOpen, setIsMenuOpen] = createSignal(false);
  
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

  // Navigation handlers
  const handleNavItemClick = (id: string) => {
    const tabId = id as SidebarTab;
    
    if (tabId === "factory") {
      // Factory is full-screen mode
      setMode("ide");
      setSidebarTab("factory");
      setSidebarCollapsed(false);
      return;
    }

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
  const handleChatSubmit = (value: string) => {
    if (!value.trim()) return;
    
    // Add user message
    setChatMessages(prev => [...prev, {
      id: crypto.randomUUID(),
      type: "user" as const,
      content: value,
    }]);
    
    setChatInput("");
    setIsChatProcessing(true);
    
    // Dispatch to agent system
    window.dispatchEvent(new CustomEvent("agent:message", {
      detail: { message: value }
    }));
  };

  // Styles
  const rootStyle = (): JSX.CSSProperties => ({
    display: "flex",
    "flex-direction": "column",
    width: "100vw",
    height: "100vh",
    background: "var(--figma-bg-primary, #0D0D0D)",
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
  // Figma: x:60, y:69, 317×882px - 12px gap from ActivityBar (40px wide at x:8)
  const sidebarStyle = (): JSX.CSSProperties => ({
    width: sidebarCollapsed() ? "0" : `${sidebarWidth()}px`,
    height: "calc(100% - 16px)", // Approx 882px in 966-53-28=885px main area
    margin: "8px 0 8px 12px", // 12px left gap from ActivityBar (Figma: 60 - 48 = 12)
    "flex-shrink": "0",
    overflow: "hidden",
    transition: isResizing() ? "none" : "width 150ms ease, opacity 150ms ease",
    background: "var(--figma-bg-secondary, #1A1A1A)",
    "border-radius": "var(--figma-radius-lg, 12px)",
    "border": "1px solid var(--figma-border-default, rgba(255,255,255,0.1))",
    opacity: sidebarCollapsed() ? "0" : "1",
  });

  // Editor/Content as "card" style per Figma design (Rectangle 23504)
  // Figma: x:389, y:69, 1146×882px - 12px gap from sidebar
  const editorContainerStyle = (): JSX.CSSProperties => ({
    flex: "1",
    display: "flex",
    "flex-direction": "column",
    overflow: "hidden",
    "min-width": "0",
    height: "calc(100% - 16px)",
    margin: "8px 8px 8px 12px", // 12px left gap from sidebar
    background: "var(--figma-bg-secondary, #1A1A1A)",
    "border-radius": "var(--figma-radius-lg, 12px)",
    "border": "1px solid var(--figma-border-default, rgba(255,255,255,0.1))",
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
        onMenuClick={() => setIsMenuOpen(!isMenuOpen())}
      />

      {/* MenuBar - Shows when hamburger menu is clicked */}
      <Show when={isMenuOpen()}>
        <div 
          style={{
            position: "fixed",
            top: "53px",
            left: "179px", // Aligned with breadcrumbs
            "z-index": "2500",
            background: "#1A1A1A",
            "border-radius": "8px",
            border: "1px solid rgba(255,255,255,0.1)",
            padding: "8px 0",
            "box-shadow": "0 4px 16px rgba(0,0,0,0.4)",
          }}
          onClick={(e) => e.stopPropagation()}
        >
          <MenuBar />
        </div>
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
          onClick={() => setIsMenuOpen(false)}
        />
      </Show>

      {/* Main Content Area - Activity Bar + Content + StatusBar always visible */}
      <main style={mainStyle()}>
        {/* Activity Bar - 40px width, ALWAYS visible */}
        <FigmaActivityBar
          activeId={mode() === "vibe" ? "home" : (sidebarCollapsed() ? null : sidebarTab())}
          onItemClick={handleNavItemClick}
        />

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

          {/* Main Content: Vibe Chat (Home) or IDE Editor */}
          <Show
            when={mode() === "ide"}
            fallback={
              // Vibe Mode: Full-screen chat centered
              <div style={{
                flex: "1",
                display: "flex",
                "flex-direction": "column",
                overflow: "hidden",
                position: "relative",
              }}>
                <FigmaChatPanel
                  state="home"
                  messages={chatMessages()}
                  inputValue={chatInput()}
                  onInputChange={setChatInput}
                  onSubmit={handleChatSubmit}
                  isProcessing={isChatProcessing()}
                  modelName="Claude 3.5 Sonnet"
                />
              </div>
            }
          >
            {/* IDE Mode: Editor */}
            <div style={editorContainerStyle()}>
              <Suspense fallback={
                <div style={{
                  flex: "1",
                  display: "flex",
                  "align-items": "center",
                  "justify-content": "center",
                  background: "var(--figma-bg-primary, #0D0D0D)",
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
          </Show>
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

      {/* Status Bar - 28px height, ALWAYS visible */}
      <FigmaStatusBar
        projectType="docker"
        projectName={projectName()}
      />

      {/* Route children (dialogs, modals, pages) - only rendered in IDE mode, or always for dialogs */}
      <Show when={mode() === "ide"}>
        {props.children}
      </Show>
    </div>
  );
}

export default FigmaDesktopLayout;
