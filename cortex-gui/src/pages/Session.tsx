import { For, Show, createEffect, createMemo, onMount, createSignal, onCleanup } from "solid-js";

import { useSDK, Message, type Attachment } from "@/context/SDKContext";
import { usePlan } from "@/context/PlanContext";
import { useWorkspace } from "@/context/WorkspaceContext";
import { InputArea } from "@/components/Chat/InputArea";
import { ApprovalDialog } from "@/components/ApprovalDialog";
import { SessionTurn } from "@/components/SessionTurn";
import { PlanAgentsPanel } from "@/components/PlanAgentsPanel";
import { SubagentsDialog } from "@/components/ai/SubagentsDialog";
import { ProjectSelectModal } from "@/components/ProjectSelectModal";
import { Icon } from "@/components/ui/Icon";
import { AgentSkeleton } from "@/components/ui/AgentSkeleton";
import { Button, IconButton, Input, Card, Text, Badge } from "@/components/ui";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

// Helper to format relative time
function formatRelativeTime(date: Date): string {
  const now = new Date();
  const diffMs = now.getTime() - date.getTime();
  const diffMins = Math.floor(diffMs / (1000 * 60));
  const diffHours = Math.floor(diffMs / (1000 * 60 * 60));
  const diffDays = Math.floor(diffMs / (1000 * 60 * 60 * 24));
  
  if (diffMins < 1) return "just now";
  if (diffMins < 60) return `${diffMins}m ago`;
  if (diffHours < 24) return `${diffHours}h ago`;
  if (diffDays < 7) return `${diffDays}d ago`;
  return date.toLocaleDateString();
}

// Helper to extract folder name from path
function extractFolderName(path: string): string {
  if (!path || path === ".") return "";
  const parts = path.replace(/\\/g, "/").split("/");
  // Get last 2 parts for context (e.g., "user/project")
  return parts.slice(-2).join("/");
}

// View mode constants
const VIEW_MODE_KEY = "cortex_view_mode";
type ViewMode = "vibe" | "ide";

export default function Session() {
  const { state, connect, loadSession, createSession, deleteSession } = useSDK();
  const { state: planState } = usePlan();
  const workspace = useWorkspace();
  const [showSubagentsDialog, setShowSubagentsDialog] = createSignal(false);
  const [showSwitcher, setShowSwitcher] = createSignal(false);
  const [showAllSessions, setShowAllSessions] = createSignal(false);
  const [logoSize, setLogoSize] = createSignal(12);
const [showCloneDialog, setShowCloneDialog] = createSignal(false);
  const [cloneUrl, setCloneUrl] = createSignal("");
  
  // Project selection modal state
  const [showProjectModal, setShowProjectModal] = createSignal(false);
  const [pendingMessage, setPendingMessage] = createSignal<{ content: string; attachments?: Attachment[] } | null>(null);
  
  // View mode state (synced with MenuBar)
  const [viewMode, setViewMode] = createSignal<ViewMode>(
    (localStorage.getItem(VIEW_MODE_KEY) as ViewMode) || "vibe"
  );
  const isVibeMode = () => viewMode() === "vibe";
  
  // Debug: log when viewMode changes
  createEffect(() => {
    console.log("[Session] viewMode changed to:", viewMode(), "isVibeMode:", isVibeMode());
  });
  
  // Vibe mode right panel state
  type VibePanelTab = "browser" | "agents" | "supabase" | "figma" | null;
  const [activeVibePanel, setActiveVibePanel] = createSignal<VibePanelTab>("browser");
  const [browserUrl, setBrowserUrl] = createSignal("https://example.com");
  const [browserInputUrl, setBrowserInputUrl] = createSignal("https://example.com");
  
  // Webview state for browser panel (using wry via Rust backend)
  let browserWebviewId: string | null = null;
  let browserContainerRef: HTMLDivElement | undefined;
  const [webviewReady, setWebviewReady] = createSignal(false);
  let isCreatingWebview = false;
  
  let scrollRef: HTMLDivElement | undefined;
  let switcherRef: HTMLDivElement | undefined;
  let logoContainerRef: HTMLDivElement | undefined;

let resizeObserver: ResizeObserver | undefined;
  let handleSubagentsEvent: (() => void) | undefined;
  let handleClickOutside: ((e: MouseEvent) => void) | undefined;
  let handleViewModeChange: ((e: CustomEvent<{ mode: ViewMode }>) => void) | undefined;
  let handleNeedProject: ((e: CustomEvent<{ content: string; attachments?: Attachment[] }>) => void) | undefined;

  // Helper to create browser webview via Tauri WebviewWindow
  const createBrowserWebview = async (url?: string) => {
    if (!browserContainerRef || isCreatingWebview) return;
    
    isCreatingWebview = true;
    
    // If webview exists, destroy it first
    if (browserWebviewId) {
      await destroyBrowserWebview();
    }
    
    try {
      const rect = browserContainerRef.getBoundingClientRect();
      // Skip if container is not visible
      if (rect.width < 10 || rect.height < 10) {
        isCreatingWebview = false;
        return;
      }
      
      const id = "browser-panel";
      
      await invoke("browser_create", {
        params: {
          id,
          url: url || browserUrl(),
          x: rect.left,
          y: rect.top,
          width: rect.width,
          height: rect.height,
        }
      });
      
      browserWebviewId = id;
      setWebviewReady(true);
      console.log("[Session] Browser webview created:", id);
    } catch (e) {
      console.error("[Session] Failed to create browser webview:", e);
      browserWebviewId = null;
    }
    
    isCreatingWebview = false;
  };
  
  const updateBrowserPosition = async () => {
    if (!browserWebviewId || !browserContainerRef) return;
    
    const rect = browserContainerRef.getBoundingClientRect();
    if (rect.width < 10 || rect.height < 10) return;
    
    try {
      await invoke("browser_set_bounds", {
        params: {
          id: browserWebviewId,
          x: rect.left,
          y: rect.top,
          width: rect.width,
          height: rect.height,
        }
      });
    } catch (e) {
      console.warn("[Session] Failed to update browser position:", e);
    }
  };
  
  const destroyBrowserWebview = async () => {
    const idToClose = browserWebviewId;
    
    // Clear references immediately to prevent double-destroy
    browserWebviewId = null;
    setWebviewReady(false);
    
    if (idToClose) {
      try {
        await invoke("browser_destroy", { id: idToClose });
        console.log("[Session] Browser webview destroyed:", idToClose);
      } catch (e) {
        // Ignore errors - webview may already be closed
        console.warn("[Session] Failed to destroy browser webview:", e);
      }
    }
  };
  
  // Navigate browser to new URL
  const navigateBrowser = async (url: string) => {
    if (!browserWebviewId) {
      // No webview yet, create one
      await createBrowserWebview(url);
      return;
    }
    
    try {
      await invoke("browser_navigate", {
        params: {
          id: browserWebviewId,
          url: url,
        }
      });
      setBrowserUrl(url);
    } catch (e) {
      console.error("[Session] Failed to navigate browser:", e);
      // Fallback: recreate webview
      await createBrowserWebview(url);
    }
  };
  
  // Browser navigation controls
  const browserGoBack = async () => {
    if (!browserWebviewId) return;
    try {
      await invoke("browser_back", { id: browserWebviewId });
    } catch (e) {
      console.warn("[Session] Failed to go back:", e);
    }
  };
  
  const browserGoForward = async () => {
    if (!browserWebviewId) return;
    try {
      await invoke("browser_forward", { id: browserWebviewId });
    } catch (e) {
      console.warn("[Session] Failed to go forward:", e);
    }
  };
  
  const browserReload = async () => {
    if (!browserWebviewId) return;
    try {
      await invoke("browser_reload", { id: browserWebviewId });
    } catch (e) {
      console.warn("[Session] Failed to reload:", e);
    }
  };

  // Track webview init timeout for cleanup
  let webviewInitTimeout: ReturnType<typeof setTimeout> | null = null;

  // Register cleanup synchronously
  onCleanup(() => {
    resizeObserver?.disconnect();
    if (webviewInitTimeout) {
      clearTimeout(webviewInitTimeout);
    }
    destroyBrowserWebview();
    if (handleSubagentsEvent) {
      window.removeEventListener("ai:subagents", handleSubagentsEvent);
    }
    if (handleClickOutside) {
      document.removeEventListener("mousedown", handleClickOutside);
    }
if (handleViewModeChange) {
      window.removeEventListener("viewmode:change", handleViewModeChange as EventListener);
    }
    if (handleNeedProject) {
      window.removeEventListener("cortex:need-project", handleNeedProject as EventListener);
    }
  });

  onMount(async () => {
    if (!state.connected) {
      try {
        await connect();
      } catch (e) {
        console.error("Failed to connect:", e);
      }
    }
    
    // ResizeObserver for responsive ASCII logo
    if (logoContainerRef) {
      resizeObserver = new ResizeObserver((entries) => {
        for (const entry of entries) {
          const width = entry.contentRect.width;
          // Calculate font size based on container width
          // 44 characters wide roughly, plus some padding
          const newSize = Math.max(4, Math.min(24, width / 45));
          setLogoSize(newSize);
        }
      });
      resizeObserver.observe(logoContainerRef);
    }

    // Listen for subagents dialog event
    handleSubagentsEvent = () => {
      setShowSubagentsDialog(true);
    };
    window.addEventListener("ai:subagents", handleSubagentsEvent);

    // Close switcher on click outside
    handleClickOutside = (e: MouseEvent) => {
      if (switcherRef && !switcherRef.contains(e.target as Node)) {
        setShowSwitcher(false);
      }
    };
    document.addEventListener("mousedown", handleClickOutside);

// Listen for view mode changes from MenuBar
    handleViewModeChange = (e: CustomEvent<{ mode: ViewMode }>) => {
      // Only update if different to avoid loops
      if (e.detail.mode !== viewMode()) {
        console.log("[Session] viewmode:change received:", e.detail.mode);
        setViewMode(e.detail.mode);
      }
    };
    window.addEventListener("viewmode:change", handleViewModeChange as EventListener);

    // Listen for "need project" event from SDKContext when user tries to send message without project
    handleNeedProject = (e: CustomEvent<{ content: string; attachments?: Attachment[] }>) => {
      console.log("[Session] cortex:need-project received, showing modal");
      setPendingMessage(e.detail);
      setShowProjectModal(true);
    };
    window.addEventListener("cortex:need-project", handleNeedProject as EventListener);
  });
  
  // Effect to manage browser webview lifecycle
  let lastShouldShowBrowser = false;
  let browserResizeObserver: ResizeObserver | undefined;
  
  createEffect(() => {
    const vibeMode = isVibeMode();
    const panel = activeVibePanel();
    const shouldShowBrowser = vibeMode && panel === "browser";
    
    // Only act if state actually changed
    if (shouldShowBrowser === lastShouldShowBrowser) return;
    lastShouldShowBrowser = shouldShowBrowser;
    
    // Clear any pending timeout
    if (webviewInitTimeout) {
      clearTimeout(webviewInitTimeout);
      webviewInitTimeout = null;
    }
    
    if (shouldShowBrowser && browserContainerRef) {
      // Delay to let the DOM settle after mode switch animation
      webviewInitTimeout = setTimeout(() => {
        createBrowserWebview();
        
        // Setup resize observer for the container
        if (!browserResizeObserver && browserContainerRef) {
          browserResizeObserver = new ResizeObserver(() => {
            updateBrowserPosition();
          });
          browserResizeObserver.observe(browserContainerRef);
        }
      }, 400); // Wait for mode switch animation to complete
    } else {
      // Destroy webview and cleanup
      destroyBrowserWebview();
      browserResizeObserver?.disconnect();
      browserResizeObserver = undefined;
    }
  });

  // Group messages by user message
  const turns = createMemo(() => {
    const result: { user: Message; assistant?: Message }[] = [];
    const messages = state.messages;
    
    for (let i = 0; i < messages.length; i++) {
      const msg = messages[i];
      if (msg.role === "user") {
        const turn: { user: Message; assistant?: Message } = { user: msg };
        if (i + 1 < messages.length && messages[i + 1].role === "assistant") {
          turn.assistant = messages[i + 1];
        }
        result.push(turn);
      }
    }
    return result;
  });

  // Filtered sessions for the switcher
  const filteredSessions = createMemo(() => {
    const currentCwd = state.config.cwd;
    if (showAllSessions()) return state.sessions;
    return state.sessions.filter(s => s.cwd === currentCwd);
  });

  // Auto-scroll
  createEffect(() => {
    if (state.isStreaming && scrollRef) {
      setTimeout(() => {
        scrollRef?.scrollTo({ top: scrollRef.scrollHeight, behavior: "smooth" });
      }, 100);
    }
  });

  const hasMessages = () => state.messages.length > 0;

  // Check if a project/folder is open
  const hasProjectOpen = () => {
    const folders = workspace?.folders() || [];
    return folders.length > 0;
  };

  const currentCwd = () => state.currentSession?.cwd || state.config.cwd || ".";
  
  const currentSessionTitle = () => state.currentSession?.title || "New Session";

  const handleSwitchSession = async (id: string) => {
    // Find the session to get its cwd and update workspace
    const session = state.sessions.find(s => s.id === id);
    if (session && session.cwd && workspace) {
      // Update workspace to the session's folder
      workspace.addFolder(session.cwd);
    }
    await loadSession(id);
    setShowSwitcher(false);
  };

const handleNewSession = async () => {
    await createSession();
    setShowSwitcher(false);
  };

  // Handle project selection from modal
  const { sendMessage } = useSDK();
  const handleProjectSelected = async (path: string) => {
    console.log("[Session] Project selected:", path);
    
    // Add the folder to workspace - this updates cwd
    workspace?.addFolder(path);
    
    // If there's a pending message, send it after a short delay to let cwd update
    const pending = pendingMessage();
    if (pending) {
      setPendingMessage(null);
      // Small delay to ensure cwd is updated in state
      setTimeout(() => {
        sendMessage(pending.content, pending.attachments);
      }, 150);
    }
  };

  // All sessions sorted by most recent
  const allSessionsSorted = createMemo(() => {
    return [...state.sessions].sort((a, b) => 
      new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime()
    );
  });

  return (
    <div 
      class="h-full min-h-0 flex overflow-hidden relative"
      style={{ 
        background: isVibeMode() ? "transparent" : "var(--jb-canvas, #09090B)", 
        "border-radius": "inherit",
        transition: "background 300ms ease-out",
      }}
    >
      {/* Fixed Window Controls - Always top right in Vibe mode */}
      <Show when={isVibeMode()}>
        <div 
          class="absolute top-0 right-0 h-12 flex items-center z-50"
          style={{ "pointer-events": "auto" }}
        >
          <VibeWindowControls />
        </div>
      </Show>
      
      <Show when={!state.isConnecting} fallback={<AgentSkeleton />}>
        {/* Left Sidebar - Sessions List (animated slide for Vibe mode) */}
          <aside 
            class={`flex flex-col h-full border-r conversations-sidebar ${isVibeMode() ? "conversations-sidebar--visible" : "conversations-sidebar--hidden"}`}
            style={{ 
              width: "260px",
              "min-width": "260px",
              "flex-shrink": "0",
              background: "transparent", 
              "border-color": "rgba(255,255,255,0.05)",
            }}
          >
            {/* Header */}
            <div 
              class="shrink-0 h-14 flex items-center justify-between px-4"
              style={{ 
                "border-bottom": "1px solid rgba(255,255,255,0.06)",
              }}
              data-tauri-drag-region
            >
              {/* Mode Toggle */}
              <div 
                class="flex items-center rounded-lg p-1"
                style={{ 
                  background: "rgba(255,255,255,0.04)",
                }}
              >
                <button
                  onClick={() => {
                    localStorage.setItem(VIEW_MODE_KEY, "vibe");
                    setViewMode("vibe");
                    window.dispatchEvent(new CustomEvent("viewmode:change", { detail: { mode: "vibe" } }));
                  }}
                  class="relative px-4 py-1.5 rounded-md text-[13px] font-medium transition-all duration-200"
                  style={{
                    background: isVibeMode() ? "#fff" : "transparent",
                    color: isVibeMode() ? "#000" : "#71717a",
                  }}
                >
                  Vibe
                </button>
                <button
                  onClick={() => {
                    localStorage.setItem(VIEW_MODE_KEY, "ide");
                    setViewMode("ide");
                    window.dispatchEvent(new CustomEvent("viewmode:change", { detail: { mode: "ide" } }));
                  }}
                  class="relative px-4 py-1.5 rounded-md text-[13px] font-medium transition-all duration-200"
                  style={{
                    background: !isVibeMode() ? "#fff" : "transparent",
                    color: !isVibeMode() ? "#000" : "#71717a",
                  }}
                >
                  IDE
                </button>
              </div>
              
              {/* New Conversation Button */}
              <button 
                class="p-2.5 rounded-lg transition-all duration-200"
                style={{
                  background: "transparent",
                  color: "#71717a",
                }}
                onMouseEnter={(e) => {
                  e.currentTarget.style.background = "rgba(255,255,255,0.06)";
                  e.currentTarget.style.color = "#fff";
                }}
                onMouseLeave={(e) => {
                  e.currentTarget.style.background = "transparent";
                  e.currentTarget.style.color = "#71717a";
                }}
                onClick={handleNewSession}
                title="New conversation"
              >
                <Icon name="plus" class="w-5 h-5" />
              </button>
            </div>

            {/* Sessions List */}
            <div style={{ flex: "1", "overflow-y": "auto", padding: "12px" }} class="no-scrollbar">
              <For each={allSessionsSorted()} fallback={
                <div style={{ padding: "48px 20px", "text-align": "center" }}>
                  <div 
                    class="w-14 h-14 mx-auto mb-5 rounded-xl flex items-center justify-center"
                    style={{ background: "rgba(255,255,255,0.03)" }}
                  >
                    <Icon name="message" style={{ width: "28px", height: "28px", color: "#71717a" }} />
                  </div>
                  <div class="text-[15px] mb-2" style={{ color: "#a1a1aa" }}>No conversations yet</div>
                  <div class="text-[13px] mb-5" style={{ color: "#71717a" }}>Start building something amazing</div>
                  <button 
                    onClick={handleNewSession}
                    class="px-5 py-2.5 rounded-lg text-[13px] font-medium transition-all duration-200"
                    style={{ 
                      background: "#fff",
                      color: "#000",
                    }}
                    onMouseEnter={(e) => {
                      e.currentTarget.style.background = "#e5e5e5";
                      e.currentTarget.style.transform = "translateY(-1px)";
                    }}
                    onMouseLeave={(e) => {
                      e.currentTarget.style.background = "#fff";
                      e.currentTarget.style.transform = "translateY(0)";
                    }}
                  >
                    Start a conversation
                  </button>
                </div>
              }>
                {(session) => {
                  const isActive = () => state.currentSession?.id === session.id;
                  
                  return (
                    <div
                      onClick={() => handleSwitchSession(session.id)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          handleSwitchSession(session.id);
                        }
                      }}
                      role="button"
                      tabIndex={0}
                      class="group w-full text-left px-4 py-3 rounded-lg mb-1 transition-all duration-150 relative cursor-pointer"
                      style={{ 
                        background: isActive() ? "rgba(255,255,255,0.08)" : "transparent",
                      }}
                      onMouseEnter={(e) => {
                        if (!isActive()) {
                          e.currentTarget.style.background = "rgba(255,255,255,0.04)";
                        }
                      }}
                      onMouseLeave={(e) => {
                        if (!isActive()) {
                          e.currentTarget.style.background = "transparent";
                        }
                      }}
                    >
                      <div style={{ display: "flex", "align-items": "center", "justify-content": "space-between", gap: "12px" }}>
                        {/* Title and time on same line */}
                        <div 
                          class="text-[14px] truncate flex-1"
                          style={{ color: isActive() ? "#fff" : "#a1a1aa" }}
                        >
                          {session.title || "New conversation"}
                        </div>
                        <div style={{ display: "flex", "align-items": "center", gap: "8px", "flex-shrink": "0" }}>
                          <span 
                            class="text-[12px]"
                            style={{ color: "#71717a" }}
                          >
                            {formatRelativeTime(new Date(session.createdAt))}
                          </span>
                          {/* Delete button - visible on hover */}
                          <button
                            onClick={(e: MouseEvent) => {
                              e.stopPropagation();
                              deleteSession(session.id);
                            }}
                            class="p-1.5 rounded-md opacity-0 group-hover:opacity-100 transition-all duration-150"
                            style={{ color: "#71717a" }}
                            onMouseEnter={(e) => {
                              e.currentTarget.style.background = "rgba(239, 68, 68, 0.1)";
                              e.currentTarget.style.color = "#f87171";
                            }}
                            onMouseLeave={(e) => {
                              e.currentTarget.style.background = "transparent";
                              e.currentTarget.style.color = "#71717a";
                            }}
                            title="Delete"
                          >
                            <Icon name="trash" style={{ width: "14px", height: "14px" }} />
                          </button>
                        </div>
                      </div>
                    </div>
                  );
                }}
              </For>
            </div>
          </aside>

        {/* Main Content Area */}
        <div class="flex-1 min-w-0 flex flex-col h-full overflow-hidden" style={{ "border-radius": "inherit" }}>

          {/* Main content - flex row in Vibe mode to include right panel */}
          <div 
            class="flex-1 min-h-0 flex overflow-hidden" 
            style={{ 
              background: "transparent", 
              "border-bottom-right-radius": "4px",
            }}
          >
            {/* Chat area - Premium dark background */}
            <div 
              class="flex flex-col min-h-0 overflow-hidden" 
              style={{ 
                width: isVibeMode() ? "50%" : "100%", 
                "flex-shrink": "0",
                background: "var(--vibe-bg, #0a0a0b)",
                transition: "width 300ms ease-out",
              }}
            >
              {/* Scrollable messages area */}
              <div ref={scrollRef} class="flex-1 min-h-0 overflow-y-auto no-scrollbar">
              <div class="max-w-4xl mx-auto px-10 pt-12 pb-10">
              {/* Welcome Header - Premium Minimal */}
              <div ref={logoContainerRef} class="flex flex-col items-center justify-center mb-12 w-full" style={{ "min-height": "120px" }}>
                <h1 
                  class="text-[28px] font-medium tracking-tight"
                  style={{ 
                    color: "var(--vibe-text-primary, #fafafa)",
                    "letter-spacing": "-0.02em",
                  }}
                >
                  What would you like to build?
                </h1>
                <p 
                  class="mt-3 text-[14px]"
                  style={{ color: "var(--vibe-text-muted, #71717a)" }}
                >
                  Start a conversation or open a project
                </p>
              </div>

              <Show 
                when={hasMessages()}
                fallback={
                  <div style={{ "padding-top": "8px", display: "flex", "flex-direction": "column", gap: "32px", "max-width": "24rem", margin: "0 auto" }}>
                    {/* Show welcome options only when no project is open */}
                    <Show 
                      when={!hasProjectOpen()}
                      fallback={<div />}
                    >
                      {/* Action Buttons - Premium Style */}
                      <div style={{ display: "flex", "flex-direction": "column", gap: "12px" }}>
                        {/* Open Folder Card - Premium */}
                        <button
                          onClick={async () => {
                            try {
                              const selected = await openDialog({
                                directory: true,
                                multiple: false,
                                title: "Open Folder",
                              });
                              if (selected && typeof selected === "string") {
                                workspace?.addFolder(selected);
                              }
                            } catch (e) {
                              console.error("Failed to open folder:", e);
                            }
                          }}
                          class="group w-full text-left px-4 py-3.5 rounded-xl transition-all duration-200"
                          style={{ 
                            background: "var(--vibe-surface-hover, rgba(255,255,255,0.03))",
                            border: "1px solid var(--vibe-border-subtle, rgba(255,255,255,0.06))",
                          }}
                          onMouseEnter={(e) => {
                            e.currentTarget.style.background = "var(--vibe-surface-active, rgba(255,255,255,0.06))";
                            e.currentTarget.style.borderColor = "var(--vibe-border, rgba(255,255,255,0.1))";
                            e.currentTarget.style.transform = "translateY(-1px)";
                            e.currentTarget.style.boxShadow = "var(--vibe-shadow-md, 0 4px 16px rgba(0,0,0,0.4))";
                          }}
                          onMouseLeave={(e) => {
                            e.currentTarget.style.background = "var(--vibe-surface-hover, rgba(255,255,255,0.03))";
                            e.currentTarget.style.borderColor = "var(--vibe-border-subtle, rgba(255,255,255,0.06))";
                            e.currentTarget.style.transform = "translateY(0)";
                            e.currentTarget.style.boxShadow = "none";
                          }}
                        >
                          <div style={{ display: "flex", "align-items": "center", gap: "14px" }}>
                            <div 
                              class="flex items-center justify-center w-9 h-9 rounded-lg"
                              style={{ background: "rgba(59, 130, 246, 0.15)" }}
                            >
                              <Icon name="folder-plus" style={{ width: "18px", height: "18px", color: "#3b82f6" }} />
                            </div>
                            <div>
                              <div class="text-[14px] font-medium" style={{ color: "var(--vibe-text-primary, #fafafa)" }}>Open Folder</div>
                              <div class="text-[12px] mt-0.5" style={{ color: "var(--vibe-text-muted, #71717a)" }}>Open a local project folder</div>
                            </div>
                          </div>
                        </button>

                        {/* Clone Repository Card - Premium */}
                        <button
                          onClick={() => setShowCloneDialog(true)}
                          class="group w-full text-left px-4 py-3.5 rounded-xl transition-all duration-200"
                          style={{ 
                            background: "var(--vibe-surface-hover, rgba(255,255,255,0.03))",
                            border: "1px solid var(--vibe-border-subtle, rgba(255,255,255,0.06))",
                          }}
                          onMouseEnter={(e) => {
                            e.currentTarget.style.background = "var(--vibe-surface-active, rgba(255,255,255,0.06))";
                            e.currentTarget.style.borderColor = "var(--vibe-border, rgba(255,255,255,0.1))";
                            e.currentTarget.style.transform = "translateY(-1px)";
                            e.currentTarget.style.boxShadow = "var(--vibe-shadow-md, 0 4px 16px rgba(0,0,0,0.4))";
                          }}
                          onMouseLeave={(e) => {
                            e.currentTarget.style.background = "var(--vibe-surface-hover, rgba(255,255,255,0.03))";
                            e.currentTarget.style.borderColor = "var(--vibe-border-subtle, rgba(255,255,255,0.06))";
                            e.currentTarget.style.transform = "translateY(0)";
                            e.currentTarget.style.boxShadow = "none";
                          }}
                        >
                          <div style={{ display: "flex", "align-items": "center", gap: "14px" }}>
                            <div 
                              class="flex items-center justify-center w-9 h-9 rounded-lg"
                              style={{ background: "var(--vibe-accent-subtle, rgba(16, 185, 129, 0.15))" }}
                            >
                              <Icon name="code-branch" style={{ width: "18px", height: "18px", color: "var(--vibe-accent, #10b981)" }} />
                            </div>
                            <div>
                              <div class="text-[14px] font-medium" style={{ color: "var(--vibe-text-primary, #fafafa)" }}>Clone Repository</div>
                              <div class="text-[12px] mt-0.5" style={{ color: "var(--vibe-text-muted, #71717a)" }}>Clone a Git repository from URL</div>
                            </div>
                          </div>
                        </button>
                      </div>

                      {/* Recent Workspaces - Premium */}
                      <Show when={workspace && workspace.recentWorkspaces().length > 0}>
                        <div style={{ display: "flex", "flex-direction": "column", gap: "10px" }}>
                          <div style={{ display: "flex", "align-items": "center", gap: "8px", padding: "0 4px" }}>
                            <Icon name="clock" style={{ width: "11px", height: "11px", color: "var(--vibe-text-muted, #71717a)" }} />
                            <span class="text-[10px] font-medium uppercase tracking-widest" style={{ color: "var(--vibe-text-muted, #71717a)" }}>
                              Recent
                            </span>
                          </div>
                          <div style={{ display: "flex", "flex-direction": "column", gap: "2px" }}>
                            <For each={workspace!.recentWorkspaces().slice(0, 5)}>
                              {(recent) => (
                                <button
                                  onClick={() => workspace?.addFolder(recent.path)}
                                  class="w-full text-left px-3 py-2.5 rounded-lg transition-all duration-150"
                                  style={{ 
                                    background: "transparent",
                                  }}
                                  onMouseEnter={(e) => {
                                    e.currentTarget.style.background = "var(--vibe-surface-hover, rgba(255,255,255,0.04))";
                                  }}
                                  onMouseLeave={(e) => {
                                    e.currentTarget.style.background = "transparent";
                                  }}
                                >
                                  <div style={{ display: "flex", "align-items": "center", gap: "12px" }}>
                                    <Icon name="folder" style={{ width: "14px", height: "14px", color: "var(--vibe-text-muted, #71717a)" }} />
                                    <div style={{ flex: "1", "min-width": "0" }}>
                                      <div class="text-[13px] truncate" style={{ color: "var(--vibe-text-secondary, #a1a1aa)" }}>{recent.name}</div>
                                      <div class="text-[11px] truncate mt-0.5" style={{ color: "var(--vibe-text-muted, #52525b)" }}>{recent.path}</div>
                                    </div>
                                  </div>
                                </button>
                              )}
                            </For>
                          </div>
                        </div>
                      </Show>
                    </Show>
                  </div>
                }
              >
                {/* Messages stream */}
                <div class="space-y-8 px-6">
                  <For each={turns()}>
                    {(turn, index) => (
                      <SessionTurn 
                        user={turn.user} 
                        assistant={turn.assistant}
                        isLast={index() === turns().length - 1}
                        isWorking={state.isStreaming && index() === turns().length - 1}
                        reasoning={index() === turns().length - 1 ? state.reasoning : undefined}
                      />
                    )}
                  </For>
                </div>
              </Show>
              </div>
              </div>
              
              {/* Input area for chat - Floating Premium Style - only in Vibe mode */}
              <Show when={isVibeMode()}>
                <div class="shrink-0 px-4 pt-3 pb-5">
                  <div class="max-w-3xl mx-auto">
                    <InputArea />
                  </div>
                </div>
              </Show>
            </div>

            {/* Right Panel - Browser/Tools (animated) */}
            <div 
              class="flex flex-col min-h-0 overflow-hidden"
              style={{ 
                background: "transparent",
                width: isVibeMode() ? "50%" : "0%",
                opacity: isVibeMode() ? "1" : "0",
                transition: "width 300ms ease-out, opacity 200ms ease-out",
                "pointer-events": isVibeMode() ? "auto" : "none",
                padding: isVibeMode() ? "8px" : "0",
              }}
            >
                {/* Header with Tabs - no background */}
                <div 
                  class="shrink-0 h-12 flex items-center px-2 pr-[140px]"
                  data-tauri-drag-region
                >
                  {/* Tabs - no background, only buttons */}
                  <div class="flex items-center gap-1" style={{ "pointer-events": "auto" }}>
                    <Button
                      variant={activeVibePanel() === "browser" ? "primary" : "ghost"}
                      size="sm"
                      icon={<Icon name="globe" class="w-3.5 h-3.5" />}
                      onClick={() => setActiveVibePanel("browser")}
                      style={{ 
                        background: activeVibePanel() === "browser" ? "var(--jb-blue, #3b82f6)" : undefined,
                      }}
                    >
                      Browser
                    </Button>
                    <Button
                      variant={activeVibePanel() === "agents" ? "primary" : "ghost"}
                      size="sm"
                      icon={<Icon name="users" class="w-3.5 h-3.5" />}
                      onClick={() => setActiveVibePanel("agents")}
                    >
                      Agents
                    </Button>
                    <Button
                      variant={activeVibePanel() === "supabase" ? "primary" : "ghost"}
                      size="sm"
                      icon={<Icon name="database" class="w-3.5 h-3.5" />}
                      onClick={() => setActiveVibePanel("supabase")}
                      style={{ color: activeVibePanel() === "supabase" ? "#3ecf8e" : undefined }}
                    >
                      Supabase
                    </Button>
                    <Button
                      variant={activeVibePanel() === "figma" ? "primary" : "ghost"}
                      size="sm"
                      icon={<Icon name="layer-group" class="w-3.5 h-3.5" />}
                      onClick={() => setActiveVibePanel("figma")}
                      style={{ color: activeVibePanel() === "figma" ? "#a259ff" : undefined }}
                    >
                      Figma
                    </Button>
                  </div>
                </div>

                {/* Browser Panel - Rounded Card */}
                <Show when={activeVibePanel() === "browser"}>
                  <Card 
                    variant="outlined" 
                    padding="none"
                    class="flex-1 flex flex-col min-h-0 overflow-hidden"
                    style={{ 
                      "border-radius": "12px",
                      background: "var(--jb-panel, #0f0f0f)",
                    }}
                  >
                    {/* URL Bar inside card */}
                    <div 
                      class="shrink-0 h-10 flex items-center gap-2 px-3"
                      style={{ "border-bottom": "1px solid var(--jb-border-default)" }}
                    >
                      <IconButton 
                        size="sm" 
                        tooltip="Back"
                        onClick={browserGoBack}
                      >
                        <Icon name="chevron-left" />
                      </IconButton>
                      <IconButton 
                        size="sm" 
                        tooltip="Forward"
                        onClick={browserGoForward}
                      >
                        <Icon name="chevron-right" />
                      </IconButton>
                      <IconButton 
                        size="sm" 
                        tooltip="Refresh"
                        onClick={browserReload}
                      >
                        <Icon name="rotate" />
                      </IconButton>
                      <IconButton 
                        size="sm" 
                        tooltip="Home"
                        onClick={() => { 
                          setBrowserInputUrl("https://example.com"); 
                          navigateBrowser("https://example.com"); 
                        }}
                      >
                        <Icon name="house" />
                      </IconButton>
                      <div class="flex-1">
                        <Input
                          value={browserInputUrl()}
                          onInput={(e) => setBrowserInputUrl(e.currentTarget.value)}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") {
                              let url = browserInputUrl();
                              if (!url.startsWith("http://") && !url.startsWith("https://")) {
                                url = "https://" + url;
                                setBrowserInputUrl(url);
                              }
                              navigateBrowser(url);
                            }
                          }}
                          placeholder="Enter URL..."
                          style={{ height: "28px" }}
                        />
                      </div>
                    </div>
                    {/* Browser Content - Native Webview renders here */}
                    <div 
                      ref={browserContainerRef}
                      class="flex-1 min-h-0 relative"
                      style={{ 
                        background: "#fff", 
                        "min-height": "200px",
                        "border-radius": "0 0 12px 12px",
                      }}
                    >
                      {/* Native Tauri Webview will be positioned here */}
                    </div>
                  </Card>
                </Show>

                {/* Agents Panel */}
                <Show when={activeVibePanel() === "agents"}>
                  <div class="flex-1 p-4 overflow-y-auto">
                    <Text variant="body" weight="medium" style={{ "margin-bottom": "16px" }}>Agents</Text>
                    <div class="space-y-2">
                      <Card variant="outlined" padding="md" hoverable>
                        <div class="flex items-center justify-between">
                          <div>
                            <Text variant="body" weight="medium">SOLO Coder</Text>
                            <Text variant="muted" size="xs" style={{ "margin-top": "4px" }}>Autonomous coding agent</Text>
                          </div>
                          <Badge variant="primary">Pro</Badge>
                        </div>
                      </Card>
                      <Card variant="outlined" padding="md" hoverable>
                        <div>
                          <Text variant="body" weight="medium">Builder</Text>
                          <Text variant="muted" size="xs" style={{ "margin-top": "4px" }}>Build coding projects</Text>
                        </div>
                      </Card>
                      <Card variant="outlined" padding="md" hoverable>
                        <div>
                          <Text variant="body" weight="medium">Builder with MCP</Text>
                          <Text variant="muted" size="xs" style={{ "margin-top": "4px" }}>Equip your coding agents with MCP servers</Text>
                        </div>
                      </Card>
                      <Card variant="outlined" padding="md" hoverable>
                        <div>
                          <Text variant="body" weight="medium">Chat</Text>
                          <Text variant="muted" size="xs" style={{ "margin-top": "4px" }}>Chat about your codebase</Text>
                        </div>
                      </Card>
                    </div>
                  </div>
                </Show>

                {/* Supabase Panel */}
                <Show when={activeVibePanel() === "supabase"}>
                  <div class="flex-1 min-h-0">
                    <iframe
                      src="https://supabase.com/dashboard"
                      class="w-full h-full border-0"
                      style={{ background: "#1a1a1a" }}
                      sandbox="allow-scripts allow-same-origin allow-forms allow-popups"
                    />
                  </div>
                </Show>

                {/* Figma Panel */}
                <Show when={activeVibePanel() === "figma"}>
                  <div class="flex-1 min-h-0">
                    <iframe
                      src="https://www.figma.com"
                      class="w-full h-full border-0"
                      style={{ background: "#2c2c2c" }}
                      sandbox="allow-scripts allow-same-origin allow-forms allow-popups"
                    />
                  </div>
                </Show>
            </div>
          </div>

          {/* Error display */}
          <Show when={state.error}>
            <div 
              class="shrink-0 mx-6 mb-2 px-4 py-3 rounded-lg flex items-center gap-3"
              style={{ 
                background: "rgba(239, 68, 68, 0.1)", 
                border: "1px solid rgba(239, 68, 68, 0.3)",
              }}
            >
              <div class="text-red-400 text-[12px] flex-1">{state.error}</div>
              <button
                onClick={() => {
                  // Clear error - need to access SDK context
                  window.dispatchEvent(new CustomEvent("cortex:clear-error"));
                }}
                class="text-red-400/60 hover:text-red-400 text-[10px] uppercase tracking-wider"
              >
                Dismiss
              </button>
            </div>
          </Show>

          {/* Input - Fixed at bottom (only in non-Vibe mode, Vibe mode has input in chat column) */}
          <Show when={!isVibeMode()}>
            <div 
              class="shrink-0 px-10 pt-4 pb-12"
            >
              <div class="max-w-4xl mx-auto">
                <InputArea />
              </div>
            </div>
          </Show>
        </div>
      </Show>

      <ApprovalDialog />

      {/* Plan Agents Panel */}
      <Show when={planState.showAgentsPanel}>
        <PlanAgentsPanel 
          agents={planState.agents} 
          isCompiling={planState.isCompiling}
        />
      </Show>

      {/* Subagents Dialog */}
      <SubagentsDialog
        open={showSubagentsDialog()}
        onClose={() => setShowSubagentsDialog(false)}
        model="claude-3-5-sonnet-20241022"
      />

      {/* Clone Repository Dialog */}
      <Show when={showCloneDialog()}>
        <div 
          class="fixed inset-0 z-50 flex items-center justify-center"
          style={{ background: "rgba(0,0,0,0.5)" }}
          onClick={() => setShowCloneDialog(false)}
        >
          <div 
            class="rounded-lg p-4 w-[400px]"
            style={{ background: "#121212", border: "1px solid #1a1a1a" }}
            onClick={(e) => e.stopPropagation()}
          >
            <div class="text-[13px] font-medium text-[#abb2bf] mb-3">Clone Repository</div>
            <input
              type="text"
              placeholder="https://github.com/user/repo.git"
              value={cloneUrl()}
              onInput={(e) => setCloneUrl(e.currentTarget.value)}
              class="w-full px-3 py-2 rounded text-[12px] mb-3"
              style={{ 
                background: "#2B2D30", 
                border: "1px solid #1a1a1a",
                color: "#abb2bf",
                outline: "none",
              }}
              onFocus={(e) => { e.currentTarget.style.borderColor = "#0078d4"; }}
              onBlur={(e) => { e.currentTarget.style.borderColor = "#1a1a1a"; }}
              onKeyDown={(e) => {
                if (e.key === "Enter" && cloneUrl()) {
                  window.dispatchEvent(new CustomEvent("git:clone", { detail: { url: cloneUrl() } }));
                  setShowCloneDialog(false);
                  setCloneUrl("");
                }
              }}
              autofocus
            />
            <div class="flex justify-end gap-2">
              <button
                onClick={() => setShowCloneDialog(false)}
                class="px-3 py-1.5 rounded text-[11px]"
                style={{ color: "#888" }}
              >
                Cancel
              </button>
              <button
                onClick={() => {
                  if (cloneUrl()) {
                    window.dispatchEvent(new CustomEvent("git:clone", { detail: { url: cloneUrl() } }));
                    setShowCloneDialog(false);
                    setCloneUrl("");
                  }
                }}
                class="px-3 py-1.5 rounded text-[11px] font-medium"
                style={{ background: "#0078d4", color: "#fff" }}
              >
                Clone
              </button>
            </div>
          </div>
        </div>
      </Show>

      {/* Project Selection Modal */}
      <ProjectSelectModal
        open={showProjectModal()}
        onClose={() => {
          setShowProjectModal(false);
          setPendingMessage(null);
        }}
        onProjectSelected={handleProjectSelected}
      />
    </div>
  );
}

// Window Controls component for Vibe Mode
function VibeWindowControls() {
  const [isMaximized, setIsMaximized] = createSignal(false);
  
  onMount(async () => {
    try {
      const appWindow = getCurrentWindow();
      setIsMaximized(await appWindow.isMaximized());
      
      const unlisten = await appWindow.onResized(async () => {
        setIsMaximized(await appWindow.isMaximized());
      });
      
      onCleanup(() => unlisten());
    } catch (e) {
      console.error("Failed to get window:", e);
    }
  });

  const handleMinimize = async (e: MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    try {
      await getCurrentWindow().minimize();
    } catch {}
  };

  const handleMaximize = async (e: MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    try {
      await getCurrentWindow().toggleMaximize();
    } catch {}
  };

  const handleClose = async (e: MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    try {
      await getCurrentWindow().close();
    } catch {}
  };

  return (
    <div 
      class="flex items-center h-full window-controls-container" 
      style={{ 
        "pointer-events": "auto",
        "-webkit-app-region": "no-drag",
      }}
    >
      {/* Minimize */}
      <button
        onClick={handleMinimize}
        class="w-[46px] h-full flex items-center justify-center transition-colors hover:bg-white/10"
        style={{ color: "#888", "-webkit-app-region": "no-drag" }}
        title="Minimize"
      >
        <Icon name="minus" class="w-4 h-4" />
      </button>
      {/* Maximize/Restore */}
      <button
        onClick={handleMaximize}
        class="w-[46px] h-full flex items-center justify-center transition-colors hover:bg-white/10"
        style={{ color: "#888", "-webkit-app-region": "no-drag" }}
        title={isMaximized() ? "Restore" : "Maximize"}
      >
        <Show when={isMaximized()} fallback={<Icon name="square" class="w-3.5 h-3.5" />}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <rect x="3" y="7" width="14" height="14" rx="2" />
            <path d="M7 7V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-2" />
          </svg>
        </Show>
      </button>
      {/* Close */}
      <button
        onClick={handleClose}
        class="w-[46px] h-full flex items-center justify-center transition-colors hover:bg-red-500"
        style={{ color: "#888", "-webkit-app-region": "no-drag" }}
        title="Close"
      >
        <Icon name="xmark" class="w-4 h-4" />
      </button>
    </div>
  );
}
