import { Component, For, onMount, Show } from "solid-js";
import { sessionStore } from "../../stores/sessionStore";
import { SessionListSkeleton } from "../common/Skeleton";

interface SidebarProps {
  collapsed: boolean;
  onToggle: () => void;
}

/**
 * Format a session name for display.
 * Uses the model name if available, otherwise truncates the session ID.
 */
const formatSessionName = (model: string, sessionId: string): string => {
  if (model) {
    return model;
  }
  return sessionId.slice(0, 8);
};

/**
 * Format the working directory for display.
 * Shows the last segment of the path for readability.
 */
const formatCwd = (cwd: string): string => {
  if (!cwd) {
    return "No directory";
  }
  const segments = cwd.split("/").filter(Boolean);
  return segments.length > 0 ? segments[segments.length - 1] : cwd;
};

export const Sidebar: Component<SidebarProps> = (props) => {
  onMount(() => {
    sessionStore.loadSessions();
  });

  const handleSessionClick = (sessionId: string): void => {
    sessionStore.setActiveSession(sessionId);
  };

  const handleNewSession = (): void => {
    // Session creation will be handled by a separate dialog component
    // For now, this is a no-op until the NewSessionDialog is integrated
  };

  const handleKeyDown = (event: KeyboardEvent, sessionId: string): void => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      handleSessionClick(sessionId);
    }
  };

  return (
    <aside
      class={`flex flex-col border-r border-sidebar-border bg-sidebar transition-all duration-200 ${
        props.collapsed ? "w-12" : "w-[260px]"
      }`}
      aria-label="Sessions sidebar"
    >
      {/* Sidebar Header */}
      <div class="flex h-12 items-center justify-between border-b border-sidebar-border px-3">
        <Show when={!props.collapsed}>
          <h2 class="text-sm font-semibold text-sidebar-foreground">Sessions</h2>
        </Show>
        <button
          type="button"
          onClick={() => props.onToggle()}
          class="flex h-8 w-8 items-center justify-center rounded-md text-sidebar-foreground hover:bg-sidebar-accent transition-colors duration-150 focus:outline-none focus:ring-2 focus:ring-sidebar-ring"
          aria-label={props.collapsed ? "Expand sidebar" : "Collapse sidebar"}
          title={props.collapsed ? "Expand sidebar" : "Collapse sidebar"}
        >
          <svg
            class={`h-4 w-4 transition-transform duration-200 ${props.collapsed ? "rotate-180" : ""}`}
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
            aria-hidden="true"
          >
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M11 19l-7-7 7-7m8 14l-7-7 7-7"
            />
          </svg>
        </button>
      </div>

      {/* Sessions List */}
      <nav class="flex-1 overflow-y-auto py-2" aria-label="Session list">
        <Show when={!sessionStore.isLoading} fallback={<SessionListSkeleton />}>
          <Show
            when={sessionStore.sessions.length > 0}
            fallback={
              <div class="p-4 text-center text-sm text-muted-foreground">No sessions yet</div>
            }
          >
            <Show
              when={!props.collapsed}
              fallback={
                <div class="flex flex-col items-center gap-1 px-2">
                  <For each={sessionStore.sessions}>
                    {(session) => (
                      <button
                        type="button"
                        onClick={() => handleSessionClick(session.session_id)}
                        class={`flex h-8 w-8 items-center justify-center rounded-md text-xs font-medium transition-colors duration-150 ${
                          session.session_id === sessionStore.activeSession?.session_id
                            ? "bg-sidebar-primary text-sidebar-primary-foreground"
                            : "text-sidebar-foreground hover:bg-sidebar-accent"
                        }`}
                        aria-label={formatSessionName(session.model, session.session_id)}
                        title={formatSessionName(session.model, session.session_id)}
                      >
                        {session.model ? session.model.charAt(0).toUpperCase() : "S"}
                      </button>
                    )}
                  </For>
                </div>
              }
            >
              <ul class="space-y-1 px-2" role="list">
                <For each={sessionStore.sessions}>
                  {(session) => (
                    <li>
                      <button
                        type="button"
                        onClick={() => handleSessionClick(session.session_id)}
                        onKeyDown={(e) => handleKeyDown(e, session.session_id)}
                        class={`flex w-full flex-col rounded-md px-3 py-2 text-left transition-colors duration-150 ${
                          session.session_id === sessionStore.activeSession?.session_id
                            ? "bg-sidebar-primary text-sidebar-primary-foreground"
                            : "text-sidebar-foreground hover:bg-sidebar-accent"
                        }`}
                        aria-current={
                          session.session_id === sessionStore.activeSession?.session_id
                            ? "true"
                            : undefined
                        }
                      >
                        <span class="truncate text-sm font-medium">
                          {formatSessionName(session.model, session.session_id)}
                        </span>
                        <span
                          class={`truncate text-xs ${
                            session.session_id === sessionStore.activeSession?.session_id
                              ? "text-sidebar-primary-foreground/70"
                              : "text-sidebar-foreground/60"
                          }`}
                        >
                          {formatCwd(session.cwd)}
                        </span>
                      </button>
                    </li>
                  )}
                </For>
              </ul>
            </Show>
          </Show>
        </Show>
      </nav>

      {/* New Session Button */}
      <div class="border-t border-sidebar-border p-2">
        <button
          type="button"
          onClick={handleNewSession}
          class={`flex items-center justify-center gap-2 rounded-md bg-sidebar-accent px-3 py-2 text-sm font-medium text-sidebar-accent-foreground transition-colors duration-150 hover:bg-sidebar-accent/80 focus:outline-none focus:ring-2 focus:ring-sidebar-ring ${
            props.collapsed ? "w-8 h-8 p-0" : "w-full"
          }`}
          aria-label="Create new session"
          title="Create new session (⌘N)"
        >
          <svg
            class="h-4 w-4"
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
            aria-hidden="true"
          >
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M12 4v16m8-8H4"
            />
          </svg>
          <Show when={!props.collapsed}>
            <span>New Session</span>
          </Show>
        </button>
      </div>
    </aside>
  );
};
