/**
 * MCP Store for managing MCP server state
 *
 * Provides reactive state management for:
 * - MCP server connections via Tauri commands
 * - Connection status tracking
 * - Tool and resource management
 * - Event-driven state updates
 */

import { createStore } from "solid-js/store";
import type {
  McpServer,
  McpServerStatus,
  McpServerConfig,
  McpTool,
  McpResource,
} from "../lib/bindings";
import * as tauri from "../lib/tauri";

/**
 * MCP store state shape
 */
interface McpState {
  /** List of configured MCP servers */
  servers: McpServer[];
  /** Whether the store is currently loading */
  isLoading: boolean;
  /** Error message from last failed operation */
  error: string | null;
  /** Current session ID for Tauri commands */
  sessionId: string | null;
}

/**
 * Initial state
 */
const initialState: McpState = {
  servers: [],
  isLoading: false,
  error: null,
  sessionId: null,
};

const [state, setState] = createStore<McpState>(initialState);

/**
 * Generate a unique server ID
 */
function generateServerId(): string {
  return `mcp-${Date.now()}-${Math.random().toString(36).substring(2, 9)}`;
}

/**
 * Clear any existing error state
 */
function clearError(): void {
  if (state.error !== null) {
    setState("error", null);
  }
}

/**
 * Set error state with proper string conversion
 */
function setError(error: unknown): void {
  const errorMessage = error instanceof Error ? error.message : String(error);
  setState("error", errorMessage);
}

/**
 * Find server index by ID
 */
function findServerIndex(serverId: string): number {
  return state.servers.findIndex((s) => s.id === serverId);
}

/**
 * Find server index by name
 */
function findServerIndexByName(serverName: string): number {
  return state.servers.findIndex((s) => s.name === serverName);
}

/**
 * Update a server's status
 */
function updateServerStatus(serverId: string, status: McpServerStatus, error?: string): void {
  const index = findServerIndex(serverId);
  if (index === -1) return;

  setState("servers", index, (server) => ({
    ...server,
    status,
    error: error ?? undefined,
    lastConnected: status === "connected" ? new Date().toISOString() : server.lastConnected,
  }));
}

/**
 * Update a server's tools
 */
function updateServerTools(serverId: string, tools: McpTool[]): void {
  const index = findServerIndex(serverId);
  if (index === -1) return;

  setState("servers", index, "tools", tools);
}

/**
 * Update a server's resources
 */
function updateServerResources(serverId: string, resources: McpResource[]): void {
  const index = findServerIndex(serverId);
  if (index === -1) return;

  setState("servers", index, "resources", resources);
}

/**
 * MCP store with reactive getters and async actions
 */
export const mcpStore = {
  // ========================================
  // Getters
  // ========================================

  /** Get all configured servers */
  get servers(): McpServer[] {
    return state.servers;
  },

  /** Get connected servers only */
  get connectedServers(): McpServer[] {
    return state.servers.filter((s) => s.status === "connected");
  },

  /** Get servers with errors */
  get errorServers(): McpServer[] {
    return state.servers.filter((s) => s.status === "error");
  },

  /** Check if any server is connecting */
  get hasConnecting(): boolean {
    return state.servers.some((s) => s.status === "connecting");
  },

  /** Get all available tools across connected servers */
  get allTools(): Array<{ server: McpServer; tool: McpTool }> {
    const result: Array<{ server: McpServer; tool: McpTool }> = [];
    for (const server of state.servers) {
      if (server.status === "connected") {
        for (const tool of server.tools) {
          result.push({ server, tool });
        }
      }
    }
    return result;
  },

  /** Get whether the store is loading */
  get isLoading(): boolean {
    return state.isLoading;
  },

  /** Get current error message */
  get error(): string | null {
    return state.error;
  },

  // ========================================
  // Session Management
  // ========================================

  /**
   * Set the current session ID for Tauri commands
   */
  setSessionId(sessionId: string | null): void {
    setState("sessionId", sessionId);
  },

  /**
   * Get the current session ID
   */
  getSessionId(): string | null {
    return state.sessionId;
  },

  // ========================================
  // Actions - Server Management
  // ========================================

  /**
   * Load all configured servers via Tauri
   * Triggers list_mcp_tools operation - results come via events
   */
  async loadServers(): Promise<void> {
    const sessionId = state.sessionId;
    if (!sessionId) {
      return;
    }

    setState("isLoading", true);
    clearError();

    try {
      await tauri.listMcpTools(sessionId);
    } catch (error) {
      setError(error);
      throw error;
    } finally {
      setState("isLoading", false);
    }
  },

  /**
   * Reload all MCP servers via Tauri
   * Triggers server reconnection and refreshes tool lists
   */
  async reloadServers(): Promise<void> {
    const sessionId = state.sessionId;
    if (!sessionId) {
      return;
    }

    setState("isLoading", true);
    clearError();

    try {
      await tauri.reloadMcpServers(sessionId);
    } catch (error) {
      setError(error);
      throw error;
    } finally {
      setState("isLoading", false);
    }
  },

  /**
   * Add a new server configuration
   *
   * @param config - Server configuration
   * @returns The created server ID
   */
  async addServer(config: McpServerConfig): Promise<string> {
    clearError();

    const newServer: McpServer = {
      id: generateServerId(),
      name: config.name,
      url: config.url,
      status: "disconnected",
      tools: [],
      resources: [],
    };

    setState("servers", (servers) => [...servers, newServer]);

    if (config.autoConnect) {
      try {
        await this.connectServer(newServer.id);
      } catch {
        // Connection failure is handled by connectServer
      }
    }

    return newServer.id;
  },

  /**
   * Connect to an MCP server via Tauri enable command
   *
   * @param serverId - Server ID to connect
   */
  async connectServer(serverId: string): Promise<void> {
    const index = findServerIndex(serverId);
    if (index === -1) {
      throw new Error(`Server not found: ${serverId}`);
    }

    const server = state.servers[index];
    if (server.status === "connected" || server.status === "connecting") {
      return;
    }

    const sessionId = state.sessionId;
    if (!sessionId) {
      throw new Error("No active session");
    }

    updateServerStatus(serverId, "connecting");
    clearError();

    try {
      await tauri.enableMcpServer(sessionId, server.name);
      updateServerStatus(serverId, "connected");
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      updateServerStatus(serverId, "error", errorMessage);
      setError(error);
      throw error;
    }
  },

  /**
   * Disconnect from an MCP server via Tauri disable command
   *
   * @param serverId - Server ID to disconnect
   */
  async disconnectServer(serverId: string): Promise<void> {
    const index = findServerIndex(serverId);
    if (index === -1) {
      throw new Error(`Server not found: ${serverId}`);
    }

    const server = state.servers[index];
    if (server.status === "disconnected") {
      return;
    }

    const sessionId = state.sessionId;
    if (!sessionId) {
      throw new Error("No active session");
    }

    try {
      await tauri.disableMcpServer(sessionId, server.name);
      updateServerTools(serverId, []);
      updateServerResources(serverId, []);
      updateServerStatus(serverId, "disconnected");
    } catch (error) {
      setError(error);
      throw error;
    }
  },

  /**
   * Remove a server configuration
   *
   * @param serverId - Server ID to remove
   */
  async removeServer(serverId: string): Promise<void> {
    const index = findServerIndex(serverId);
    if (index === -1) {
      throw new Error(`Server not found: ${serverId}`);
    }

    const server = state.servers[index];

    if (server.status === "connected" || server.status === "connecting") {
      try {
        await this.disconnectServer(serverId);
      } catch {
        // Continue with removal even if disconnect fails
      }
    }

    setState("servers", (servers) => servers.filter((s) => s.id !== serverId));
  },

  // ========================================
  // Actions - Event Handlers
  // ========================================

  /**
   * Handle MCP startup update event from backend
   *
   * @param serverName - Name of the server
   * @param statusState - Status state from event
   * @param error - Optional error message
   */
  handleStartupUpdate(
    serverName: string,
    statusState: "starting" | "ready" | "failed" | "cancelled",
    error?: string
  ): void {
    let index = findServerIndexByName(serverName);

    if (index === -1) {
      const newServer: McpServer = {
        id: generateServerId(),
        name: serverName,
        status: "disconnected",
        tools: [],
        resources: [],
      };
      setState("servers", (servers) => [...servers, newServer]);
      index = state.servers.length - 1;
    }

    let status: McpServerStatus;
    switch (statusState) {
      case "starting":
        status = "connecting";
        break;
      case "ready":
        status = "connected";
        break;
      case "failed":
        status = "error";
        break;
      case "cancelled":
        status = "disconnected";
        break;
      default:
        status = "disconnected";
    }

    setState("servers", index, (server) => ({
      ...server,
      status,
      error: error ?? undefined,
      lastConnected: status === "connected" ? new Date().toISOString() : server.lastConnected,
    }));
  },

  /**
   * Handle MCP list tools response event from backend
   *
   * @param tools - Map of server name to tool definitions
   */
  handleListToolsResponse(
    tools: Record<
      string,
      Array<{ name: string; description?: string | null; input_schema?: unknown }>
    >
  ): void {
    for (const [serverName, serverTools] of Object.entries(tools)) {
      let index = findServerIndexByName(serverName);

      if (index === -1) {
        const newServer: McpServer = {
          id: generateServerId(),
          name: serverName,
          status: "connected",
          tools: [],
          resources: [],
        };
        setState("servers", (servers) => [...servers, newServer]);
        index = state.servers.length - 1;
      }

      const mappedTools: McpTool[] = serverTools.map((t) => ({
        name: t.name,
        description: t.description ?? undefined,
        inputSchema: t.input_schema as Record<string, unknown> | undefined,
      }));

      setState("servers", index, "tools", mappedTools);
      setState("servers", index, "status", "connected");
    }
  },

  // ========================================
  // Actions - OAuth
  // ========================================

  /**
   * Complete OAuth authentication for a server
   *
   * @param serverId - Server ID
   * @param code - OAuth authorization code
   */
  async completeOAuth(serverId: string, code: string): Promise<void> {
    const index = findServerIndex(serverId);
    if (index === -1) {
      throw new Error(`Server not found: ${serverId}`);
    }

    try {
      // OAuth code would be exchanged for token in a real implementation
      // For now, attempt connection after acknowledging the code
      void code;
      await this.connectServer(serverId);
    } catch (error) {
      setError(error);
      throw error;
    }
  },

  // ========================================
  // Actions - Tool Invocation
  // ========================================

  /**
   * Get a specific server by ID
   *
   * @param serverId - Server ID to find
   */
  getServer(serverId: string): McpServer | undefined {
    return state.servers.find((s) => s.id === serverId);
  },

  /**
   * Find a tool by name across all connected servers
   *
   * @param toolName - Tool name to find
   */
  findTool(toolName: string): { server: McpServer; tool: McpTool } | undefined {
    for (const server of state.servers) {
      if (server.status !== "connected") continue;
      const tool = server.tools.find((t) => t.name === toolName);
      if (tool) {
        return { server, tool };
      }
    }
    return undefined;
  },

  // ========================================
  // Actions - Error Management
  // ========================================

  /**
   * Clear the current error state
   */
  clearError(): void {
    clearError();
  },

  /**
   * Reset the store to initial state
   */
  reset(): void {
    setState(initialState);
  },
};

/**
 * Hook-based MCP store for session-bound usage
 *
 * @param sessionId - Accessor function that returns the current session ID
 * @returns Object with reactive state and action methods
 */
export function useMcpStore(sessionId: () => string | null) {
  const loadServers = async (): Promise<void> => {
    const id = sessionId();
    if (!id) {
      return;
    }

    setState("isLoading", true);
    setState("error", null);

    try {
      await tauri.listMcpTools(id);
    } catch (err) {
      setError(err);
    } finally {
      setState("isLoading", false);
    }
  };

  const reloadServers = async (): Promise<void> => {
    const id = sessionId();
    if (!id) {
      return;
    }

    setState("isLoading", true);
    setState("error", null);

    try {
      await tauri.reloadMcpServers(id);
    } catch (err) {
      setError(err);
    } finally {
      setState("isLoading", false);
    }
  };

  const enableServer = async (serverName: string): Promise<void> => {
    const id = sessionId();
    if (!id) {
      return;
    }

    try {
      await tauri.enableMcpServer(id, serverName);
      const index = findServerIndexByName(serverName);
      if (index !== -1) {
        setState("servers", index, "status", "connected");
      }
    } catch (err) {
      setError(err);
    }
  };

  const disableServer = async (serverName: string): Promise<void> => {
    const id = sessionId();
    if (!id) {
      return;
    }

    try {
      await tauri.disableMcpServer(id, serverName);
      const index = findServerIndexByName(serverName);
      if (index !== -1) {
        setState("servers", index, "status", "disconnected");
      }
    } catch (err) {
      setError(err);
    }
  };

  return {
    get servers() {
      return state.servers;
    },
    get loading() {
      return state.isLoading;
    },
    get error() {
      return state.error;
    },
    loadServers,
    reloadServers,
    enableServer,
    disableServer,
    clearError: mcpStore.clearError,
    reset: mcpStore.reset,
  };
}
