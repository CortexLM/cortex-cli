/**
 * Git store for managing checkpoints and git status
 *
 * Provides reactive state management for:
 * - Loading git repository status
 * - Managing automatic and manual checkpoints
 * - Restoring to previous checkpoints
 * - Staging and committing files
 */

import { createStore } from "solid-js/store";
import type { Checkpoint, GitStatus } from "../lib/bindings";
import * as tauri from "../lib/tauri";

/**
 * Log prefix for store logging
 */
const LOG_PREFIX = "[gitStore]";

/**
 * Git store state shape
 */
interface GitState {
  /** Current git repository status */
  status: GitStatus | null;
  /** List of available checkpoints, sorted by most recent first */
  checkpoints: Checkpoint[];
  /** Whether a git operation is in progress */
  isLoading: boolean;
  /** Error message from last failed operation */
  error: string | null;
  /** Current session ID for git operations */
  sessionId: string | null;
}

const [state, setState] = createStore<GitState>({
  status: null,
  checkpoints: [],
  isLoading: false,
  error: null,
  sessionId: null,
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
  console.error(LOG_PREFIX, "Operation failed", { error: errorMessage });
  setState("error", errorMessage);
}

/**
 * Git store with reactive getters and async actions
 */
export const gitStore = {
  // ========================================
  // Getters
  // ========================================

  /** Get current git status */
  get status(): GitStatus | null {
    return state.status;
  },

  /** Get all checkpoints */
  get checkpoints(): Checkpoint[] {
    return state.checkpoints;
  },

  /** Get loading state */
  get isLoading(): boolean {
    return state.isLoading;
  },

  /** Get current error message */
  get error(): string | null {
    return state.error;
  },

  /** Check if in a git repository */
  get hasRepository(): boolean {
    return state.status !== null;
  },

  /** Get latest checkpoint */
  get latestCheckpoint(): Checkpoint | undefined {
    return state.checkpoints[0];
  },

  /** Check if there are any checkpoints */
  get hasCheckpoints(): boolean {
    return state.checkpoints.length > 0;
  },

  /** Get count of pending changes */
  get pendingChangesCount(): number {
    if (state.status === null) {
      return 0;
    }
    return state.status.staged.length + state.status.modified.length;
  },

  // ========================================
  // Actions - Session Management
  // ========================================

  /**
   * Set the current session ID for git operations
   *
   * @param sessionId - The session identifier to use for git operations
   */
  setSessionId(sessionId: string | null): void {
    setState("sessionId", sessionId);
    if (sessionId === null) {
      this.reset();
    }
  },

  // ========================================
  // Actions - Status Management
  // ========================================

  /**
   * Load git status from the backend
   */
  async loadStatus(): Promise<void> {
    const sessionId = state.sessionId;
    if (sessionId === null) {
      console.warn(LOG_PREFIX, "Cannot load git status: no session ID set");
      return;
    }

    setState("isLoading", true);
    clearError();

    console.info(LOG_PREFIX, "Loading git status", { sessionId });

    try {
      const status = await tauri.getGitStatus(sessionId);
      setState("status", status);
      console.info(LOG_PREFIX, "Git status loaded", {
        branch: status.branch,
        staged: status.staged.length,
        modified: status.modified.length,
        untracked: status.untracked.length,
      });
    } catch (error) {
      setError(error);
    } finally {
      setState("isLoading", false);
    }
  },

  /**
   * Update git status directly from an event or external source
   *
   * @param status - The new git status
   */
  setStatus(status: GitStatus | null): void {
    console.info(LOG_PREFIX, "Setting git status", {
      branch: status?.branch ?? "none",
      hasConflicts: status?.hasConflicts ?? false,
    });
    setState("status", status);
  },

  // ========================================
  // Actions - Checkpoint Management
  // ========================================

  /**
   * Load checkpoints from the backend
   *
   * @param limit - Optional limit on the number of checkpoints to load
   */
  async loadCheckpoints(limit?: number): Promise<void> {
    const sessionId = state.sessionId;
    if (sessionId === null) {
      console.warn(LOG_PREFIX, "Cannot load checkpoints: no session ID set");
      return;
    }

    setState("isLoading", true);
    clearError();

    console.info(LOG_PREFIX, "Loading checkpoints", { sessionId, limit });

    try {
      const checkpoints = await tauri.listCheckpoints(sessionId, limit);
      setState("checkpoints", checkpoints);
      console.info(LOG_PREFIX, "Checkpoints loaded", { count: checkpoints.length });
    } catch (error) {
      setError(error);
    } finally {
      setState("isLoading", false);
    }
  },

  /**
   * Set checkpoints directly from an external source
   *
   * @param checkpoints - Array of checkpoints, sorted by most recent first
   */
  setCheckpoints(checkpoints: Checkpoint[]): void {
    console.info(LOG_PREFIX, "Setting checkpoints", {
      count: checkpoints.length,
    });
    setState("checkpoints", checkpoints);
  },

  /**
   * Add a new checkpoint to the beginning of the list
   *
   * @param checkpoint - The checkpoint to add
   */
  addCheckpoint(checkpoint: Checkpoint): void {
    console.info(LOG_PREFIX, "Adding checkpoint", {
      id: checkpoint.id,
      message: checkpoint.message,
      isAutomatic: checkpoint.isAutomatic,
    });
    setState("checkpoints", (prev) => [checkpoint, ...prev]);
  },

  /**
   * Create a new checkpoint with a custom message
   *
   * @param message - The checkpoint message
   * @returns Promise resolving to the created checkpoint
   */
  async createCheckpoint(message: string): Promise<Checkpoint | null> {
    const sessionId = state.sessionId;
    if (sessionId === null) {
      console.warn(LOG_PREFIX, "Cannot create checkpoint: no session ID set");
      return null;
    }

    const trimmedMessage = message.trim();
    if (trimmedMessage.length === 0) {
      const error = "Checkpoint message cannot be empty";
      console.warn(LOG_PREFIX, error);
      setState("error", error);
      return null;
    }

    clearError();

    console.info(LOG_PREFIX, "Creating checkpoint", { sessionId, message: trimmedMessage });

    try {
      const checkpoint = await tauri.createCheckpoint(sessionId, trimmedMessage);
      setState("checkpoints", (prev) => [checkpoint, ...prev]);
      console.info(LOG_PREFIX, "Checkpoint created", {
        id: checkpoint.id,
        hash: checkpoint.hash,
      });
      return checkpoint;
    } catch (error) {
      setError(error);
      return null;
    }
  },

  /**
   * Restore to a specific checkpoint
   *
   * @param checkpointId - ID of the checkpoint to restore
   */
  async restoreCheckpoint(checkpointId: string): Promise<void> {
    const sessionId = state.sessionId;
    if (sessionId === null) {
      const error = "Cannot restore checkpoint: no session ID set";
      console.error(LOG_PREFIX, error);
      setState("error", error);
      throw new Error(error);
    }

    const checkpoint = state.checkpoints.find((cp) => cp.id === checkpointId);
    if (checkpoint === undefined) {
      const error = `Checkpoint not found: ${checkpointId}`;
      console.error(LOG_PREFIX, error);
      setState("error", error);
      throw new Error(error);
    }

    setState("isLoading", true);
    clearError();

    console.info(LOG_PREFIX, "Restoring checkpoint", {
      id: checkpointId,
      hash: checkpoint.hash,
      message: checkpoint.message,
    });

    try {
      await tauri.restoreCheckpoint(sessionId, checkpointId);

      console.info(LOG_PREFIX, "Checkpoint restored successfully", {
        id: checkpointId,
      });

      // Reload status after restore
      await this.loadStatus();
    } catch (error) {
      setError(error);
      throw error;
    } finally {
      setState("isLoading", false);
    }
  },

  // ========================================
  // Actions - Staging
  // ========================================

  /**
   * Stage files for commit
   *
   * @param files - Array of file paths to stage
   */
  async stageFiles(files: string[]): Promise<void> {
    if (files.length === 0) {
      return;
    }

    const sessionId = state.sessionId;
    if (sessionId === null) {
      const error = "Cannot stage files: no session ID set";
      console.error(LOG_PREFIX, error);
      setState("error", error);
      throw new Error(error);
    }

    clearError();

    console.info(LOG_PREFIX, "Staging files", { sessionId, count: files.length, files });

    try {
      await tauri.stageFiles(sessionId, files);

      // Optimistic update: move files from modified to staged
      if (state.status !== null) {
        setState("status", (prev) => {
          if (prev === null) {
            return prev;
          }

          const newStaged = [...prev.staged];
          const newModified = prev.modified.filter((f) => !files.includes(f));
          const newUntracked = prev.untracked.filter((f) => !files.includes(f));

          for (const file of files) {
            if (!newStaged.includes(file)) {
              newStaged.push(file);
            }
          }

          return {
            ...prev,
            staged: newStaged,
            modified: newModified,
            untracked: newUntracked,
          };
        });
      }

      console.info(LOG_PREFIX, "Files staged successfully");
    } catch (error) {
      setError(error);
      throw error;
    }
  },

  /**
   * Unstage files from the staging area
   *
   * @param files - Array of file paths to unstage
   */
  async unstageFiles(files: string[]): Promise<void> {
    if (files.length === 0) {
      return;
    }

    const sessionId = state.sessionId;
    if (sessionId === null) {
      const error = "Cannot unstage files: no session ID set";
      console.error(LOG_PREFIX, error);
      setState("error", error);
      throw new Error(error);
    }

    clearError();

    console.info(LOG_PREFIX, "Unstaging files", { sessionId, count: files.length, files });

    try {
      await tauri.unstageFiles(sessionId, files);

      // Optimistic update: move files from staged to modified
      if (state.status !== null) {
        setState("status", (prev) => {
          if (prev === null) {
            return prev;
          }

          const newStaged = prev.staged.filter((f) => !files.includes(f));
          const newModified = [...prev.modified];

          for (const file of files) {
            if (!newModified.includes(file)) {
              newModified.push(file);
            }
          }

          return {
            ...prev,
            staged: newStaged,
            modified: newModified,
          };
        });
      }

      console.info(LOG_PREFIX, "Files unstaged successfully");
    } catch (error) {
      setError(error);
      throw error;
    }
  },

  // ========================================
  // Actions - Commits
  // ========================================

  /**
   * Create a commit with the staged files
   *
   * @param message - Commit message
   * @returns Promise resolving to the commit hash
   */
  async commit(message: string): Promise<string | null> {
    const sessionId = state.sessionId;
    if (sessionId === null) {
      const error = "Cannot commit: no session ID set";
      console.error(LOG_PREFIX, error);
      setState("error", error);
      throw new Error(error);
    }

    if (state.status === null || state.status.staged.length === 0) {
      const error = "No files staged for commit";
      console.warn(LOG_PREFIX, error);
      setState("error", error);
      throw new Error(error);
    }

    const trimmedMessage = message.trim();
    if (trimmedMessage.length === 0) {
      const error = "Commit message cannot be empty";
      console.warn(LOG_PREFIX, error);
      setState("error", error);
      throw new Error(error);
    }

    setState("isLoading", true);
    clearError();

    console.info(LOG_PREFIX, "Creating commit", {
      sessionId,
      message: trimmedMessage,
      stagedFilesCount: state.status.staged.length,
    });

    try {
      const commitHash = await tauri.createCommit(sessionId, trimmedMessage);

      // Optimistic update: clear staged files
      setState("status", (prev) => {
        if (prev === null) {
          return prev;
        }
        return {
          ...prev,
          staged: [],
        };
      });

      console.info(LOG_PREFIX, "Commit created successfully", { hash: commitHash });

      // Reload checkpoints to include the new commit
      await this.loadCheckpoints();

      return commitHash;
    } catch (error) {
      setError(error);
      throw error;
    } finally {
      setState("isLoading", false);
    }
  },

  // ========================================
  // Actions - Utility
  // ========================================

  /**
   * Clear the current error state
   */
  clearError(): void {
    clearError();
  },

  /**
   * Reset all git state
   * Useful when switching sessions or closing the git panel
   */
  reset(): void {
    console.info(LOG_PREFIX, "Resetting git state");
    setState({
      status: null,
      checkpoints: [],
      isLoading: false,
      error: null,
      sessionId: null,
    });
  },

  /**
   * Refresh all git data (status and checkpoints)
   */
  async refresh(): Promise<void> {
    const sessionId = state.sessionId;
    if (sessionId === null) {
      console.warn(LOG_PREFIX, "Cannot refresh: no session ID set");
      return;
    }

    console.info(LOG_PREFIX, "Refreshing git data", { sessionId });

    await Promise.all([this.loadStatus(), this.loadCheckpoints()]);
  },
};
