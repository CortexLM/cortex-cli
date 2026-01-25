/**
 * ApprovalPolicySelector component for selecting tool approval policies.
 *
 * Displays available approval policies with descriptions and selection functionality.
 */

import { Component, createSignal, For, Show } from "solid-js";
import * as tauri from "../../lib/tauri";

/**
 * Props for the ApprovalPolicySelector component
 */
interface ApprovalPolicySelectorProps {
  /** The session identifier */
  sessionId: string;
  /** Currently selected approval policy */
  currentPolicy?: string;
}

/**
 * Configuration for an approval policy option
 */
interface ApprovalPolicyOption {
  /** Unique policy identifier */
  id: string;
  /** Human-readable policy name */
  name: string;
  /** Description of the policy behavior */
  description: string;
}

/** Default approval policy if none specified */
const DEFAULT_APPROVAL_POLICY = "unless_allow_listed";

/**
 * Available approval policy options with their descriptions.
 */
const APPROVAL_POLICIES: ApprovalPolicyOption[] = [
  {
    id: "unless_allow_listed",
    name: "Default (Safe)",
    description: "Approve safe tools automatically, ask for potentially dangerous ones",
  },
  {
    id: "always",
    name: "Always Ask",
    description: "Ask for approval before every tool execution",
  },
  {
    id: "never",
    name: "Auto-Approve All",
    description: "Automatically approve all tool executions (use with caution)",
  },
  {
    id: "on_failure",
    name: "Ask on Failure",
    description: "Only ask for approval if a tool execution fails",
  },
];

/**
 * ApprovalPolicySelector displays available approval policies.
 *
 * Features:
 * - List of available approval policies with descriptions
 * - Visual indication of selected policy
 * - Safety warning for dangerous policies
 * - Loading state during policy changes
 * - Error handling with user feedback
 *
 * @example
 * ```tsx
 * <ApprovalPolicySelector
 *   sessionId={session.id}
 *   currentPolicy="unless_allow_listed"
 * />
 * ```
 */
export const ApprovalPolicySelector: Component<ApprovalPolicySelectorProps> = (props) => {
  const [selectedPolicy, setSelectedPolicy] = createSignal<string | undefined>(undefined);
  const [isUpdating, setIsUpdating] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);

  // Compute current policy reactively from local state or props
  const currentPolicy = (): string =>
    selectedPolicy() ?? props.currentPolicy ?? DEFAULT_APPROVAL_POLICY;

  /**
   * Handles policy selection change.
   * Updates the session context with the new approval policy.
   */
  const handlePolicyChange = async (policyId: string): Promise<void> => {
    if (policyId === currentPolicy()) {
      return;
    }

    setIsUpdating(true);
    setError(null);

    try {
      await tauri.updateSessionContext(props.sessionId, { approval_policy: policyId });
      setSelectedPolicy(policyId);
    } catch (err) {
      const errorMessage = err instanceof Error ? err.message : "Failed to change policy";
      setError(errorMessage);
    } finally {
      setIsUpdating(false);
    }
  };

  /**
   * Generates button class names based on selection state.
   */
  const getPolicyButtonClassName = (policyId: string): string => {
    const baseClasses = "w-full flex items-start p-3 rounded-lg border transition-colors";

    if (currentPolicy() === policyId) {
      return `${baseClasses} border-[var(--accent-color)] bg-[var(--accent-color)]/10`;
    }

    return `${baseClasses} border-[var(--border-color)] hover:border-[var(--border-hover)] hover:bg-[var(--bg-hover)]`;
  };

  return (
    <div class="approval-policy-selector">
      <h3 class="text-sm font-medium text-[var(--text-primary)] mb-3">Approval Policy</h3>

      {/* Error display */}
      <Show when={error()}>
        <div class="mb-3 p-2 text-sm bg-red-500/10 text-red-400 rounded" role="alert">
          {error()}
        </div>
      </Show>

      {/* Policy options list */}
      <div class="space-y-2">
        <For each={APPROVAL_POLICIES}>
          {(policy) => (
            <button
              class={getPolicyButtonClassName(policy.id)}
              onClick={() => handlePolicyChange(policy.id)}
              disabled={isUpdating()}
              aria-pressed={currentPolicy() === policy.id}
            >
              <div class="flex-1 text-left">
                <div class="text-sm font-medium text-[var(--text-primary)]">{policy.name}</div>
                <div class="text-xs text-[var(--text-secondary)] mt-1">{policy.description}</div>
              </div>
              <Show when={currentPolicy() === policy.id}>
                <svg
                  class="w-5 h-5 text-[var(--accent-color)] flex-shrink-0 ml-2"
                  fill="currentColor"
                  viewBox="0 0 20 20"
                  aria-hidden="true"
                >
                  <path
                    fill-rule="evenodd"
                    d="M16.707 5.293a1 1 0 010 1.414l-8 8a1 1 0 01-1.414 0l-4-4a1 1 0 011.414-1.414L8 12.586l7.293-7.293a1 1 0 011.414 0z"
                    clip-rule="evenodd"
                  />
                </svg>
              </Show>
            </button>
          )}
        </For>
      </div>

      {/* Safety warning notice */}
      <div class="mt-4 p-3 bg-yellow-500/10 rounded-lg">
        <div class="text-xs text-yellow-400">
          <strong>Note:</strong> Changing the approval policy affects how tools are executed. Use
          &quot;Auto-Approve All&quot; only in sandboxed environments.
        </div>
      </div>
    </div>
  );
};
