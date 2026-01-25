/**
 * TabItem component
 *
 * Individual tab representing a chat session with context menu support.
 * Supports inline renaming, drag-and-drop, and visual state indicators.
 */

import { ContextMenu } from "@kobalte/core/context-menu";
import { createSignal, Show, type Component, type JSX } from "solid-js";

/**
 * Represents a single chat tab's data
 */
export interface ChatTab {
  /** Unique identifier for the tab */
  id: string;
  /** Display title for the tab */
  title: string;
  /** Model used for this session (optional) */
  model?: string;
  /** Whether the session has unsaved changes */
  isModified: boolean;
  /** Number of messages in the session */
  messageCount: number;
}

/**
 * Props for the TabItem component
 */
interface TabItemProps {
  /** Tab data to display */
  tab: ChatTab;
  /** Whether this tab is currently active */
  isActive: boolean;
  /** Whether a dragged item is over this tab */
  isDragOver: boolean;
  /** Callback when tab is clicked */
  onSelect: () => void;
  /** Callback when tab close button is clicked */
  onClose: () => void;
  /** Callback when fork action is triggered */
  onFork: () => void;
  /** Callback when tab is renamed */
  onRename: (name: string) => void;
  /** Callback when drag starts on this tab */
  onDragStart: () => void;
  /** Callback when drag is over this tab */
  onDragOver: () => void;
  /** Callback when drop occurs on this tab */
  onDrop: () => void;
  /** Callback when drag ends */
  onDragEnd: () => void;
}

/**
 * TabItem renders a single tab in the tab bar with full interaction support.
 *
 * Features:
 * - Visual active/inactive state styling
 * - Modified indicator dot
 * - Message count badge
 * - Inline rename on double-click
 * - Context menu with rename, fork, close actions
 * - Drag-and-drop support for reordering
 */
export const TabItem: Component<TabItemProps> = (props) => {
  const [isEditing, setIsEditing] = createSignal(false);
  const [editValue, setEditValue] = createSignal("");

  /**
   * Commit the rename if value is valid
   */
  const handleRenameCommit = (): void => {
    const trimmedValue = editValue().trim();
    if (trimmedValue && trimmedValue !== props.tab.title) {
      props.onRename(trimmedValue);
    }
    setIsEditing(false);
  };

  /**
   * Cancel editing and restore original value
   */
  const handleRenameCancel = (): void => {
    setEditValue(getCurrentTitle());
    setIsEditing(false);
  };

  /**
   * Get current tab title reactively
   */
  const getCurrentTitle = (): string => props.tab.title;

  /**
   * Handle keyboard events in edit mode
   */
  const handleEditKeyDown = (e: KeyboardEvent): void => {
    if (e.key === "Enter") {
      e.preventDefault();
      handleRenameCommit();
    } else if (e.key === "Escape") {
      e.preventDefault();
      handleRenameCancel();
    }
  };

  /**
   * Start editing mode
   */
  const startEditing = (): void => {
    setEditValue(props.tab.title);
    setIsEditing(true);
  };

  /**
   * Handle close button click without triggering tab selection
   */
  const handleCloseClick = (e: MouseEvent): void => {
    e.stopPropagation();
    props.onClose();
  };

  /**
   * Handle drag over event to allow drop
   */
  const handleDragOver: JSX.EventHandler<HTMLDivElement, DragEvent> = (e) => {
    e.preventDefault();
    props.onDragOver();
  };

  /**
   * Handle drop event
   */
  const handleDrop: JSX.EventHandler<HTMLDivElement, DragEvent> = (e) => {
    e.preventDefault();
    props.onDrop();
  };

  /**
   * Compute CSS classes for the tab based on state
   */
  const tabClasses = (): string => {
    const baseClasses =
      "group flex items-center gap-2 border-r border-border px-3 py-2 cursor-pointer select-none transition-colors";
    const activeClasses = props.isActive
      ? "bg-background text-foreground"
      : "text-muted-foreground hover:text-foreground hover:bg-accent/50";
    const dragOverClasses = props.isDragOver ? "border-l-2 border-l-primary" : "";

    return `${baseClasses} ${activeClasses} ${dragOverClasses}`;
  };

  return (
    <ContextMenu>
      <ContextMenu.Trigger
        as="div"
        class={tabClasses()}
        draggable={true}
        onDragStart={props.onDragStart}
        onDragOver={handleDragOver}
        onDrop={handleDrop}
        onDragEnd={props.onDragEnd}
        onClick={props.onSelect}
        role="tab"
        aria-selected={props.isActive}
        tabindex={props.isActive ? 0 : -1}
      >
        {/* Modified indicator */}
        <Show when={props.tab.isModified}>
          <span
            class="h-2 w-2 rounded-full bg-blue-500 flex-shrink-0"
            title="Modified"
            aria-label="Modified"
          />
        </Show>

        {/* Title (editable) */}
        <Show
          when={!isEditing()}
          fallback={
            <input
              type="text"
              value={editValue()}
              onInput={(e) => setEditValue(e.currentTarget.value)}
              onBlur={handleRenameCommit}
              onKeyDown={handleEditKeyDown}
              class="w-24 bg-transparent outline-none text-sm border-b border-primary"
              autofocus
              aria-label="Tab name"
            />
          }
        >
          <span
            class="max-w-[120px] truncate text-sm"
            onDblClick={startEditing}
            title={props.tab.title}
          >
            {props.tab.title}
          </span>
        </Show>

        {/* Message count badge */}
        <span
          class="text-xs text-muted-foreground flex-shrink-0"
          title={`${props.tab.messageCount} messages`}
        >
          {props.tab.messageCount}
        </span>

        {/* Close button */}
        <button
          type="button"
          onClick={handleCloseClick}
          class="opacity-0 group-hover:opacity-100 rounded hover:bg-muted p-0.5 transition-opacity flex-shrink-0"
          title="Close tab"
          aria-label="Close tab"
        >
          <svg
            class="h-3 w-3"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
          >
            <path d="M18 6L6 18M6 6l12 12" />
          </svg>
        </button>
      </ContextMenu.Trigger>

      {/* Context menu */}
      <ContextMenu.Portal>
        <ContextMenu.Content class="min-w-[150px] rounded-md border border-border bg-popover p-1 shadow-md z-50">
          <ContextMenu.Item
            class="rounded px-2 py-1.5 text-sm cursor-pointer hover:bg-accent outline-none focus:bg-accent"
            onSelect={startEditing}
          >
            Rename
          </ContextMenu.Item>
          <ContextMenu.Item
            class="rounded px-2 py-1.5 text-sm cursor-pointer hover:bg-accent outline-none focus:bg-accent"
            onSelect={props.onFork}
          >
            Fork from here
          </ContextMenu.Item>
          <ContextMenu.Separator class="my-1 h-px bg-border" />
          <ContextMenu.Item
            class="rounded px-2 py-1.5 text-sm cursor-pointer hover:bg-accent outline-none focus:bg-accent text-destructive"
            onSelect={props.onClose}
          >
            Close
          </ContextMenu.Item>
        </ContextMenu.Content>
      </ContextMenu.Portal>
    </ContextMenu>
  );
};
