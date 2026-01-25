/**
 * Git and checkpoint TypeScript bindings
 *
 * Types for managing Git operations and automatic checkpoints
 * in the Cortex GUI application.
 */

/**
 * Represents an automatic or manual checkpoint
 * Created before modifications for safe restore capability
 */
export interface Checkpoint {
  /** Unique identifier for the checkpoint */
  id: string;
  /** Human-readable description of the checkpoint */
  message: string;
  /** ISO 8601 timestamp when the checkpoint was created */
  timestamp: string;
  /** Git commit hash associated with this checkpoint */
  hash: string;
  /** Number of files changed in this checkpoint */
  filesChanged: number;
  /** Number of lines inserted */
  insertions: number;
  /** Number of lines deleted */
  deletions: number;
  /** Whether this checkpoint was created automatically */
  isAutomatic: boolean;
}

/**
 * Current Git repository status
 */
export interface GitStatus {
  /** Current branch name */
  branch: string;
  /** Number of commits ahead of remote */
  ahead: number;
  /** Number of commits behind remote */
  behind: number;
  /** List of files staged for commit */
  staged: string[];
  /** List of modified but unstaged files */
  modified: string[];
  /** List of untracked files */
  untracked: string[];
  /** Whether there are merge conflicts */
  hasConflicts: boolean;
}

/**
 * File change status types
 */
export type FileChangeStatus = "added" | "modified" | "deleted" | "renamed";

/**
 * Represents a single file change in Git status
 * Note: Named GitFileChange to avoid conflict with protocol.ts FileChange
 */
export interface GitFileChange {
  /** Path to the changed file */
  path: string;
  /** Type of change */
  status: FileChangeStatus;
  /** Original path if file was renamed */
  oldPath?: string;
  /** Diff content if available */
  diff?: string;
}

/**
 * Type guard to check if a checkpoint is automatic
 */
export function isAutomaticCheckpoint(checkpoint: Checkpoint): boolean {
  return checkpoint.isAutomatic;
}

/**
 * Type guard to check if a checkpoint is manual
 */
export function isManualCheckpoint(checkpoint: Checkpoint): boolean {
  return !checkpoint.isAutomatic;
}

/**
 * Check if git status indicates a clean working directory
 */
export function isCleanWorkingDirectory(status: GitStatus): boolean {
  return (
    status.staged.length === 0 &&
    status.modified.length === 0 &&
    status.untracked.length === 0 &&
    !status.hasConflicts
  );
}

/**
 * Get total number of changes in a git status
 */
export function getTotalChanges(status: GitStatus): number {
  return status.staged.length + status.modified.length + status.untracked.length;
}
