import { Dialog } from "@kobalte/core/dialog";
import { createEffect, onCleanup, Show, type Component } from "solid-js";
import { SafetyIndicator, type RiskLevel } from "./SafetyIndicator";

/**
 * Props for the ApprovalOverlay component
 */
export interface ApprovalOverlayProps {
  /** Whether the overlay is visible */
  open: boolean;
  /** Name of the tool requesting approval */
  toolName: string;
  /** Description of what the tool will do */
  description?: string;
  /** The command or code to be executed */
  command?: string;
  /** Risk level assessment */
  riskLevel: RiskLevel;
  /** Explanation of the risk assessment */
  riskExplanation?: string;
  /** Callback when user approves */
  onApprove: () => void;
  /** Callback when user denies */
  onDeny: () => void;
}

/**
 * Keyboard shortcut display component
 */
const KeyboardShortcut: Component<{ keys: string; label: string }> = (props) => (
  <span class="inline-flex items-center gap-1 text-xs text-muted-foreground">
    <kbd class="rounded border border-border bg-muted px-1.5 py-0.5 font-mono text-xs">
      {props.keys}
    </kbd>
    <span>{props.label}</span>
  </span>
);

/**
 * Code block display component with syntax highlighting styling
 */
const CodeBlock: Component<{ code: string }> = (props) => (
  <div class="overflow-auto rounded-lg border border-border bg-muted/50">
    <pre class="p-4 font-mono text-sm">
      <code class="text-foreground">{props.code}</code>
    </pre>
  </div>
);

/**
 * ApprovalOverlay displays a full-screen modal for approving dangerous tool executions.
 *
 * Features:
 * - Full-screen overlay with backdrop blur
 * - Tool name and description display
 * - Risk level indicator with color coding
 * - Code/command preview with syntax highlighting styling
 * - Approve (green) and Deny (red) buttons
 * - Keyboard shortcuts: Y for approve, N for deny, Escape for deny
 * - Focus trap for accessibility
 * - Dark mode support
 *
 * @example
 * ```tsx
 * <ApprovalOverlay
 *   open={showApproval()}
 *   toolName="Execute"
 *   command="rm -rf /tmp/cache"
 *   riskLevel="high"
 *   onApprove={handleApprove}
 *   onDeny={handleDeny}
 * />
 * ```
 */
export const ApprovalOverlay: Component<ApprovalOverlayProps> = (props) => {
  // Handle keyboard shortcuts
  createEffect(() => {
    if (!props.open) return;

    const handleKeyDown = (event: KeyboardEvent) => {
      // Ignore if focus is on a text input
      const target = event.target as HTMLElement;
      if (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable) {
        return;
      }

      switch (event.key.toLowerCase()) {
        case "y":
          event.preventDefault();
          props.onApprove();
          break;
        case "n":
          event.preventDefault();
          props.onDeny();
          break;
        case "escape":
          event.preventDefault();
          props.onDeny();
          break;
      }
    };

    document.addEventListener("keydown", handleKeyDown);
    onCleanup(() => {
      document.removeEventListener("keydown", handleKeyDown);
    });
  });

  return (
    <Dialog open={props.open} onOpenChange={(isOpen) => !isOpen && props.onDeny()}>
      <Dialog.Portal>
        {/* Backdrop */}
        <Dialog.Overlay class="fixed inset-0 z-50 bg-background/80 backdrop-blur-sm data-[closed]:animate-out data-[closed]:fade-out-0 data-[expanded]:animate-in data-[expanded]:fade-in-0" />

        {/* Content */}
        <Dialog.Content class="fixed inset-4 z-50 flex items-center justify-center data-[closed]:animate-out data-[closed]:fade-out-0 data-[closed]:zoom-out-95 data-[expanded]:animate-in data-[expanded]:fade-in-0 data-[expanded]:zoom-in-95 sm:inset-8">
          <div class="flex max-h-full w-full max-w-2xl flex-col overflow-hidden rounded-xl border border-border bg-card shadow-2xl">
            {/* Header */}
            <div class="flex items-center justify-between border-b border-border px-6 py-4">
              <div class="flex items-center gap-3">
                <div
                  class="flex h-10 w-10 items-center justify-center rounded-full bg-yellow-500/15"
                  aria-hidden="true"
                >
                  <svg
                    xmlns="http://www.w3.org/2000/svg"
                    width="24"
                    height="24"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    class="text-yellow-600 dark:text-yellow-400"
                  >
                    <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10" />
                    <path d="M12 8v4" />
                    <path d="M12 16h.01" />
                  </svg>
                </div>
                <div>
                  <Dialog.Title class="text-lg font-semibold text-foreground">
                    Approval Required
                  </Dialog.Title>
                  <Dialog.Description class="text-sm text-muted-foreground">
                    Review this tool execution before proceeding
                  </Dialog.Description>
                </div>
              </div>
              <SafetyIndicator level={props.riskLevel} showLabel />
            </div>

            {/* Body */}
            <div class="flex-1 overflow-auto px-6 py-4">
              <div class="space-y-4">
                {/* Tool info */}
                <div class="space-y-2">
                  <h3 class="text-sm font-medium text-foreground">Tool</h3>
                  <p class="font-mono text-sm text-muted-foreground">{props.toolName}</p>
                </div>

                {/* Description */}
                <Show when={props.description}>
                  <div class="space-y-2">
                    <h3 class="text-sm font-medium text-foreground">Description</h3>
                    <p class="text-sm text-muted-foreground">{props.description}</p>
                  </div>
                </Show>

                {/* Command/Code */}
                <Show when={props.command}>
                  <div class="space-y-2">
                    <h3 class="text-sm font-medium text-foreground">Command to Execute</h3>
                    <CodeBlock code={props.command!} />
                  </div>
                </Show>

                {/* Risk explanation */}
                <Show when={props.riskExplanation}>
                  <div class="space-y-2">
                    <h3 class="text-sm font-medium text-foreground">Risk Assessment</h3>
                    <p class="text-sm text-muted-foreground">{props.riskExplanation}</p>
                  </div>
                </Show>
              </div>
            </div>

            {/* Footer */}
            <div class="flex flex-col gap-4 border-t border-border px-6 py-4">
              {/* Keyboard shortcuts hint */}
              <div class="flex justify-center gap-4">
                <KeyboardShortcut keys="Y" label="to approve" />
                <KeyboardShortcut keys="N" label="to deny" />
                <KeyboardShortcut keys="Esc" label="to cancel" />
              </div>

              {/* Action buttons */}
              <div class="flex justify-end gap-3">
                <button
                  type="button"
                  onClick={() => props.onDeny()}
                  class="inline-flex items-center justify-center rounded-lg border border-destructive/50 bg-destructive/10 px-4 py-2 text-sm font-medium text-destructive transition-colors hover:bg-destructive/20 focus:outline-none focus:ring-2 focus:ring-destructive focus:ring-offset-2 focus:ring-offset-background"
                >
                  <svg
                    xmlns="http://www.w3.org/2000/svg"
                    width="16"
                    height="16"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    class="mr-2"
                    aria-hidden="true"
                  >
                    <path d="M18 6 6 18" />
                    <path d="m6 6 12 12" />
                  </svg>
                  Deny
                </button>
                <button
                  type="button"
                  onClick={() => props.onApprove()}
                  class="inline-flex items-center justify-center rounded-lg bg-green-600 px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-green-700 focus:outline-none focus:ring-2 focus:ring-green-500 focus:ring-offset-2 focus:ring-offset-background dark:bg-green-600 dark:hover:bg-green-700"
                >
                  <svg
                    xmlns="http://www.w3.org/2000/svg"
                    width="16"
                    height="16"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    class="mr-2"
                    aria-hidden="true"
                  >
                    <path d="M20 6 9 17l-5-5" />
                  </svg>
                  Approve
                </button>
              </div>
            </div>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog>
  );
};
