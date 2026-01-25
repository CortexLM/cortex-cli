/**
 * ServerCard component
 *
 * Displays an individual MCP server with connection status,
 * tool/resource counts, and action controls.
 */

import { DropdownMenu } from "@kobalte/core/dropdown-menu";
import { Show, type Component } from "solid-js";
import type { McpServer } from "../../lib/bindings";
import { ConnectionStatus } from "./ConnectionStatus";

/**
 * Props for the ServerCard component
 */
interface ServerCardProps {
  /** Server data to display */
  server: McpServer;
  /** Whether this card is currently selected */
  isSelected: boolean;
  /** Callback when the card is clicked */
  onSelect: () => void;
  /** Callback to initiate connection */
  onConnect: () => void;
  /** Callback to disconnect the server */
  onDisconnect: () => void;
  /** Callback to remove the server from the list */
  onRemove: () => void;
}

/**
 * Icon component for the dropdown menu trigger
 */
const MoreIcon: Component = () => (
  <svg
    xmlns="http://www.w3.org/2000/svg"
    width="16"
    height="16"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <circle cx="12" cy="12" r="1" />
    <circle cx="12" cy="5" r="1" />
    <circle cx="12" cy="19" r="1" />
  </svg>
);

/**
 * ServerCard displays a single MCP server with status and actions.
 *
 * Features:
 * - Connection status indicator with colored dot
 * - Server name and optional description
 * - Tool and resource counts
 * - Dropdown menu with connect/disconnect/remove actions
 * - Error message display when status is 'error'
 * - Selection state with visual highlight
 * - Accessible keyboard navigation
 *
 * @example
 * ```tsx
 * <ServerCard
 *   server={myServer}
 *   isSelected={true}
 *   onSelect={() => selectServer(myServer.id)}
 *   onConnect={() => connectServer(myServer.id)}
 *   onDisconnect={() => disconnectServer(myServer.id)}
 *   onRemove={() => removeServer(myServer.id)}
 * />
 * ```
 */
export const ServerCard: Component<ServerCardProps> = (props) => {
  /**
   * Handle dropdown menu item selection
   * Returns a simple callback that can be passed to onSelect
   */
  const handleMenuAction = (action: () => void) => () => {
    action();
  };

  /**
   * Handle card click for selection
   */
  const handleCardClick = (event: MouseEvent) => {
    // Only select if not clicking on the dropdown menu
    const target = event.target as HTMLElement;
    if (!target.closest("[data-mcp-dropdown]")) {
      props.onSelect();
    }
  };

  /**
   * Handle card keyboard interaction
   */
  const handleKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      props.onSelect();
    }
  };

  const canConnect = () =>
    props.server.status === "disconnected" || props.server.status === "error";
  const canDisconnect = () => props.server.status === "connected";

  return (
    <div
      class={`cursor-pointer rounded-lg border p-4 transition-colors ${
        props.isSelected
          ? "border-primary bg-accent"
          : "border-border hover:border-muted-foreground"
      }`}
      onClick={handleCardClick}
      onKeyDown={handleKeyDown}
      role="button"
      tabIndex={0}
      aria-selected={props.isSelected}
      aria-label={`${props.server.name} server - ${props.server.status}`}
    >
      <div class="flex items-start justify-between">
        <div class="flex items-center gap-3">
          <ConnectionStatus status={props.server.status} />
          <div class="min-w-0 flex-1">
            <h3 class="truncate font-medium text-foreground">{props.server.name}</h3>
            <Show when={props.server.description}>
              <p class="truncate text-sm text-muted-foreground">{props.server.description}</p>
            </Show>
          </div>
        </div>

        {/* Actions dropdown */}
        <div data-mcp-dropdown onClick={(e) => e.stopPropagation()}>
          <DropdownMenu>
            <DropdownMenu.Trigger
              class="rounded p-1 text-muted-foreground hover:bg-muted hover:text-foreground focus:outline-none focus:ring-2 focus:ring-primary focus:ring-offset-2 focus:ring-offset-background"
              aria-label="Server actions"
            >
              <MoreIcon />
            </DropdownMenu.Trigger>
            <DropdownMenu.Portal>
              <DropdownMenu.Content class="z-50 min-w-[120px] rounded-md border border-border bg-popover p-1 shadow-md animate-in fade-in-0 zoom-in-95">
                <Show when={canConnect()}>
                  <DropdownMenu.Item
                    class="cursor-pointer rounded px-2 py-1.5 text-sm outline-none hover:bg-accent focus:bg-accent"
                    onSelect={handleMenuAction(props.onConnect)}
                  >
                    Connect
                  </DropdownMenu.Item>
                </Show>
                <Show when={canDisconnect()}>
                  <DropdownMenu.Item
                    class="cursor-pointer rounded px-2 py-1.5 text-sm outline-none hover:bg-accent focus:bg-accent"
                    onSelect={handleMenuAction(props.onDisconnect)}
                  >
                    Disconnect
                  </DropdownMenu.Item>
                </Show>
                <DropdownMenu.Separator class="my-1 h-px bg-border" />
                <DropdownMenu.Item
                  class="cursor-pointer rounded px-2 py-1.5 text-sm text-destructive outline-none hover:bg-destructive/10 focus:bg-destructive/10"
                  onSelect={handleMenuAction(props.onRemove)}
                >
                  Remove
                </DropdownMenu.Item>
              </DropdownMenu.Content>
            </DropdownMenu.Portal>
          </DropdownMenu>
        </div>
      </div>

      {/* Stats */}
      <div class="mt-3 flex gap-4 text-xs text-muted-foreground">
        <span>
          {props.server.tools.length} {props.server.tools.length === 1 ? "tool" : "tools"}
        </span>
        <span>
          {props.server.resources.length}{" "}
          {props.server.resources.length === 1 ? "resource" : "resources"}
        </span>
      </div>

      {/* Error message */}
      <Show when={props.server.status === "error" && props.server.error}>
        <div class="mt-2 flex items-start gap-2">
          <svg
            xmlns="http://www.w3.org/2000/svg"
            width="14"
            height="14"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
            class="mt-0.5 flex-shrink-0 text-destructive"
            aria-hidden="true"
          >
            <circle cx="12" cy="12" r="10" />
            <path d="M12 8v4" />
            <path d="M12 16h.01" />
          </svg>
          <p class="text-xs text-destructive">{props.server.error}</p>
        </div>
      </Show>
    </div>
  );
};
