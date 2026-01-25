/**
 * SessionItem component
 *
 * Displays a single session entry with context menu for actions.
 * Shows session name, model, and creation date.
 */

import { ContextMenu } from "@kobalte/core/context-menu";
import type { Component } from "solid-js";
import type { SessionInfo } from "../../lib/bindings";

interface SessionItemProps {
  /** Session information to display */
  session: SessionInfo;
  /** Whether this session is currently active */
  isActive: boolean;
  /** Callback when session is clicked/selected */
  onClick: () => void;
  /** Callback when session deletion is requested */
  onDelete: () => void;
}

/**
 * Format a session identifier for display
 * Shows truncated ID if no meaningful name is available
 */
function formatSessionName(session: SessionInfo): string {
  return session.session_id.slice(0, 8);
}

/**
 * Format model name for display
 */
function formatModelName(model: string): string {
  return model || "No model";
}

/**
 * Individual session item with context menu
 */
export const SessionItem: Component<SessionItemProps> = (props) => {
  return (
    <ContextMenu>
      <ContextMenu.Trigger
        as="button"
        class={`w-full px-4 py-3 text-left hover:bg-accent transition-colors ${
          props.isActive ? "bg-accent" : ""
        }`}
        onClick={props.onClick}
      >
        <div class="flex items-center justify-between">
          <div class="min-w-0 flex-1">
            <p class="font-medium truncate">{formatSessionName(props.session)}</p>
            <p class="text-xs text-muted-foreground truncate">
              {formatModelName(props.session.model)}
            </p>
          </div>
          <span class="text-xs text-muted-foreground ml-2 flex-shrink-0">
            {props.session.cwd.split("/").pop() || props.session.cwd}
          </span>
        </div>
      </ContextMenu.Trigger>
      <ContextMenu.Portal>
        <ContextMenu.Content class="min-w-[150px] rounded-md border border-border bg-popover p-1 shadow-md z-50">
          <ContextMenu.Item
            class="cursor-pointer rounded px-2 py-1.5 text-sm hover:bg-accent outline-none focus:bg-accent"
            onSelect={props.onDelete}
          >
            Delete
          </ContextMenu.Item>
        </ContextMenu.Content>
      </ContextMenu.Portal>
    </ContextMenu>
  );
};
