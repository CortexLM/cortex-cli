/**
 * SettingsPanel component for session configuration.
 *
 * Provides a tabbed interface for managing model selection,
 * approval policies, and sandbox settings within a session.
 */

import { Component, createSignal, Show } from "solid-js";
import { ModelSelector } from "./ModelSelector";
import { ApprovalPolicySelector } from "./ApprovalPolicySelector";

/**
 * Props for the SettingsPanel component
 */
interface SettingsPanelProps {
  /** The session identifier */
  sessionId: string;
  /** Currently selected model identifier */
  currentModel?: string;
  /** Currently selected approval policy */
  currentApprovalPolicy?: string;
  /** Callback when the panel should be closed */
  onClose?: () => void;
}

/** Available settings tabs */
type SettingsTab = "model" | "approval" | "sandbox";

/**
 * SettingsPanel provides a comprehensive settings interface for session configuration.
 *
 * Features:
 * - Tabbed navigation for different setting categories
 * - Model selection with provider grouping
 * - Approval policy configuration
 * - Sandbox settings (placeholder for future implementation)
 * - Consistent styling with the rest of the application
 *
 * @example
 * ```tsx
 * <SettingsPanel
 *   sessionId={currentSession.id}
 *   currentModel="claude-3-opus"
 *   currentApprovalPolicy="unless_allow_listed"
 *   onClose={() => setShowSettings(false)}
 * />
 * ```
 */
export const SettingsPanel: Component<SettingsPanelProps> = (props) => {
  const [activeTab, setActiveTab] = createSignal<SettingsTab>("model");

  /**
   * Determines if a tab is currently active
   */
  const isActiveTab = (tab: SettingsTab): boolean => activeTab() === tab;

  /**
   * Generates tab button class names based on active state
   */
  const getTabClassName = (tab: SettingsTab): string => {
    const baseClasses = "flex-1 py-2 px-4 text-sm font-medium transition-colors";
    if (isActiveTab(tab)) {
      return `${baseClasses} text-[var(--accent-color)] border-b-2 border-[var(--accent-color)]`;
    }
    return `${baseClasses} text-[var(--text-secondary)] hover:text-[var(--text-primary)]`;
  };

  return (
    <div class="settings-panel flex flex-col h-full bg-[var(--bg-secondary)] border-l border-[var(--border-color)]">
      {/* Header with title and close button */}
      <div class="settings-header flex items-center justify-between p-4 border-b border-[var(--border-color)]">
        <h2 class="text-lg font-semibold text-[var(--text-primary)]">Settings</h2>
        <Show when={props.onClose}>
          <button
            onClick={() => props.onClose?.()}
            class="p-1 rounded hover:bg-[var(--bg-hover)] text-[var(--text-secondary)] transition-colors"
            aria-label="Close settings"
          >
            <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="2"
                d="M6 18L18 6M6 6l12 12"
              />
            </svg>
          </button>
        </Show>
      </div>

      {/* Tab navigation */}
      <div class="settings-tabs flex border-b border-[var(--border-color)]">
        <button
          class={getTabClassName("model")}
          onClick={() => setActiveTab("model")}
          aria-selected={isActiveTab("model")}
          role="tab"
        >
          Model
        </button>
        <button
          class={getTabClassName("approval")}
          onClick={() => setActiveTab("approval")}
          aria-selected={isActiveTab("approval")}
          role="tab"
        >
          Approvals
        </button>
        <button
          class={getTabClassName("sandbox")}
          onClick={() => setActiveTab("sandbox")}
          aria-selected={isActiveTab("sandbox")}
          role="tab"
        >
          Sandbox
        </button>
      </div>

      {/* Tab content area */}
      <div class="settings-content flex-1 overflow-y-auto p-4">
        <Show when={activeTab() === "model"}>
          <ModelSelector sessionId={props.sessionId} currentModel={props.currentModel} />
        </Show>
        <Show when={activeTab() === "approval"}>
          <ApprovalPolicySelector
            sessionId={props.sessionId}
            currentPolicy={props.currentApprovalPolicy}
          />
        </Show>
        <Show when={activeTab() === "sandbox"}>
          <div class="text-[var(--text-secondary)] text-sm">Sandbox settings coming soon.</div>
        </Show>
      </div>
    </div>
  );
};
