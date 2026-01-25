import { createSignal, onMount, For, Show, createMemo } from "solid-js";
import { useNavigate } from "@solidjs/router";
import { useSDK } from "@/context/SDKContext";
import { useRecentProjects } from "@/context/RecentProjectsContext";
import { getWindowLabel } from "@/utils/windowStorage";
import { open } from "@tauri-apps/plugin-dialog";

import { Icon } from "@/components/ui/Icon";
import { MenuBar } from "@/components/MenuBar";
import { Button, IconButton, Card, Text } from "@/components/ui";



// Format relative time like OpenCode
function formatRelativeTime(date: Date): string {
  const now = new Date();
  const diffMs = now.getTime() - date.getTime();
  const diffSecs = Math.floor(diffMs / 1000);
  const diffMins = Math.floor(diffMs / (1000 * 60));
  const diffHours = Math.floor(diffMs / (1000 * 60 * 60));
  const diffDays = Math.floor(diffMs / (1000 * 60 * 60 * 24));
  
  if (diffSecs < 60) return `${diffSecs}s ago`;
  if (diffMins < 60) return `${diffMins}m ago`;
  if (diffHours < 24) return `${diffHours}h ago`;
  if (diffDays < 7) return `${diffDays}d ago`;
  return date.toLocaleDateString();
}

// Extract folder name from path
function extractFolderName(path: string): string {
  if (!path || path === ".") return "";
  const parts = path.replace(/\\/g, "/").split("/").filter(Boolean);
  return parts[parts.length - 1] || "";
}

const SIDEBAR_COLLAPSED_KEY = "welcome_sidebar_collapsed";

export default function Welcome() {
  const { state, connect, updateConfig, loadSession, createSession, deleteSession } = useSDK();
  const navigate = useNavigate();
  const { projects, addProject } = useRecentProjects();
  const [serverPort, setServerPort] = createSignal<string | null>(null);
  const [sidebarCollapsed, setSidebarCollapsed] = createSignal(
    localStorage.getItem(SIDEBAR_COLLAPSED_KEY) !== "false" // Default collapsed
  );


  // Persist sidebar state
  const toggleSidebar = () => {
    const newState = !sidebarCollapsed();
    setSidebarCollapsed(newState);
    localStorage.setItem(SIDEBAR_COLLAPSED_KEY, String(newState));
  };

  onMount(async () => {
    if (!state.connected) {
      try {
        await connect();
      } catch (e) {
        console.error("Failed to connect:", e);
      }
    }
    
    const port = localStorage.getItem("cortex_server_port") || "4096";
    setServerPort(port);
  });

  const handleOpenFolder = async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "Open Project Folder",
    });
    if (selected) {
      const path = selected as string;
      addProject(path);
      const label = getWindowLabel();
      localStorage.setItem(`cortex_current_project_${label}`, path);
      if (label === "main") localStorage.setItem("cortex_current_project", path);
      updateConfig({ cwd: path });
      navigate("/session");
    }
  };

  const handleOpenProject = (path: string) => {
    const label = getWindowLabel();
    localStorage.setItem(`cortex_current_project_${label}`, path);
    if (label === "main") localStorage.setItem("cortex_current_project", path);
    updateConfig({ cwd: path });
    navigate("/session");
  };

  // Sessions sorted by most recent
  const sortedSessions = createMemo(() => {
    return [...state.sessions].sort((a, b) => 
      new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime()
    );
  });

  const handleNewSession = async () => {
    await createSession();
    navigate("/session");
  };

  const handleLoadSession = async (id: string) => {
    // Find the session to get its cwd
    const session = state.sessions.find(s => s.id === id);
    if (session && session.cwd) {
      // Update the project path
      const label = getWindowLabel();
      localStorage.setItem(`cortex_current_project_${label}`, session.cwd);
      if (label === "main") localStorage.setItem("cortex_current_project", session.cwd);
      updateConfig({ cwd: session.cwd });
    }
    await loadSession(id);
    navigate("/session");
  };



  const formatPath = (path: string) => {
    if (!path || path === "/" || path === "\\") return "/";
    const parts = path.replace(/\\/g, "/").split("/").filter(Boolean);
    if (parts.length <= 2) return "/" + parts.join("/");
    return "~/" + parts.slice(-2).join("/");
  };

  return (
    <div style={{ height: "100%", display: "flex", "flex-direction": "column", background: "var(--jb-canvas, #0a0a0a)" }}>
      {/* Menu Bar - reuse the same component as Layout */}
      <MenuBar />

      {/* Main content area below menu bar */}
      <div style={{ flex: "1", display: "flex", overflow: "hidden" }}>
        {/* Activity Bar - always visible narrow column */}
        <aside 
          style={{ 
            width: "48px",
            "flex-shrink": "0",
            display: "flex",
            "flex-direction": "column",
            height: "100%",
            background: "var(--jb-canvas, #0a0a0a)",
            "border-right": "1px solid var(--jb-border-default, #1a1a1a)"
          }}
        >
          {/* Top icons */}
          <div style={{ display: "flex", "flex-direction": "column", "align-items": "center", "padding-top": "12px", gap: "4px" }}>
            {/* Toggle sidebar */}
            <IconButton
              onClick={toggleSidebar}
              tooltip={sidebarCollapsed() ? "Expand sidebar" : "Collapse sidebar"}
              size="md"
            >
              <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" style={{ color: sidebarCollapsed() ? "var(--jb-text-muted-color, #444)" : "var(--jb-text-body-color, #888)" }}>
                <rect x="3" y="3" width="18" height="18" rx="2" />
                <line x1="9" y1="3" x2="9" y2="21" />
              </svg>
            </IconButton>
            {/* Projects icon */}
            <IconButton
              tooltip="Projects"
              size="md"
            >
              <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" style={{ color: "var(--jb-text-muted-color, #444)" }}>
                <rect x="3" y="3" width="7" height="7" rx="1" />
                <rect x="14" y="3" width="7" height="7" rx="1" />
                <rect x="3" y="14" width="7" height="7" rx="1" />
                <rect x="14" y="14" width="7" height="7" rx="1" />
              </svg>
            </IconButton>
          </div>

          {/* Bottom icons */}
          <div style={{ "margin-top": "auto", display: "flex", "flex-direction": "column", "align-items": "center", "padding-bottom": "12px", gap: "4px" }}>
            <IconButton
              onClick={handleNewSession}
              tooltip="New conversation"
              size="md"
            >
              <Icon name="plus" style={{ width: "18px", height: "18px", color: "var(--jb-text-muted-color, #444)" }} />
            </IconButton>
            <IconButton
              onClick={handleOpenFolder}
              tooltip="Open folder"
              size="md"
            >
              <Icon name="arrow-up-right-from-square" style={{ width: "18px", height: "18px", color: "var(--jb-text-muted-color, #444)" }} />
            </IconButton>
            <IconButton
              onClick={() => { if (sidebarCollapsed()) toggleSidebar(); }}
              tooltip="Conversations"
              size="md"
            >
              <Icon name="message" style={{ width: "18px", height: "18px", color: "var(--jb-text-muted-color, #444)" }} />
            </IconButton>
          </div>
        </aside>

        {/* Expandable Sidebar - Sessions/Conversations */}
        <aside 
          style={{ 
            "flex-shrink": "0",
            display: "flex",
            "flex-direction": "column",
            height: "100%",
            overflow: "hidden",
            transition: "all 200ms ease",
            width: sidebarCollapsed() ? "0px" : "260px",
            background: "var(--jb-panel, #0f0f0f)",
            "border-right": sidebarCollapsed() ? "none" : "1px solid var(--jb-border-default, #1a1a1a)"
          }}
        >
          <Show when={!sidebarCollapsed()}>
            {/* Sidebar Header */}
            <div 
              style={{ 
                "flex-shrink": "0",
                height: "48px",
                display: "flex",
                "align-items": "center",
                "justify-content": "space-between",
                padding: "0 16px",
                "border-bottom": "1px solid var(--jb-border-default, #1a1a1a)"
              }}
            >
              <Text size="xs" weight="medium" style={{ "text-transform": "uppercase", "letter-spacing": "0.05em", color: "var(--jb-text-muted-color, #555)" }}>
                Conversations
              </Text>
              <IconButton
                onClick={handleNewSession}
                tooltip="New conversation"
                size="sm"
              >
                <Icon name="plus" style={{ width: "16px", height: "16px", color: "var(--jb-text-muted-color, #666)" }} />
              </IconButton>
            </div>

            {/* Sessions List */}
            <div style={{ flex: "1", "overflow-y": "auto", padding: "8px" }}>
              <Show when={sortedSessions().length === 0}>
                <div style={{ padding: "32px 0", "text-align": "center" }}>
                  <Icon name="message" style={{ width: "32px", height: "32px", margin: "0 auto 12px", color: "var(--jb-border-default, #2a2a2a)" }} />
                  <Text size="xs" variant="muted">No conversations yet</Text>
                  <Button 
                    variant="secondary"
                    size="sm"
                    onClick={handleNewSession}
                    style={{ "margin-top": "12px" }}
                  >
                    Start a conversation
                  </Button>
                </div>
              </Show>
              <For each={sortedSessions()}>
                {(session) => {
                  const onLoad = () => handleLoadSession(session.id);
                  const onDelete = (e: MouseEvent) => {
                    e.stopPropagation();
                    deleteSession(session.id);
                  };
                  return (
                    <Card
                      variant="default"
                      padding="sm"
                      hoverable
                      onClick={onLoad}
                      style={{ 
                        "margin-bottom": "2px",
                        cursor: "pointer",
                        background: "transparent"
                      }}
                    >
                      <div style={{ display: "flex", "align-items": "flex-start", "justify-content": "space-between", gap: "8px" }}>
                        <div style={{ flex: "1", "min-width": "0" }}>
                          <Text size="sm" weight="medium" truncate style={{ color: "var(--jb-text-body-color, #b8b8b8)" }}>
                            {session.title || "New conversation"}
                          </Text>
                          <Text size="xs" variant="muted" truncate style={{ "margin-top": "4px" }}>
                            {formatRelativeTime(new Date(session.createdAt))}
                            {session.cwd && ` · ${extractFolderName(session.cwd)}`}
                          </Text>
                        </div>
                        <IconButton
                          onClick={onDelete}
                          tooltip="Delete"
                          size="sm"
                          style={{ opacity: "0" }}
                          class="group-hover:opacity-100"
                        >
                          <Icon name="trash" style={{ width: "12px", height: "12px", color: "var(--jb-text-muted-color, #666)" }} />
                        </IconButton>
                      </div>
                    </Card>
                  );
                }}
              </For>
            </div>

            {/* Sidebar Footer - Collapse button */}
            <div 
              style={{ 
                "flex-shrink": "0",
                height: "40px",
                display: "flex",
                "align-items": "center",
                padding: "0 12px",
                "border-top": "1px solid var(--jb-border-default, #1a1a1a)"
              }}
            >
              <Button 
                variant="ghost"
                size="sm"
                icon={<Icon name="chevron-left" style={{ width: "14px", height: "14px" }} />}
                onClick={toggleSidebar}
                style={{ color: "var(--jb-text-muted-color, #444)" }}
              >
                Collapse
              </Button>
            </div>
          </Show>
        </aside>

        {/* Main content area */}
        <main style={{ flex: "1", display: "flex", "flex-direction": "column", "align-items": "center", "justify-content": "center", "overflow-y": "auto" }}>
          <div style={{ width: "100%", "max-width": "600px", padding: "0 32px" }}>
            {/* Logo watermark */}
            <div style={{ "margin-bottom": "32px", "margin-top": "-60px", "user-select": "none" }}>
              <pre 
                style={{ 
                  "font-family": "monospace",
                  "text-align": "center",
                  "line-height": "1",
                  color: "var(--jb-border-default, #1a1a1a)",
                  "font-size": "clamp(8px, 2vw, 14px)",
                  "letter-spacing": "-0.05em"
                }}
              >
{`███████╗ █████╗ ██████╗ ██████╗ ██╗ ██████╗
██╔════╝██╔══██╗██╔══██╗██╔══██╗██║██╔════╝
█████╗  ███████║██████╔╝██████╔╝██║██║     
██╔══╝  ██╔══██║██╔══██╗██╔══██╗██║██║     
██║     ██║  ██║██████╔╝██║  ██║██║╚██████╗
╚═╝     ╚═╝  ╚═╝╚═════╝ ╚═╝  ╚═╝╚═╝ ╚═════╝`}
              </pre>
            </div>

            {/* Connection status */}
            <div style={{ display: "flex", "align-items": "center", "justify-content": "center", gap: "8px", "margin-bottom": "48px" }}>
              <div 
                style={{ 
                  width: "8px", 
                  height: "8px", 
                  "border-radius": "50%",
                  background: state.connected ? "var(--jb-green, #22c55e)" : "var(--jb-text-muted-color, #666)" 
                }}
              />
              <Text size="xs" style={{ "font-family": "monospace", color: "var(--jb-text-muted-color, #666)" }}>
                127.0.0.1:{serverPort() || "4096"}
              </Text>
            </div>

            {/* Recent Projects section */}
            <div>
              <div style={{ display: "flex", "align-items": "center", "justify-content": "space-between", "margin-bottom": "16px" }}>
                <Text size="sm" weight="medium" style={{ color: "var(--jb-text-body-color, #888)" }}>
                  Recent projects
                </Text>
                <Button 
                  onClick={handleOpenFolder}
                  variant="secondary"
                  size="sm"
                  icon={<Icon name="folder" style={{ width: "14px", height: "14px" }} />}
                >
                  Open project
                </Button>
              </div>

              <div style={{ display: "flex", "flex-direction": "column", gap: "2px" }}>
                <Show when={projects().length === 0}>
                  <Card variant="outlined" padding="lg" style={{ "text-align": "center" }}>
                    <Text variant="muted" size="sm">No recent projects</Text>
                  </Card>
                </Show>
                <For each={projects().slice(0, 10)}>
                  {(project) => (
                    <Card
                      variant="default"
                      padding="sm"
                      hoverable
                      onClick={() => handleOpenProject(project.path)}
                      style={{ cursor: "pointer", background: "transparent" }}
                    >
                      <div style={{ display: "flex", "align-items": "center", "justify-content": "space-between" }}>
                        <Text size="sm" weight="medium" truncate style={{ color: "var(--jb-text-body-color, #e0e0e0)" }}>
                          {formatPath(project.path)}
                        </Text>
                        <Text size="xs" variant="muted" style={{ "flex-shrink": "0", "margin-left": "16px" }}>
                          {formatRelativeTime(new Date(project.lastOpened))}
                        </Text>
                      </div>
                    </Card>
                  )}
                </For>
              </div>
            </div>
          </div>
        </main>
      </div>
    </div>
  );
}
