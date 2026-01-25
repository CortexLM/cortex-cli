/**
 * RestoreDialog component
 *
 * Modal dialog for confirming checkpoint restoration.
 * Displays checkpoint details and warnings about the restore operation.
 */

import { Dialog } from "@kobalte/core/dialog";
import type { Component } from "solid-js";
import { Show } from "solid-js";
import type { Checkpoint } from "../../lib/bindings";

/**
 * Log prefix for component logging
 */
const LOG_PREFIX = "[RestoreDialog]";

/**
 * Props for the RestoreDialog component
 */
interface RestoreDialogProps {
  /** Whether the dialog is open */
  open: boolean;
  /** Callback when open state changes */
  onOpenChange: (open: boolean) => void;
  /** Checkpoint to restore, null if none selected */
  checkpoint: Checkpoint | null;
  /** Whether restore operation is in progress */
  isRestoring: boolean;
  /** Error message from failed restore attempt */
  error?: string | null;
  /** Callback when restore is confirmed */
  onConfirm: () => void;
}

/**
 * Format a timestamp for display in the dialog
 */
function formatTimestamp(timestamp: string): string {
  const date = new Date(timestamp);
  if (Number.isNaN(date.getTime())) {
    console.warn(LOG_PREFIX, "Invalid timestamp for formatting", { timestamp });
    return "Unknown time";
  }
  return date.toLocaleString();
}

/**
 * RestoreDialog renders a confirmation modal for checkpoint restoration
 */
export const RestoreDialog: Component<RestoreDialogProps> = (props) => {
  /**
   * Handle confirm button click
   */
  const handleConfirm = (): void => {
    if (props.checkpoint === null) {
      return;
    }

    console.info(LOG_PREFIX, "Restore confirmed", {
      checkpointId: props.checkpoint.id,
      hash: props.checkpoint.hash,
    });
    props.onConfirm();
  };

  /**
   * Handle cancel button click
   */
  const handleCancel = (): void => {
    console.info(LOG_PREFIX, "Restore cancelled");
    props.onOpenChange(false);
  };

  return (
    <Dialog open={props.open} onOpenChange={props.onOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay class="fixed inset-0 z-50 bg-black/50" />
        <Dialog.Content class="fixed left-1/2 top-1/2 z-50 -translate-x-1/2 -translate-y-1/2 rounded-lg border border-border bg-background p-6 w-[450px] max-w-[calc(100vw-2rem)]">
          <Dialog.Title class="text-lg font-semibold">Restore Checkpoint?</Dialog.Title>

          <Show when={props.checkpoint}>
            {(checkpoint) => (
              <>
                <Dialog.Description class="mt-2 text-sm text-muted-foreground">
                  This will restore your project to the state at:
                </Dialog.Description>

                {/* Checkpoint details */}
                <div class="mt-4 rounded-lg bg-muted p-4">
                  <p class="font-medium">{checkpoint().message}</p>
                  <p class="mt-1 text-xs text-muted-foreground">
                    {formatTimestamp(checkpoint().timestamp)}
                  </p>
                  <div class="mt-2 flex gap-3 text-xs">
                    <span class="text-muted-foreground">
                      {checkpoint().filesChanged}{" "}
                      {checkpoint().filesChanged === 1 ? "file" : "files"}
                    </span>
                    <span class="text-green-500">+{checkpoint().insertions}</span>
                    <span class="text-red-500">-{checkpoint().deletions}</span>
                  </div>
                </div>

                {/* Warning message */}
                <p class="mt-4 text-sm text-yellow-500">
                  ⚠️ Any uncommitted changes will be stashed before restore.
                </p>

                {/* Error message */}
                <Show when={props.error}>
                  <div class="mt-4 rounded-lg bg-red-500/10 p-3 text-sm text-red-500">
                    <span class="font-medium">Error: </span>
                    {props.error}
                  </div>
                </Show>
              </>
            )}
          </Show>

          {/* Action buttons */}
          <div class="mt-6 flex justify-end gap-2">
            <button
              type="button"
              onClick={handleCancel}
              disabled={props.isRestoring}
              class="rounded px-4 py-2 hover:bg-accent disabled:opacity-50 focus:outline-none focus:ring-2 focus:ring-primary focus:ring-offset-1 focus:ring-offset-background"
            >
              Cancel
            </button>
            <button
              type="button"
              onClick={handleConfirm}
              disabled={props.isRestoring || props.checkpoint === null}
              class="rounded bg-primary px-4 py-2 text-primary-foreground disabled:opacity-50 focus:outline-none focus:ring-2 focus:ring-primary focus:ring-offset-1 focus:ring-offset-background"
            >
              {props.isRestoring ? "Restoring..." : "Restore"}
            </button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog>
  );
};
