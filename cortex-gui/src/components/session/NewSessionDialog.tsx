/**
 * NewSessionDialog component
 *
 * Modal dialog for creating new agent sessions.
 * Allows configuration of model and session name.
 */

import { Dialog } from "@kobalte/core/dialog";
import { createSignal, For, type Component } from "solid-js";
import { sessionStore } from "../../stores/sessionStore";
import type { SessionConfig } from "../../lib/bindings";

interface NewSessionDialogProps {
  /** Whether the dialog is open */
  open: boolean;
  /** Callback when open state changes */
  onOpenChange: (open: boolean) => void;
}

/** Available model options */
const MODEL_OPTIONS = [
  { value: "claude-sonnet-4-20250514", label: "Claude Sonnet 4" },
  { value: "claude-3-5-sonnet-20241022", label: "Claude 3.5 Sonnet" },
  { value: "claude-3-opus-20240229", label: "Claude 3 Opus" },
  { value: "gpt-4o", label: "GPT-4o" },
] as const;

/** Default model selection */
const DEFAULT_MODEL = "claude-sonnet-4-20250514";

/**
 * Dialog component for creating new sessions
 */
export const NewSessionDialog: Component<NewSessionDialogProps> = (props) => {
  const [model, setModel] = createSignal(DEFAULT_MODEL);
  const [name, setName] = createSignal("");
  const [isSubmitting, setIsSubmitting] = createSignal(false);
  const [submitError, setSubmitError] = createSignal<string | null>(null);

  /**
   * Reset form state to defaults
   */
  const resetForm = (): void => {
    setName("");
    setModel(DEFAULT_MODEL);
    setSubmitError(null);
  };

  /**
   * Handle form submission
   */
  const handleCreate = async (): Promise<void> => {
    setIsSubmitting(true);
    setSubmitError(null);

    const config: SessionConfig = {
      model: model(),
      cwd: process.env.HOME || "/root",
      approval_policy: "on-request",
      sandbox_policy: { type: "danger-full-access" },
      reasoning_summary: "none",
    };

    try {
      await sessionStore.createSession(config);
      resetForm();
      props.onOpenChange(false);
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      setSubmitError(errorMessage);
    } finally {
      setIsSubmitting(false);
    }
  };

  /**
   * Handle dialog close
   */
  const handleOpenChange = (open: boolean): void => {
    if (!open) {
      resetForm();
    }
    props.onOpenChange(open);
  };

  return (
    <Dialog open={props.open} onOpenChange={handleOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay class="fixed inset-0 bg-black/50 z-40" />
        <Dialog.Content class="fixed left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-lg border border-border bg-background p-6 shadow-lg z-50 w-full max-w-md">
          <Dialog.Title class="text-lg font-semibold">New Session</Dialog.Title>
          <Dialog.Description class="mt-2 text-sm text-muted-foreground">
            Create a new chat session with Cortex.
          </Dialog.Description>

          <div class="mt-4 space-y-4">
            {/* Name field */}
            <div>
              <label for="session-name" class="block text-sm font-medium">
                Name (optional)
              </label>
              <input
                id="session-name"
                type="text"
                value={name()}
                onInput={(e) => setName(e.currentTarget.value)}
                placeholder="My Session"
                class="mt-1 w-full rounded-md border border-border bg-background px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-primary"
                disabled={isSubmitting()}
              />
            </div>

            {/* Model field */}
            <div>
              <label for="session-model" class="block text-sm font-medium">
                Model
              </label>
              <select
                id="session-model"
                value={model()}
                onChange={(e) => setModel(e.currentTarget.value)}
                class="mt-1 w-full rounded-md border border-border bg-background px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-primary"
                disabled={isSubmitting()}
              >
                <For each={MODEL_OPTIONS}>
                  {(option) => <option value={option.value}>{option.label}</option>}
                </For>
              </select>
            </div>

            {/* Error display */}
            {submitError() && (
              <div class="text-sm text-destructive bg-destructive/10 p-2 rounded-md">
                {submitError()}
              </div>
            )}
          </div>

          <div class="mt-6 flex justify-end gap-2">
            <Dialog.CloseButton
              class="rounded-md px-4 py-2 hover:bg-accent transition-colors"
              disabled={isSubmitting()}
            >
              Cancel
            </Dialog.CloseButton>
            <button
              type="button"
              onClick={handleCreate}
              disabled={isSubmitting()}
              class="rounded-md bg-primary px-4 py-2 text-primary-foreground hover:bg-primary/90 transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
            >
              {isSubmitting() ? "Creating..." : "Create"}
            </button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog>
  );
};
