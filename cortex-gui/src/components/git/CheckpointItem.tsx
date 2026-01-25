/**
 * CheckpointItem component
 *
 * Displays a single checkpoint entry with timeline visualization.
 * Shows checkpoint message, timestamp, file statistics, and restore action.
 */

import type { Component } from "solid-js";
import { Show, createMemo } from "solid-js";
import type { Checkpoint } from "../../lib/bindings";

/**
 * Time unit constants for human-readable formatting
 */
const MILLISECONDS_PER_MINUTE = 60000;
const MINUTES_PER_HOUR = 60;
const HOURS_PER_DAY = 24;

/**
 * Log prefix for component logging
 */
const LOG_PREFIX = "[CheckpointItem]";

/**
 * Props for the CheckpointItem component
 */
interface CheckpointItemProps {
  /** Checkpoint data to display */
  checkpoint: Checkpoint;
  /** Whether this is the most recent checkpoint */
  isLatest: boolean;
  /** Callback when restore is requested */
  onRestore: () => void;
}

/**
 * Format a timestamp as a human-readable relative time string
 */
function formatTimeAgo(timestamp: string): string {
  const timestampMs = new Date(timestamp).getTime();
  if (Number.isNaN(timestampMs)) {
    console.warn(LOG_PREFIX, "Invalid timestamp received", { timestamp });
    return "unknown";
  }

  const diffMs = Date.now() - timestampMs;
  const minutes = Math.floor(diffMs / MILLISECONDS_PER_MINUTE);

  if (minutes < 1) {
    return "just now";
  }
  if (minutes < MINUTES_PER_HOUR) {
    return `${minutes}m ago`;
  }
  const hours = Math.floor(minutes / MINUTES_PER_HOUR);
  if (hours < HOURS_PER_DAY) {
    return `${hours}h ago`;
  }
  const days = Math.floor(hours / HOURS_PER_DAY);
  return `${days}d ago`;
}

/**
 * Get abbreviated commit hash for display
 */
function getShortHash(hash: string): string {
  const SHORT_HASH_LENGTH = 7;
  return hash.slice(0, SHORT_HASH_LENGTH);
}

/**
 * CheckpointItem displays a single checkpoint with timeline dot and actions
 */
export const CheckpointItem: Component<CheckpointItemProps> = (props) => {
  /**
   * Compute human-readable time string
   */
  const timeAgo = createMemo(() => formatTimeAgo(props.checkpoint.timestamp));

  /**
   * Compute short hash for display
   */
  const shortHash = createMemo(() => getShortHash(props.checkpoint.hash));

  /**
   * Compute timeline dot CSS classes based on checkpoint type
   */
  const dotClasses = createMemo(() => {
    const baseClasses = "absolute -left-3 top-4 h-2.5 w-2.5 rounded-full border-2";

    if (props.isLatest) {
      return `${baseClasses} border-primary bg-primary`;
    }
    if (props.checkpoint.isAutomatic) {
      return `${baseClasses} border-muted-foreground bg-background`;
    }
    return `${baseClasses} border-blue-500 bg-blue-500`;
  });

  /**
   * Handle restore button click
   */
  const handleRestoreClick = (): void => {
    console.info(LOG_PREFIX, "Restore requested", {
      checkpointId: props.checkpoint.id,
      hash: shortHash(),
      message: props.checkpoint.message,
    });
    props.onRestore();
  };

  return (
    <div class="relative py-3 pr-4">
      {/* Timeline dot */}
      <div class={dotClasses()} />

      <div class="ml-4 rounded-lg border border-border p-3 hover:border-muted-foreground transition-colors">
        <div class="flex items-start justify-between">
          <div>
            <p class="text-sm font-medium">{props.checkpoint.message}</p>
            <div class="mt-1 flex items-center gap-2 text-xs text-muted-foreground">
              <span>{timeAgo()}</span>
              <span>•</span>
              <span class="font-mono">{shortHash()}</span>
            </div>
          </div>

          <Show when={!props.isLatest}>
            <button
              type="button"
              onClick={handleRestoreClick}
              class="rounded px-2 py-1 text-xs hover:bg-accent focus:outline-none focus:ring-2 focus:ring-primary focus:ring-offset-1 focus:ring-offset-background"
            >
              Restore
            </button>
          </Show>
        </div>

        {/* File stats */}
        <div class="mt-2 flex gap-3 text-xs">
          <span class="text-muted-foreground">
            {props.checkpoint.filesChanged} {props.checkpoint.filesChanged === 1 ? "file" : "files"}
          </span>
          <span class="text-green-500">+{props.checkpoint.insertions}</span>
          <span class="text-red-500">-{props.checkpoint.deletions}</span>
        </div>

        {/* Auto-saved badge */}
        <Show when={props.checkpoint.isAutomatic}>
          <span class="mt-2 inline-block rounded bg-muted px-2 py-0.5 text-xs">auto-saved</span>
        </Show>
      </div>
    </div>
  );
};
