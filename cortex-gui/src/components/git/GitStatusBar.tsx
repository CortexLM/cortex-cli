/**
 * GitStatusBar component
 *
 * Compact status bar indicator showing current git state.
 * Displays branch, ahead/behind counts, and change indicators.
 */

import type { Component } from "solid-js";
import { Show, createMemo } from "solid-js";
import type { GitStatus } from "../../lib/bindings";

/**
 * Log prefix for component logging
 */
const LOG_PREFIX = "[GitStatusBar]";

/**
 * Props for the GitStatusBar component
 */
interface GitStatusBarProps {
  /** Current git status, null if not in a repository */
  status: GitStatus | null;
  /** Optional callback when status bar is clicked */
  onClick?: () => void;
}

/**
 * Branch icon SVG path
 * Unicode branch symbol: ⎇
 */
const BRANCH_ICON = "⎇";

/**
 * Warning icon for conflicts
 */
const CONFLICT_ICON = "⚠";

/**
 * GitStatusBar renders a compact git status indicator
 */
export const GitStatusBar: Component<GitStatusBarProps> = (props) => {
  /**
   * Compute total pending changes count
   */
  const pendingChangesCount = createMemo(() => {
    const status = props.status;
    if (status === null) {
      return 0;
    }
    return status.modified.length + status.staged.length;
  });

  /**
   * Determine if there are any pending changes
   */
  const hasPendingChanges = createMemo(() => pendingChangesCount() > 0);

  /**
   * Handle status bar click
   */
  const handleClick = (): void => {
    if (props.onClick === undefined) {
      return;
    }

    console.info(LOG_PREFIX, "Status bar clicked", {
      branch: props.status?.branch ?? "none",
      hasPendingChanges: hasPendingChanges(),
    });
    props.onClick();
  };

  return (
    <Show when={props.status} fallback={<span class="text-muted-foreground text-xs">No repo</span>}>
      {(status) => (
        <button
          type="button"
          onClick={handleClick}
          disabled={props.onClick === undefined}
          class="flex items-center gap-2 rounded px-2 py-1 text-xs hover:bg-accent focus:outline-none focus:ring-2 focus:ring-primary focus:ring-offset-1 focus:ring-offset-background disabled:cursor-default disabled:hover:bg-transparent"
        >
          {/* Branch icon */}
          <span aria-hidden="true">{BRANCH_ICON}</span>
          <span class="font-medium">{status().branch}</span>

          {/* Ahead indicator */}
          <Show when={status().ahead > 0}>
            <span class="text-green-500" title={`${status().ahead} commit(s) ahead of remote`}>
              ↑{status().ahead}
            </span>
          </Show>

          {/* Behind indicator */}
          <Show when={status().behind > 0}>
            <span class="text-yellow-500" title={`${status().behind} commit(s) behind remote`}>
              ↓{status().behind}
            </span>
          </Show>

          {/* Pending changes indicator */}
          <Show when={hasPendingChanges()}>
            <span class="text-yellow-500" title={`${pendingChangesCount()} file(s) with changes`}>
              *{pendingChangesCount()}
            </span>
          </Show>

          {/* Conflict warning */}
          <Show when={status().hasConflicts}>
            <span
              class="text-red-500"
              title="Merge conflicts detected"
              aria-label="Merge conflicts detected"
            >
              {CONFLICT_ICON}
            </span>
          </Show>
        </button>
      )}
    </Show>
  );
};
