/**
 * MCP (Model Context Protocol) type definitions
 *
 * Provides type definitions for MCP server management,
 * tool browsing, and OAuth authentication flows.
 */

// ============================================================
// Server Types
// ============================================================

/**
 * Connection status for an MCP server
 */
export type McpServerStatus = "connected" | "disconnected" | "connecting" | "error";

/**
 * Represents an MCP server connection
 */
export interface McpServer {
  /** Unique identifier for the server */
  id: string;
  /** Display name of the server */
  name: string;
  /** Optional description of the server's purpose */
  description?: string;
  /** Current connection status */
  status: McpServerStatus;
  /** Server URL endpoint */
  url?: string;
  /** Tools available from this server */
  tools: McpTool[];
  /** Resources provided by this server */
  resources: McpResource[];
  /** ISO timestamp of last successful connection */
  lastConnected?: string;
  /** Error message if status is 'error' */
  error?: string;
}

// ============================================================
// Tool Types
// ============================================================

/**
 * Represents a tool available from an MCP server
 */
export interface McpTool {
  /** Tool name (used for invocation) */
  name: string;
  /** Human-readable description of the tool */
  description?: string;
  /** JSON Schema defining the tool's input parameters */
  inputSchema?: Record<string, unknown>;
}

// ============================================================
// Resource Types
// ============================================================

/**
 * Represents a resource available from an MCP server
 */
export interface McpResource {
  /** URI identifying the resource */
  uri: string;
  /** Display name of the resource */
  name: string;
  /** MIME type of the resource content */
  mimeType?: string;
  /** Optional description of the resource */
  description?: string;
}

// ============================================================
// OAuth Types
// ============================================================

/**
 * Configuration for OAuth authentication flow
 */
export interface OAuthConfig {
  /** OAuth authorization endpoint URL */
  authUrl: string;
  /** OAuth client ID */
  clientId: string;
  /** Requested OAuth scopes */
  scopes: string[];
  /** Redirect URI for OAuth callback */
  redirectUri: string;
}

/**
 * Result of a successful OAuth flow
 */
export interface OAuthResult {
  /** Authorization code from OAuth provider */
  code: string;
  /** State parameter for CSRF protection */
  state?: string;
}

/**
 * OAuth callback message received from popup window
 */
export interface OAuthCallbackMessage {
  /** Message type identifier */
  type: "oauth_callback";
  /** Authorization code if successful */
  code?: string;
  /** Error code if failed */
  error?: string;
  /** Human-readable error description */
  errorDescription?: string;
}

// ============================================================
// Server Configuration Types
// ============================================================

/**
 * Configuration for adding a new MCP server
 */
export interface McpServerConfig {
  /** Display name for the server */
  name: string;
  /** Server URL endpoint */
  url: string;
  /** Optional OAuth configuration */
  oauth?: OAuthConfig;
  /** Whether to connect immediately after adding */
  autoConnect?: boolean;
}

/**
 * Server connection options
 */
export interface McpConnectionOptions {
  /** Connection timeout in milliseconds */
  timeout?: number;
  /** Whether to retry on failure */
  retry?: boolean;
  /** Maximum retry attempts */
  maxRetries?: number;
}
