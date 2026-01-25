/**
 * Multi-Session Store
 *
 * Manages state for multiple concurrent chat sessions with Tauri backend integration.
 * Provides tab management, session forking, undo/redo, and context compaction.
 */

import { createStore } from "solid-js/store";
import * as tauri from "../lib/tauri";

/**
 * Represents a tab in the multi-session interface.
 */
export interface Tab {
  /** Unique identifier for the tab */
  id: string;
  /** Associated session ID in the backend */
  sessionId: string;
  /** Display title for the tab */
  title: string;
  /** Whether this tab is currently active */
  isActive: boolean;
  /** Whether the tab has unsaved changes */
  isDirty: boolean;
  /** Whether undo is available for this session */
  canUndo: boolean;
  /** Whether redo is available for this session */
  canRedo: boolean;
}

/**
 * Multi-session store state shape
 */
interface MultiSessionState {
  /** List of all open tabs */
  tabs: Tab[];
  /** ID of the currently active tab */
  activeTabId: string | null;
  /** Whether an async operation is in progress */
  loading: boolean;
  /** Error message from the last failed operation */
  error: string | null;
}

const [state, setState] = createStore<MultiSessionState>({
  tabs: [],
  activeTabId: null,
  loading: false,
  error: null,
});

// ============================================================
// Tab Management
// ============================================================

/**
 * Add a new tab for a session.
 *
 * @param sessionId - The backend session ID
 * @param title - Optional display title for the tab
 * @returns The unique tab ID
 */
function addTab(sessionId: string, title?: string): string {
  const id = crypto.randomUUID();
  const newTab: Tab = {
    id,
    sessionId,
    title: title || `Session ${state.tabs.length + 1}`,
    isActive: true,
    isDirty: false,
    canUndo: false,
    canRedo: false,
  };

  // Deactivate all existing tabs
  setState("tabs", () => true, "isActive", false);
  setState("tabs", (prev) => [...prev, newTab]);
  setState("activeTabId", id);

  return id;
}

/**
 * Close a tab by ID.
 *
 * @param tabId - The tab ID to close
 */
function closeTab(tabId: string): void {
  const tabIndex = state.tabs.findIndex((t) => t.id === tabId);
  if (tabIndex === -1) {
    return;
  }

  setState("tabs", (prev) => prev.filter((t) => t.id !== tabId));

  // If we closed the active tab, activate another
  if (state.activeTabId === tabId && state.tabs.length > 0) {
    const newActiveIndex = Math.min(tabIndex, state.tabs.length - 1);
    const newActiveTab = state.tabs[newActiveIndex];
    if (newActiveTab) {
      activateTab(newActiveTab.id);
    }
  } else if (state.tabs.length === 0) {
    setState("activeTabId", null);
  }
}

/**
 * Activate a tab by ID, deactivating all others.
 *
 * @param tabId - The tab ID to activate
 */
function activateTab(tabId: string): void {
  const tabExists = state.tabs.some((t) => t.id === tabId);
  if (!tabExists) {
    return;
  }

  setState("tabs", () => true, "isActive", false);
  setState("tabs", (t) => t.id === tabId, "isActive", true);
  setState("activeTabId", tabId);
}

/**
 * Update a tab's display title.
 *
 * @param tabId - The tab ID to update
 * @param title - The new title
 */
function updateTabTitle(tabId: string, title: string): void {
  setState("tabs", (t) => t.id === tabId, "title", title);
}

/**
 * Set a tab's dirty state.
 *
 * @param tabId - The tab ID to update
 * @param isDirty - Whether the tab has unsaved changes
 */
function setTabDirty(tabId: string, isDirty: boolean): void {
  setState("tabs", (t) => t.id === tabId, "isDirty", isDirty);
}

// ============================================================
// Session Operations (Connected to Tauri)
// ============================================================

/**
 * Fork a tab's session at an optional message index.
 * Creates a new tab for the forked session.
 *
 * @param tabId - The tab ID to fork from
 * @param messageIndex - Optional message index to fork from
 */
async function forkTab(tabId: string, messageIndex?: number): Promise<void> {
  const tab = state.tabs.find((t) => t.id === tabId);
  if (!tab) {
    setState("error", "Tab not found");
    return;
  }

  setState("loading", true);
  setState("error", null);

  try {
    const forkPointMessageId = messageIndex !== undefined ? String(messageIndex) : undefined;
    const forkedSession = await tauri.forkSession(tab.sessionId, forkPointMessageId);
    addTab(forkedSession.session_id, `Fork of ${tab.title}`);
  } catch (err) {
    const errorMessage = err instanceof Error ? err.message : "Failed to fork session";
    setState("error", errorMessage);
  } finally {
    setState("loading", false);
  }
}

/**
 * Undo the last turn in a tab's session.
 *
 * @param tabId - The tab ID to undo in
 */
async function undoInTab(tabId: string): Promise<void> {
  const tab = state.tabs.find((t) => t.id === tabId);
  if (!tab) {
    return;
  }

  try {
    await tauri.undoTurn(tab.sessionId);
  } catch (err) {
    const errorMessage = err instanceof Error ? err.message : "Failed to undo";
    setState("error", errorMessage);
  }
}

/**
 * Redo the last undone turn in a tab's session.
 *
 * @param tabId - The tab ID to redo in
 */
async function redoInTab(tabId: string): Promise<void> {
  const tab = state.tabs.find((t) => t.id === tabId);
  if (!tab) {
    return;
  }

  try {
    await tauri.redoTurn(tab.sessionId);
  } catch (err) {
    const errorMessage = err instanceof Error ? err.message : "Failed to redo";
    setState("error", errorMessage);
  }
}

/**
 * Compact the context window of a tab's session.
 *
 * @param tabId - The tab ID to compact
 */
async function compactInTab(tabId: string): Promise<void> {
  const tab = state.tabs.find((t) => t.id === tabId);
  if (!tab) {
    return;
  }

  try {
    await tauri.compactContext(tab.sessionId);
  } catch (err) {
    const errorMessage = err instanceof Error ? err.message : "Failed to compact";
    setState("error", errorMessage);
  }
}

/**
 * Load the timeline for a tab's session.
 *
 * @param tabId - The tab ID to load timeline for
 * @returns Array of timeline turns
 */
async function loadTimeline(tabId: string): Promise<tauri.TimelineTurn[]> {
  const tab = state.tabs.find((t) => t.id === tabId);
  if (!tab) {
    return [];
  }

  try {
    return await tauri.getSessionTimeline(tab.sessionId);
  } catch (err) {
    const errorMessage = err instanceof Error ? err.message : "Failed to load timeline";
    setState("error", errorMessage);
    return [];
  }
}

// ============================================================
// Event Handlers
// ============================================================

/**
 * Update undo/redo state for a session.
 * Called when receiving state updates from the backend.
 *
 * @param sessionId - The session ID to update
 * @param canUndo - Whether undo is available
 * @param canRedo - Whether redo is available
 */
function updateUndoRedoState(sessionId: string, canUndo: boolean, canRedo: boolean): void {
  setState("tabs", (t) => t.sessionId === sessionId, "canUndo", canUndo);
  setState("tabs", (t) => t.sessionId === sessionId, "canRedo", canRedo);
}

/**
 * Clear the current error state.
 */
function clearError(): void {
  setState("error", null);
}

// ============================================================
// Export Store
// ============================================================

/**
 * Multi-session store with reactive getters and actions.
 */
export const multiSessionStore = {
  // Getters
  get tabs(): Tab[] {
    return state.tabs;
  },
  get activeTabId(): string | null {
    return state.activeTabId;
  },
  get activeTab(): Tab | undefined {
    return state.tabs.find((t) => t.id === state.activeTabId);
  },
  get loading(): boolean {
    return state.loading;
  },
  get error(): string | null {
    return state.error;
  },

  // Tab management
  addTab,
  closeTab,
  activateTab,
  updateTabTitle,
  setTabDirty,

  // Session operations
  forkTab,
  undoInTab,
  redoInTab,
  compactInTab,
  loadTimeline,

  // Event handlers
  updateUndoRedoState,
  clearError,
};
