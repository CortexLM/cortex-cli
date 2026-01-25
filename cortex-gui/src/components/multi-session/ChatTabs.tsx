/**
 * ChatTabs component
 *
 * Tab bar for navigating between multiple chat sessions.
 * Supports drag-and-drop reordering, context menus, and keyboard shortcuts.
 */

import { For, createSignal, onMount, onCleanup, type Component } from "solid-js";
import { TabItem, type ChatTab } from "./TabItem";

/**
 * Props for the ChatTabs component
 */
interface ChatTabsProps {
  /** List of all open chat tabs */
  tabs: ChatTab[];
  /** ID of the currently active tab */
  activeTabId: string;
  /** Callback when a tab is selected */
  onSelect: (id: string) => void;
  /** Callback when a tab is closed */
  onClose: (id: string) => void;
  /** Callback to create a new tab */
  onNew: () => void;
  /** Callback when a tab is forked */
  onFork: (id: string) => void;
  /** Callback when a tab is renamed */
  onRename: (id: string, name: string) => void;
  /** Callback when tabs are reordered via drag-and-drop */
  onReorder?: (fromIndex: number, toIndex: number) => void;
}

/**
 * ChatTabs provides a tab bar interface for managing multiple chat sessions.
 *
 * Features:
 * - Visual indication of active tab
 * - Modified indicator for unsaved changes
 * - Drag-and-drop reordering
 * - Context menu actions (rename, fork, close)
 * - Keyboard shortcuts (Cmd+T new, Cmd+W close)
 */
export const ChatTabs: Component<ChatTabsProps> = (props) => {
  const [draggedId, setDraggedId] = createSignal<string | null>(null);
  const [dropTargetId, setDropTargetId] = createSignal<string | null>(null);

  /**
   * Handle keyboard shortcuts for tab management
   */
  onMount(() => {
    const handleKeyDown = (e: KeyboardEvent): void => {
      const isMod = e.metaKey || e.ctrlKey;

      // Cmd+T: New tab
      if (isMod && e.key === "t") {
        e.preventDefault();
        props.onNew();
        return;
      }

      // Cmd+W: Close current tab
      if (isMod && e.key === "w") {
        e.preventDefault();
        if (props.activeTabId && props.tabs.length > 0) {
          props.onClose(props.activeTabId);
        }
        return;
      }

      // Cmd+1-9: Switch to tab by index
      if (isMod && e.key >= "1" && e.key <= "9") {
        e.preventDefault();
        const index = parseInt(e.key, 10) - 1;
        if (index < props.tabs.length) {
          props.onSelect(props.tabs[index].id);
        }
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    onCleanup(() => window.removeEventListener("keydown", handleKeyDown));
  });

  /**
   * Handle drop event for tab reordering
   */
  const handleDrop = (targetId: string): void => {
    const sourceId = draggedId();
    if (!sourceId || sourceId === targetId || !props.onReorder) {
      return;
    }

    const fromIndex = props.tabs.findIndex((t) => t.id === sourceId);
    const toIndex = props.tabs.findIndex((t) => t.id === targetId);

    if (fromIndex !== -1 && toIndex !== -1) {
      props.onReorder(fromIndex, toIndex);
    }

    setDraggedId(null);
    setDropTargetId(null);
  };

  /**
   * Reset drag state when drag ends
   */
  const handleDragEnd = (): void => {
    setDraggedId(null);
    setDropTargetId(null);
  };

  return (
    <div class="flex items-center border-b border-border bg-muted/30" role="tablist">
      {/* Tab list with horizontal scroll */}
      <div class="flex flex-1 items-center overflow-x-auto" style={{ "scrollbar-width": "thin" }}>
        <For each={props.tabs}>
          {(tab) => (
            <TabItem
              tab={tab}
              isActive={tab.id === props.activeTabId}
              isDragOver={tab.id === dropTargetId()}
              onSelect={() => props.onSelect(tab.id)}
              onClose={() => props.onClose(tab.id)}
              onFork={() => props.onFork(tab.id)}
              onRename={(name) => props.onRename(tab.id, name)}
              onDragStart={() => setDraggedId(tab.id)}
              onDragOver={() => setDropTargetId(tab.id)}
              onDrop={() => handleDrop(tab.id)}
              onDragEnd={handleDragEnd}
            />
          )}
        </For>
      </div>

      {/* New tab button */}
      <button
        type="button"
        onClick={() => props.onNew()}
        class="flex-shrink-0 px-3 py-2 text-muted-foreground hover:text-foreground hover:bg-accent transition-colors"
        title="New chat (Cmd+T)"
        aria-label="Create new chat tab"
      >
        <svg class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M12 5v14M5 12h14" />
        </svg>
      </button>
    </div>
  );
};
