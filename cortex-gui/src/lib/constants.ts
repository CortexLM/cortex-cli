/**
 * Application constants
 *
 * Centralized configuration values for the Cortex application.
 * All magic numbers and configuration strings should be defined here.
 */

/** Application name */
export const APP_NAME = "Cortex";

/** Application version - should match package.json and tauri.conf.json */
export const APP_VERSION = "0.1.0";

/** API base URL for non-Tauri environments */
export const API_BASE_URL = import.meta.env.VITE_API_URL || "http://localhost:3000";

/**
 * Feature flags for conditional functionality
 * These can be toggled for staged rollouts or environment-specific builds
 */
export const FEATURES = {
  /** Enable MCP (Model Context Protocol) integration */
  MCP_ENABLED: true,
  /** Enable Git integration features */
  GIT_INTEGRATION: true,
  /** Enable multiple concurrent sessions */
  MULTI_SESSION: true,
  /** Enable integrated terminal */
  TERMINAL: true,
} as const;

/**
 * Application limits to prevent resource exhaustion
 */
export const LIMITS = {
  /** Maximum characters allowed in a single message */
  MAX_MESSAGE_LENGTH: 100000,
  /** Maximum number of concurrent sessions */
  MAX_SESSIONS: 50,
  /** Maximum undo history depth */
  MAX_UNDO_STACK: 50,
  /** Maximum number of checkpoints per session */
  MAX_CHECKPOINTS: 100,
} as const;

/**
 * Keyboard shortcuts using 'mod' for cross-platform support
 * 'mod' resolves to Cmd on macOS and Ctrl on Windows/Linux
 */
export const SHORTCUTS = {
  /** Create new session */
  NEW_SESSION: "mod+n",
  /** Close current session */
  CLOSE_SESSION: "mod+w",
  /** Toggle sidebar visibility */
  TOGGLE_SIDEBAR: "mod+b",
  /** Toggle terminal panel */
  TOGGLE_TERMINAL: "mod+`",
  /** Open command palette */
  COMMAND_PALETTE: "mod+k",
  /** Open settings */
  SETTINGS: "mod+,",
  /** Undo last action */
  UNDO: "mod+z",
  /** Redo last undone action */
  REDO: "mod+shift+z",
  /** Send message in chat */
  SEND_MESSAGE: "enter",
  /** Insert new line in chat input */
  NEW_LINE: "shift+enter",
} as const;

/**
 * LocalStorage keys for persisting user preferences
 */
export const STORAGE_KEYS = {
  /** Theme preference (light/dark/system) */
  THEME: "cortex-theme",
  /** Sidebar width in pixels */
  SIDEBAR_WIDTH: "cortex-sidebar-width",
  /** Context panel width in pixels */
  CONTEXT_PANEL_WIDTH: "cortex-context-width",
  /** Recently accessed session IDs */
  RECENT_SESSIONS: "cortex-recent-sessions",
} as const;
