/**
 * ServerList component
 *
 * Displays a list of MCP servers with selection handling
 * and empty state messaging.
 */

import { For, Show, type Component } from "solid-js";
import type { McpServer } from "../../lib/bindings";
import { ServerCard } from "./ServerCard";

/**
 * Props for the ServerList component
 */
interface ServerListProps {
  /** List of servers to display */
  servers: McpServer[];
  /** ID of the currently selected server */
  selectedId: string | null;
  /** Callback when a server is selected */
  onSelect: (id: string | null) => void;
  /** Callback to connect a server */
  onConnect: (id: string) => void;
  /** Callback to disconnect a server */
  onDisconnect: (id: string) => void;
  /** Callback to remove a server */
  onRemove: (id: string) => void;
  /** Whether the list is currently loading */
  isLoading?: boolean;
}

/**
 * Empty state component shown when no servers exist
 */
const EmptyState: Component = () => (
  <div
    class="flex flex-col items-center justify-center py-12 text-center"
    role="status"
    aria-label="No MCP servers configured"
  >
    <svg
      xmlns="http://www.w3.org/2000/svg"
      width="48"
      height="48"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
      stroke-linejoin="round"
      class="mb-4 text-muted-foreground/50"
      aria-hidden="true"
    >
      <rect width="20" height="14" x="2" y="3" rx="2" />
      <line x1="8" x2="16" y1="21" y2="21" />
      <line x1="12" x2="12" y1="17" y2="21" />
    </svg>
    <h3 class="text-sm font-medium text-foreground">No MCP Servers</h3>
    <p class="mt-1 text-sm text-muted-foreground">
      Add a server to connect external tools and resources.
    </p>
  </div>
);

/** Skeleton items for loading state */
const SKELETON_ITEMS = [1, 2, 3] as const;

/**
 * Loading skeleton for server cards
 */
const LoadingSkeleton: Component = () => (
  <div class="space-y-3">
    <For each={[...SKELETON_ITEMS]}>
      {() => (
        <div class="animate-pulse rounded-lg border border-border p-4">
          <div class="flex items-center gap-3">
            <div class="h-2.5 w-2.5 rounded-full bg-muted" />
            <div class="flex-1">
              <div class="h-4 w-24 rounded bg-muted" />
              <div class="mt-1 h-3 w-40 rounded bg-muted" />
            </div>
          </div>
          <div class="mt-3 flex gap-4">
            <div class="h-3 w-12 rounded bg-muted" />
            <div class="h-3 w-16 rounded bg-muted" />
          </div>
        </div>
      )}
    </For>
  </div>
);

/**
 * ServerList displays all configured MCP servers.
 *
 * Features:
 * - Renders ServerCard for each server
 * - Handles selection state
 * - Shows empty state when no servers exist
 * - Shows loading skeleton while fetching
 * - Provides callbacks for all server actions
 * - Accessible list semantics
 *
 * @example
 * ```tsx
 * <ServerList
 *   servers={myServers}
 *   selectedId={selectedServerId()}
 *   onSelect={setSelectedServerId}
 *   onConnect={handleConnect}
 *   onDisconnect={handleDisconnect}
 *   onRemove={handleRemove}
 * />
 * ```
 */
export const ServerList: Component<ServerListProps> = (props) => {
  return (
    <div class="space-y-3">
      <Show when={props.isLoading}>
        <LoadingSkeleton />
      </Show>

      <Show when={!props.isLoading && props.servers.length === 0}>
        <EmptyState />
      </Show>

      <Show when={!props.isLoading && props.servers.length > 0}>
        <div
          class="space-y-3"
          role="listbox"
          aria-label="MCP Servers"
          aria-activedescendant={props.selectedId ?? undefined}
        >
          <For each={props.servers}>
            {(server) => (
              <div role="option" aria-selected={props.selectedId === server.id}>
                <ServerCard
                  server={server}
                  isSelected={props.selectedId === server.id}
                  onSelect={() => {
                    // Toggle selection: deselect if already selected
                    if (props.selectedId === server.id) {
                      props.onSelect(null);
                    } else {
                      props.onSelect(server.id);
                    }
                  }}
                  onConnect={() => props.onConnect(server.id)}
                  onDisconnect={() => props.onDisconnect(server.id)}
                  onRemove={() => props.onRemove(server.id)}
                />
              </div>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
};
