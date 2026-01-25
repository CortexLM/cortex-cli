/**
 * McpManager component
 *
 * Main panel for managing MCP (Model Context Protocol) servers.
 * Provides server listing, selection, connection management,
 * and tool browsing functionality.
 */

import { createSignal, Show, type Component } from "solid-js";
import type { McpServer, OAuthConfig } from "../../lib/bindings";
import { mcpStore } from "../../stores/mcpStore";
import { ServerList } from "./ServerList";
import { ToolBrowser } from "./ToolBrowser";
import { OAuthDialog } from "./OAuthDialog";

/**
 * Props for the McpManager component
 */
interface McpManagerProps {
  /** Optional additional CSS classes */
  class?: string;
}

/**
 * Plus icon for the Add Server button
 */
const PlusIcon: Component = () => (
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
    <path d="M12 5v14" />
    <path d="M5 12h14" />
  </svg>
);

/**
 * Refresh icon for reload button
 */
const RefreshIcon: Component<{ class?: string }> = (props) => (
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
    class={props.class}
    aria-hidden="true"
  >
    <path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8" />
    <path d="M21 3v5h-5" />
    <path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16" />
    <path d="M8 16H3v5" />
  </svg>
);

/**
 * McpManager is the main panel for MCP server management.
 *
 * Features:
 * - Header with title and Add Server button
 * - Server list with connection status
 * - Server selection with tool browser panel
 * - OAuth dialog for authenticated servers
 * - Refresh/reload functionality
 * - Loading and error states
 * - Accessible keyboard navigation
 *
 * @example
 * ```tsx
 * <McpManager class="h-full" />
 * ```
 */
export const McpManager: Component<McpManagerProps> = (props) => {
  const [selectedServer, setSelectedServer] = createSignal<string | null>(null);
  const [showAddDialog, setShowAddDialog] = createSignal(false);
  const [oauthConfig, setOauthConfig] = createSignal<{
    config: OAuthConfig;
    serverId: string;
    serverName: string;
  } | null>(null);

  /**
   * Get the currently selected server object
   */
  const selectedServerData = (): McpServer | undefined => {
    const id = selectedServer();
    if (!id) return undefined;
    return mcpStore.servers.find((s) => s.id === id);
  };

  /**
   * Handle server connection request
   */
  const handleConnect = async (serverId: string) => {
    const server = mcpStore.servers.find((s) => s.id === serverId);
    if (!server) return;

    try {
      await mcpStore.connectServer(serverId);
    } catch (error) {
      // Error is handled by the store
      const errorMessage = error instanceof Error ? error.message : String(error);
      if (errorMessage.includes("oauth") || errorMessage.includes("OAuth")) {
        // Server requires OAuth, this would be handled by showing OAuthDialog
        // In a real implementation, the server config would contain OAuth details
      }
    }
  };

  /**
   * Handle server disconnection request
   */
  const handleDisconnect = async (serverId: string) => {
    try {
      await mcpStore.disconnectServer(serverId);
    } catch {
      // Error is handled by the store
    }
  };

  /**
   * Handle server removal request
   */
  const handleRemove = async (serverId: string) => {
    // Clear selection if removing selected server
    if (selectedServer() === serverId) {
      setSelectedServer(null);
    }

    try {
      await mcpStore.removeServer(serverId);
    } catch {
      // Error is handled by the store
    }
  };

  /**
   * Handle OAuth completion
   */
  const handleOAuthComplete = async (code: string) => {
    const oauth = oauthConfig();
    if (!oauth) return;

    try {
      await mcpStore.completeOAuth(oauth.serverId, code);
      setOauthConfig(null);
    } catch {
      // Error is handled by the store
    }
  };

  /**
   * Handle refresh/reload of servers
   */
  const handleRefresh = async () => {
    try {
      await mcpStore.loadServers();
    } catch {
      // Error is handled by the store
    }
  };

  /**
   * Handle adding a new server
   */
  const handleAddServer = () => {
    setShowAddDialog(true);
  };

  return (
    <div class={`flex h-full flex-col ${props.class ?? ""}`}>
      {/* Header */}
      <div class="flex items-center justify-between border-b border-border px-4 py-3">
        <h2 class="font-semibold text-foreground">MCP Servers</h2>
        <div class="flex items-center gap-2">
          <button
            type="button"
            onClick={handleRefresh}
            disabled={mcpStore.isLoading}
            class="rounded-md p-2 text-muted-foreground transition-colors hover:bg-accent hover:text-foreground focus:outline-none focus:ring-2 focus:ring-primary focus:ring-offset-2 focus:ring-offset-background disabled:cursor-not-allowed disabled:opacity-50"
            aria-label="Refresh servers"
            title="Refresh servers"
          >
            <RefreshIcon class={mcpStore.isLoading ? "animate-spin" : ""} />
          </button>
          <button
            type="button"
            onClick={handleAddServer}
            class="flex items-center gap-1.5 rounded-md bg-primary px-3 py-1.5 text-sm text-primary-foreground transition-colors hover:bg-primary/90 focus:outline-none focus:ring-2 focus:ring-primary focus:ring-offset-2 focus:ring-offset-background"
          >
            <PlusIcon />
            Add Server
          </button>
        </div>
      </div>

      {/* Error banner */}
      <Show when={mcpStore.error}>
        <div class="flex items-center gap-2 border-b border-destructive/30 bg-destructive/10 px-4 py-2">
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
            class="flex-shrink-0 text-destructive"
            aria-hidden="true"
          >
            <circle cx="12" cy="12" r="10" />
            <path d="M12 8v4" />
            <path d="M12 16h.01" />
          </svg>
          <p class="flex-1 text-sm text-destructive">{mcpStore.error}</p>
          <button
            type="button"
            onClick={() => mcpStore.clearError()}
            class="rounded p-1 text-destructive hover:bg-destructive/10 focus:outline-none"
            aria-label="Dismiss error"
          >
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
              aria-hidden="true"
            >
              <path d="M18 6 6 18" />
              <path d="m6 6 12 12" />
            </svg>
          </button>
        </div>
      </Show>

      {/* Server list */}
      <div class="flex-1 overflow-auto p-4">
        <ServerList
          servers={mcpStore.servers}
          selectedId={selectedServer()}
          onSelect={setSelectedServer}
          onConnect={handleConnect}
          onDisconnect={handleDisconnect}
          onRemove={handleRemove}
          isLoading={mcpStore.isLoading}
        />
      </div>

      {/* Tool browser (when server selected) */}
      <Show when={selectedServerData()}>
        {(server) => <ToolBrowser server={server()} maxHeight={240} />}
      </Show>

      {/* OAuth dialog */}
      <Show when={oauthConfig()}>
        {(oauth) => (
          <OAuthDialog
            open={true}
            onOpenChange={(open) => {
              if (!open) setOauthConfig(null);
            }}
            config={oauth().config}
            onComplete={handleOAuthComplete}
            serverName={oauth().serverName}
          />
        )}
      </Show>

      {/* Add server dialog placeholder - would be implemented separately */}
      <Show when={showAddDialog()}>
        {/* In a full implementation, this would be an AddServerDialog component */}
        <div class="fixed inset-0 z-40 bg-black/50" onClick={() => setShowAddDialog(false)} />
        <div class="fixed left-1/2 top-1/2 z-50 w-full max-w-sm -translate-x-1/2 -translate-y-1/2 rounded-lg border border-border bg-background p-6 shadow-lg">
          <h3 class="text-lg font-semibold text-foreground">Add MCP Server</h3>
          <p class="mt-2 text-sm text-muted-foreground">
            Server configuration dialog will be implemented here.
          </p>
          <div class="mt-6 flex justify-end">
            <button
              type="button"
              onClick={() => setShowAddDialog(false)}
              class="rounded-md px-4 py-2 text-sm transition-colors hover:bg-accent focus:outline-none focus:ring-2 focus:ring-primary"
            >
              Close
            </button>
          </div>
        </div>
      </Show>
    </div>
  );
};
