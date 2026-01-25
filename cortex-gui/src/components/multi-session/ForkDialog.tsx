/**
 * ForkDialog component
 *
 * Modal dialog for forking a conversation from a specific message point.
 * Creates a new branch of the conversation preserving history up to the selected message.
 */

import { Dialog } from "@kobalte/core/dialog";
import { createSignal, For, Show, type Component } from "solid-js";

/**
 * Represents a message in the conversation
 */
export interface ForkableMessage {
  /** Unique identifier for the message */
  id: string;
  /** Role of the message author */
  role: "user" | "assistant";
  /** Message content preview */
  content: string;
  /** ISO timestamp of when the message was created */
  timestamp: string;
}

/**
 * Props for the ForkDialog component
 */
interface ForkDialogProps {
  /** Whether the dialog is open */
  open: boolean;
  /** Callback when open state changes */
  onOpenChange: (open: boolean) => void;
  /** List of messages available for forking */
  messages: ForkableMessage[];
  /** Callback when fork is confirmed */
  onFork: (fromMessageId: string, newName: string) => void;
}

/**
 * Format a timestamp for display
 */
const formatTimestamp = (isoTimestamp: string): string => {
  try {
    const date = new Date(isoTimestamp);
    return date.toLocaleTimeString(undefined, {
      hour: "2-digit",
      minute: "2-digit",
    });
  } catch {
    return "Invalid time";
  }
};

/**
 * Generate a default fork name based on current time
 */
const generateDefaultForkName = (): string => {
  const now = new Date();
  return `Fork at ${now.toLocaleTimeString(undefined, {
    hour: "2-digit",
    minute: "2-digit",
  })}`;
};

/**
 * ForkDialog allows users to create a conversation branch from any message.
 *
 * Features:
 * - Message selector showing conversation history
 * - Visual distinction between user and assistant messages
 * - Custom name input for the new fork
 * - Validation requiring message selection before forking
 */
export const ForkDialog: Component<ForkDialogProps> = (props) => {
  const [selectedMessageId, setSelectedMessageId] = createSignal<string | null>(null);
  const [forkName, setForkName] = createSignal("");

  /**
   * Reset dialog state when it closes
   */
  const handleOpenChange = (open: boolean): void => {
    if (!open) {
      setSelectedMessageId(null);
      setForkName("");
    }
    props.onOpenChange(open);
  };

  /**
   * Handle fork confirmation
   */
  const handleFork = (): void => {
    const msgId = selectedMessageId();
    if (!msgId) {
      return;
    }

    const name = forkName().trim() || generateDefaultForkName();
    props.onFork(msgId, name);
    handleOpenChange(false);
  };

  /**
   * Check if fork button should be enabled
   */
  const canFork = (): boolean => {
    return selectedMessageId() !== null;
  };

  /**
   * Truncate message content for preview
   */
  const truncateContent = (content: string, maxLength: number = 100): string => {
    if (content.length <= maxLength) {
      return content;
    }
    return `${content.slice(0, maxLength)}...`;
  };

  return (
    <Dialog open={props.open} onOpenChange={handleOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay class="fixed inset-0 bg-black/50 z-40" />
        <Dialog.Content class="fixed left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-lg border border-border bg-background p-6 w-[500px] max-h-[80vh] flex flex-col z-50 shadow-lg">
          <Dialog.Title class="text-lg font-semibold">Fork Conversation</Dialog.Title>
          <Dialog.Description class="mt-2 text-sm text-muted-foreground">
            Select a message to branch from. The fork will include all messages up to and including
            your selection.
          </Dialog.Description>

          {/* Message selector */}
          <div class="mt-4 flex-1 overflow-auto border border-border rounded-lg min-h-[200px]">
            <Show
              when={props.messages.length > 0}
              fallback={
                <div class="flex items-center justify-center h-full text-muted-foreground p-4">
                  No messages available to fork from.
                </div>
              }
            >
              <For each={props.messages}>
                {(msg) => (
                  <button
                    type="button"
                    class={`w-full text-left px-4 py-3 border-b border-border hover:bg-accent transition-colors ${
                      selectedMessageId() === msg.id
                        ? "bg-primary/20 border-l-2 border-l-primary"
                        : ""
                    }`}
                    onClick={() => setSelectedMessageId(msg.id)}
                    aria-selected={selectedMessageId() === msg.id}
                  >
                    <div class="flex items-center gap-2">
                      <span
                        class={msg.role === "user" ? "text-blue-400" : "text-green-400"}
                        aria-label={msg.role}
                      >
                        {msg.role === "user" ? "👤" : "🤖"}
                      </span>
                      <span class="text-xs text-muted-foreground">
                        {formatTimestamp(msg.timestamp)}
                      </span>
                    </div>
                    <p class="mt-1 text-sm truncate">{truncateContent(msg.content)}</p>
                  </button>
                )}
              </For>
            </Show>
          </div>

          {/* Fork name input */}
          <div class="mt-4">
            <label for="fork-name-input" class="block text-sm font-medium mb-1">
              Fork name
            </label>
            <input
              id="fork-name-input"
              type="text"
              value={forkName()}
              onInput={(e) => setForkName(e.currentTarget.value)}
              placeholder="My fork..."
              class="w-full rounded border border-border bg-background px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-primary"
            />
          </div>

          {/* Actions */}
          <div class="mt-6 flex justify-end gap-2">
            <Dialog.CloseButton class="rounded px-4 py-2 hover:bg-accent transition-colors">
              Cancel
            </Dialog.CloseButton>
            <button
              type="button"
              onClick={handleFork}
              disabled={!canFork()}
              class="rounded bg-primary px-4 py-2 text-primary-foreground hover:bg-primary/90 disabled:opacity-50 disabled:cursor-not-allowed transition-colors"
            >
              Create Fork
            </button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog>
  );
};
