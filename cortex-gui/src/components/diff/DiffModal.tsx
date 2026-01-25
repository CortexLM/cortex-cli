/**
 * DiffModal component
 *
 * Full-screen modal dialog for reviewing code changes.
 * Features Monaco diff viewer, keyboard navigation, and approve/reject actions.
 */

import { Dialog } from "@kobalte/core/dialog";
import { type Component, Show, createEffect, onCleanup } from "solid-js";
import { MonacoDiffViewer } from "./MonacoDiffViewer";

/**
 * Log prefix for component logging
 */
const LOG_PREFIX = "[DiffModal]";

/**
 * Keyboard key constants
 */
const KEY_ESCAPE = "Escape";
const KEY_ENTER = "Enter";
const KEY_A = "a";

/**
 * Props for the DiffModal component
 */
interface DiffModalProps {
  /** Whether the modal is open */
  open: boolean;
  /** Callback when open state changes */
  onOpenChange: (open: boolean) => void;
  /** Original content (before changes) */
  original: string;
  /** Modified content (after changes) */
  modified: string;
  /** Optional filename for display */
  filename?: string;
  /** Programming language for syntax highlighting */
  language?: string;
  /** Callback when user approves changes */
  onApprove?: () => void;
  /** Callback when user rejects changes */
  onReject?: () => void;
}

/**
 * DiffModal renders a full-screen modal with Monaco diff viewer and action buttons.
 * Supports keyboard shortcuts for navigation and actions.
 */
export const DiffModal: Component<DiffModalProps> = (props) => {
  /**
   * Handles approve button click
   */
  const handleApprove = (): void => {
    if (props.onApprove) {
      console.info(LOG_PREFIX, "Changes approved", {
        filename: props.filename ?? "unknown",
      });
      props.onApprove();
    }
  };

  /**
   * Handles reject button click
   */
  const handleReject = (): void => {
    if (props.onReject) {
      console.info(LOG_PREFIX, "Changes rejected", {
        filename: props.filename ?? "unknown",
      });
      props.onReject();
    }
  };

  /**
   * Handles keyboard shortcuts
   */
  const handleKeyDown = (event: KeyboardEvent): void => {
    if (!props.open) return;

    if (event.key === KEY_ESCAPE) {
      props.onOpenChange(false);
      return;
    }

    if ((event.metaKey || event.ctrlKey) && event.key === KEY_ENTER && props.onApprove) {
      event.preventDefault();
      handleApprove();
      return;
    }

    if ((event.metaKey || event.ctrlKey) && event.key === KEY_A && props.onApprove) {
      event.preventDefault();
      handleApprove();
      return;
    }
  };

  createEffect(() => {
    if (props.open) {
      document.addEventListener("keydown", handleKeyDown);
      console.info(LOG_PREFIX, "Modal opened", {
        filename: props.filename ?? "unknown",
        hasApprove: Boolean(props.onApprove),
        hasReject: Boolean(props.onReject),
      });
    }
  });

  onCleanup(() => {
    document.removeEventListener("keydown", handleKeyDown);
  });

  createEffect(() => {
    if (!props.open) {
      document.removeEventListener("keydown", handleKeyDown);
    }
  });

  const hasActions = (): boolean => Boolean(props.onApprove) || Boolean(props.onReject);

  return (
    <Dialog open={props.open} onOpenChange={props.onOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay class="fixed inset-0 z-50 bg-black/80" />
        <Dialog.Content class="fixed inset-4 z-50 flex flex-col rounded-lg border border-border bg-background">
          {/* Header */}
          <div class="flex items-center justify-between border-b border-border p-4">
            <div>
              <Dialog.Title class="text-lg font-semibold">Review Changes</Dialog.Title>
              <Show when={props.filename}>
                <Dialog.Description class="text-sm text-muted-foreground">
                  {props.filename}
                </Dialog.Description>
              </Show>
            </div>
            <Dialog.CloseButton
              class="rounded p-2 text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
              aria-label="Close dialog"
            >
              <svg
                xmlns="http://www.w3.org/2000/svg"
                width="20"
                height="20"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <line x1="18" y1="6" x2="6" y2="18" />
                <line x1="6" y1="6" x2="18" y2="18" />
              </svg>
            </Dialog.CloseButton>
          </div>

          {/* Diff viewer */}
          <div class="flex-1 overflow-hidden p-4">
            <MonacoDiffViewer
              original={props.original}
              modified={props.modified}
              language={props.language}
              height="100%"
            />
          </div>

          {/* Footer with actions */}
          <Show when={hasActions()}>
            <div class="flex items-center justify-between border-t border-border p-4">
              <div class="text-xs text-muted-foreground">
                <span class="hidden sm:inline">
                  Press <kbd class="rounded bg-muted px-1">Cmd/Ctrl+Enter</kbd> to approve
                </span>
              </div>
              <div class="flex gap-2">
                <Show when={props.onReject}>
                  <button
                    type="button"
                    onClick={handleReject}
                    class="rounded-md px-4 py-2 text-red-400 transition-colors hover:bg-red-500/20 focus:outline-none focus:ring-2 focus:ring-red-500 focus:ring-offset-2 focus:ring-offset-background"
                  >
                    Reject
                  </button>
                </Show>
                <Show when={props.onApprove}>
                  <button
                    type="button"
                    onClick={handleApprove}
                    class="rounded-md bg-green-600 px-4 py-2 text-white transition-colors hover:bg-green-700 focus:outline-none focus:ring-2 focus:ring-green-500 focus:ring-offset-2 focus:ring-offset-background"
                  >
                    Approve
                  </button>
                </Show>
              </div>
            </div>
          </Show>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog>
  );
};
