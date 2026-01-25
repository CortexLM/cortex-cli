import { Component, createSignal, Show } from "solid-js";
import { Sidebar } from "./Sidebar";
import { MainPanel } from "./MainPanel";
import { ContextPanel } from "./ContextPanel";
import { StatusBar } from "./StatusBar";

export const AppShell: Component = () => {
  const [contextPanelOpen, setContextPanelOpen] = createSignal(true);
  const [sidebarCollapsed, setSidebarCollapsed] = createSignal(false);

  const handleToggleSidebar = (): void => {
    setSidebarCollapsed((prev) => !prev);
  };

  const handleToggleContextPanel = (): void => {
    setContextPanelOpen((prev) => !prev);
  };

  const handleCloseContextPanel = (): void => {
    setContextPanelOpen(false);
  };

  return (
    <div class="flex h-screen flex-col bg-background text-foreground">
      {/* Header */}
      <header
        class="flex h-12 items-center justify-between border-b border-border bg-card px-4"
        role="banner"
      >
        <div class="flex items-center gap-3">
          <div class="flex h-8 w-8 items-center justify-center rounded-lg bg-primary">
            <svg
              class="h-5 w-5 text-primary-foreground"
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
              aria-hidden="true"
            >
              <path
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="2"
                d="M13 10V3L4 14h7v7l9-11h-7z"
              />
            </svg>
          </div>
          <span class="text-lg font-semibold tracking-tight">Cortex</span>
        </div>

        <nav class="flex items-center gap-1" aria-label="Header actions">
          <button
            type="button"
            onClick={handleToggleContextPanel}
            class="flex h-8 items-center gap-1.5 rounded-md px-2.5 text-sm text-muted-foreground hover:bg-muted hover:text-foreground focus:outline-none focus:ring-2 focus:ring-ring"
            aria-label={contextPanelOpen() ? "Hide context panel" : "Show context panel"}
            aria-pressed={contextPanelOpen()}
            title="Toggle context panel (⌘B)"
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
                d="M4 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2V6zM14 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2V6zM4 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2z"
              />
            </svg>
            <span class="hidden sm:inline">Panel</span>
          </button>

          <button
            type="button"
            class="flex h-8 items-center gap-1.5 rounded-md px-2.5 text-sm text-muted-foreground hover:bg-muted hover:text-foreground focus:outline-none focus:ring-2 focus:ring-ring"
            aria-label="Settings"
            title="Settings"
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
                d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z"
              />
              <path
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="2"
                d="M15 12a3 3 0 11-6 0 3 3 0 016 0z"
              />
            </svg>
            <span class="hidden sm:inline">Settings</span>
          </button>
        </nav>
      </header>

      {/* Main Content Area */}
      <div class="flex flex-1 overflow-hidden">
        <Sidebar collapsed={sidebarCollapsed()} onToggle={handleToggleSidebar} />
        <MainPanel />
        <Show when={contextPanelOpen()}>
          <ContextPanel onClose={handleCloseContextPanel} />
        </Show>
      </div>

      {/* Status Bar */}
      <StatusBar />
    </div>
  );
};
