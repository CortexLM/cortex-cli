/**
 * CheckpointList component
 *
 * Displays a timeline of checkpoints with restore functionality.
 * Shows automatic and manual checkpoints with visual timeline.
 */

import type { Component } from "solid-js";
import { For, Show, createSignal } from "solid-js";
import type { Checkpoint } from "../../lib/bindings";
import { CheckpointItem } from "./CheckpointItem";
import { RestoreDialog } from "./RestoreDialog";

/**
 * Log prefix for component logging
 */
const LOG_PREFIX = "[CheckpointList]";

/**
 * Props for the CheckpointList component
 */
interface CheckpointListProps {
  /** List of checkpoints to display, sorted by most recent first */
  checkpoints: Checkpoint[];
  /** Callback when a checkpoint restore is requested */
  onRestore: (id: string) => Promise<void>;
}

/**
 * CheckpointList renders a timeline of checkpoints with restore confirmation
 */
export const CheckpointList: Component<CheckpointListProps> = (props) => {
  const [restoreTarget, setRestoreTarget] = createSignal<Checkpoint | null>(null);
  const [isRestoring, setIsRestoring] = createSignal(false);
  const [restoreError, setRestoreError] = createSignal<string | null>(null);

  /**
   * Handle restore confirmation
   * Executes the restore operation and manages state
   */
  const handleRestore = async (): Promise<void> => {
    const target = restoreTarget();
    if (target === null) {
      return;
    }

    setRestoreError(null);
    setIsRestoring(true);

    console.info(LOG_PREFIX, "Starting checkpoint restore", {
      checkpointId: target.id,
      hash: target.hash,
      message: target.message,
    });

    try {
      await props.onRestore(target.id);
      console.info(LOG_PREFIX, "Checkpoint restore completed successfully", {
        checkpointId: target.id,
      });
      setRestoreTarget(null);
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      console.error(LOG_PREFIX, "Checkpoint restore failed", {
        checkpointId: target.id,
        error: errorMessage,
      });
      setRestoreError(errorMessage);
    } finally {
      setIsRestoring(false);
    }
  };

  /**
   * Handle dialog open state change
   * Clears error state when dialog is closed
   */
  const handleOpenChange = (open: boolean): void => {
    if (!open) {
      setRestoreTarget(null);
      setRestoreError(null);
    }
  };

  /**
   * Handle restore button click on a checkpoint item
   */
  const handleRestoreRequest = (checkpoint: Checkpoint): void => {
    console.info(LOG_PREFIX, "Restore dialog opened", {
      checkpointId: checkpoint.id,
    });
    setRestoreTarget(checkpoint);
  };

  return (
    <div class="flex flex-col h-full">
      {/* Header */}
      <div class="flex items-center justify-between border-b border-border p-4">
        <h2 class="font-semibold">Checkpoints</h2>
        <span class="text-xs text-muted-foreground">{props.checkpoints.length} saved</span>
      </div>

      {/* Checkpoint timeline */}
      <div class="flex-1 overflow-auto">
        <Show
          when={props.checkpoints.length > 0}
          fallback={
            <div class="p-4 text-center text-muted-foreground">
              No checkpoints yet. Changes will be automatically saved.
            </div>
          }
        >
          {/* Timeline container */}
          <div class="relative pl-6">
            {/* Timeline vertical line */}
            <div class="absolute left-3 top-0 bottom-0 w-px bg-border" />

            <For each={props.checkpoints}>
              {(checkpoint, index) => (
                <CheckpointItem
                  checkpoint={checkpoint}
                  isLatest={index() === 0}
                  onRestore={() => handleRestoreRequest(checkpoint)}
                />
              )}
            </For>
          </div>
        </Show>
      </div>

      {/* Restore confirmation dialog */}
      <RestoreDialog
        open={restoreTarget() !== null}
        onOpenChange={handleOpenChange}
        checkpoint={restoreTarget()}
        isRestoring={isRestoring()}
        error={restoreError()}
        onConfirm={handleRestore}
      />
    </div>
  );
};
