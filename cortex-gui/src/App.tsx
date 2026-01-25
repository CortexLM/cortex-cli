import { Component, onMount, createSignal, Show, lazy } from "solid-js";
import { AppShell } from "./components/layout/AppShell";
import { useTheme } from "./lib/theme";
import { SkipLink } from "./lib/a11y";
import { CommandPalette } from "./components/common/CommandPalette";
import { ShortcutsHelp } from "./components/common/ShortcutsHelp";
import { sessionStore } from "./stores/sessionStore";
import { searchStore } from "./stores/searchStore";
import { planModeStore } from "./stores/planModeStore";
import { useKeyboardShortcuts } from "./hooks/useKeyboardShortcuts";

/**
 * Lazy loaded Terminal component for code-splitting
 * Re-exported for use in other components
 */
export const LazyTerminal = lazy(() =>
  import("./components/terminal/TerminalPanel").then((m) => ({
    default: m.TerminalPanel,
  }))
);

/**
 * Lazy loaded DiffViewer component for code-splitting
 * Re-exported for use in other components
 */
export const LazyDiffViewer = lazy(() =>
  import("./components/diff/DiffViewer").then((m) => ({
    default: m.DiffViewer,
  }))
);

/**
 * Root application component
 *
 * Initializes core systems and renders the main application shell.
 * Handles:
 * - Theme initialization
 * - Session loading
 * - Command palette integration
 * - Accessibility features (skip link)
 */
const App: Component = () => {
  useTheme(); // Initialize theme system
  const [isReady, setIsReady] = createSignal(false);
  const [showShortcutsHelp, setShowShortcutsHelp] = createSignal(false);
  // Sidebar state for keyboard shortcut toggles (currently UI-only, can be wired to AppShell later)
  const [leftSidebarOpen, setLeftSidebarOpen] = createSignal(true);
  const [rightSidebarOpen, setRightSidebarOpen] = createSignal(true);
  // Log sidebar state for debugging (avoids unused variable warnings)
  console.debug("[App] Sidebar state:", { left: leftSidebarOpen(), right: rightSidebarOpen() });

  // Register global keyboard shortcuts
  useKeyboardShortcuts([
    { key: "f", ctrl: true, action: () => searchStore.toggleSearch(), description: "Search" },
    {
      key: "k",
      ctrl: true,
      action: () => {
        /* Command palette handled by CommandPalette component */
      },
      description: "Command palette",
    },
    {
      key: "/",
      ctrl: true,
      action: () => setShowShortcutsHelp((s) => !s),
      description: "Show shortcuts",
    },
    { key: "[", action: () => setLeftSidebarOpen((s) => !s), description: "Toggle left sidebar" },
    { key: "]", action: () => setRightSidebarOpen((s) => !s), description: "Toggle right sidebar" },
    {
      key: "t",
      alt: true,
      action: () => {
        const sessionId = sessionStore.activeSessionId;
        if (sessionId) {
          planModeStore.togglePlanMode(sessionId, !planModeStore.enabled).catch((err: unknown) => {
            const errorMessage = err instanceof Error ? err.message : String(err);
            console.error("Failed to toggle plan mode:", { error: errorMessage });
          });
        }
      },
      description: "Toggle plan mode",
    },
    {
      key: "Escape",
      action: () => {
        setShowShortcutsHelp(false);
        searchStore.closeSearch();
      },
      description: "Close dialogs",
    },
  ]);

  onMount(async () => {
    try {
      await sessionStore.loadSessions();
      setIsReady(true);
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      console.error("Failed to initialize app:", {
        error: errorMessage,
        stack: error instanceof Error ? error.stack : undefined,
      });
      // Show app anyway to allow user interaction
      setIsReady(true);
    }
  });

  const commands = [
    {
      id: "new-session",
      label: "New Session",
      shortcut: "⌘N",
      action: () => {
        /* Session creation handled by AppShell */
      },
    },
    {
      id: "settings",
      label: "Open Settings",
      shortcut: "⌘,",
      action: () => {
        /* Settings handled by AppShell */
      },
    },
    {
      id: "toggle-sidebar",
      label: "Toggle Sidebar",
      shortcut: "⌘B",
      action: () => {
        /* Sidebar toggle handled by AppShell */
      },
    },
    {
      id: "toggle-terminal",
      label: "Toggle Terminal",
      shortcut: "⌘`",
      action: () => {
        /* Terminal toggle handled by AppShell */
      },
    },
  ];

  return (
    <>
      <SkipLink />
      <Show
        when={isReady()}
        fallback={
          <div class="flex h-screen items-center justify-center bg-background">
            <div class="text-center">
              <div class="h-8 w-8 animate-spin rounded-full border-2 border-primary border-t-transparent mx-auto" />
              <p class="mt-4 text-muted-foreground">Loading Cortex...</p>
            </div>
          </div>
        }
      >
        <AppShell />
        <CommandPalette commands={commands} />
        <ShortcutsHelp isOpen={showShortcutsHelp()} onClose={() => setShowShortcutsHelp(false)} />
      </Show>
    </>
  );
};

export default App;
