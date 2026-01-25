/**
 * Session store for managing Cortex agent sessions
 *
 * Provides reactive state management for sessions including:
 * - Loading and listing sessions
 * - Creating new sessions
 * - Deleting/closing sessions
 * - Tracking active session
 */

import { createStore } from "solid-js/store";
import { createSession, listSessions, deleteSession } from "../lib/tauri";
import type { SessionInfo, SessionConfig } from "../lib/bindings";

/**
 * Session store state shape
 */
interface SessionState {
  /** List of all available sessions */
  sessions: SessionInfo[];
  /** Currently active session identifier */
  activeSessionId: string | null;
  /** Loading state for async operations */
  isLoading: boolean;
  /** Error message from last failed operation */
  error: string | null;
}

const [state, setState] = createStore<SessionState>({
  sessions: [],
  activeSessionId: null,
  isLoading: false,
  error: null,
});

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
 * Session store with reactive getters and async actions
 */
export const sessionStore = {
  // ========================================
  // Getters
  // ========================================

  /** Get all sessions */
  get sessions(): SessionInfo[] {
    return state.sessions;
  },

  /** Get the currently active session */
  get activeSession(): SessionInfo | undefined {
    return state.sessions.find((s) => s.session_id === state.activeSessionId);
  },

  /** Get loading state */
  get isLoading(): boolean {
    return state.isLoading;
  },

  /** Get current error message */
  get error(): string | null {
    return state.error;
  },

  /** Get active session ID */
  get activeSessionId(): string | null {
    return state.activeSessionId;
  },

  // ========================================
  // Actions
  // ========================================

  /**
   * Load all available sessions from the backend
   */
  async loadSessions(): Promise<void> {
    setState("isLoading", true);
    clearError();

    try {
      const sessions = await listSessions();
      setState("sessions", sessions);
    } catch (error) {
      setError(error);
    } finally {
      setState("isLoading", false);
    }
  },

  /**
   * Create a new session with the given configuration
   *
   * @param config - Session configuration
   * @returns The created session info
   * @throws Re-throws errors after storing them in state
   */
  async createSession(config: SessionConfig): Promise<SessionInfo> {
    setState("isLoading", true);
    clearError();

    try {
      const session = await createSession(config);
      setState("sessions", (prev) => [...prev, session]);
      setState("activeSessionId", session.session_id);
      return session;
    } catch (error) {
      setError(error);
      throw error;
    } finally {
      setState("isLoading", false);
    }
  },

  /**
   * Delete/close a session by ID
   *
   * @param sessionId - The session identifier to close
   */
  async deleteSession(sessionId: string): Promise<void> {
    clearError();

    try {
      await deleteSession(sessionId);
      setState("sessions", (prev) => prev.filter((s) => s.session_id !== sessionId));

      if (state.activeSessionId === sessionId) {
        setState("activeSessionId", null);
      }
    } catch (error) {
      setError(error);
    }
  },

  /**
   * Set the active session by ID
   *
   * @param sessionId - The session identifier to activate, or null to deselect
   */
  setActiveSession(sessionId: string | null): void {
    setState("activeSessionId", sessionId);
  },

  /**
   * Clear the current error state
   */
  clearError(): void {
    clearError();
  },
};
