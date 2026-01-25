/**
 * ModelSelector component for selecting AI models.
 *
 * Displays available models grouped by provider with selection functionality.
 */

import { Component, createSignal, createResource, For, Show } from "solid-js";
import * as tauri from "../../lib/tauri";

/**
 * Props for the ModelSelector component
 */
interface ModelSelectorProps {
  /** The session identifier */
  sessionId: string;
  /** Currently selected model identifier */
  currentModel?: string;
}

/**
 * ModelSelector displays available AI models grouped by provider.
 *
 * Features:
 * - Fetches available models from the backend
 * - Groups models by provider (Anthropic, OpenAI, etc.)
 * - Visual indication of selected model
 * - Disabled state for unavailable models
 * - Loading and error states
 * - Context window size display
 *
 * @example
 * ```tsx
 * <ModelSelector
 *   sessionId={session.id}
 *   currentModel="claude-3-opus"
 * />
 * ```
 */
export const ModelSelector: Component<ModelSelectorProps> = (props) => {
  const [models] = createResource(() => tauri.listAvailableModels());
  const [selectedModel, setSelectedModel] = createSignal<string | undefined>(undefined);
  const [isUpdating, setIsUpdating] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);

  // Initialize selected model from props reactively
  const currentModel = (): string | undefined => selectedModel() ?? props.currentModel;

  /**
   * Handles model selection change.
   * Updates the session context with the new model.
   */
  const handleModelChange = async (modelId: string): Promise<void> => {
    if (modelId === currentModel()) {
      return;
    }

    setIsUpdating(true);
    setError(null);

    try {
      await tauri.updateSessionContext(props.sessionId, { model: modelId });
      setSelectedModel(modelId);
    } catch (err) {
      const errorMessage = err instanceof Error ? err.message : "Failed to change model";
      setError(errorMessage);
    } finally {
      setIsUpdating(false);
    }
  };

  /**
   * Groups models by their provider for organized display.
   */
  const groupedModels = (): Record<string, tauri.ModelInfo[]> => {
    const list = models() ?? [];
    const groups: Record<string, tauri.ModelInfo[]> = {};

    for (const model of list) {
      if (!groups[model.provider]) {
        groups[model.provider] = [];
      }
      groups[model.provider].push(model);
    }

    return groups;
  };

  /**
   * Formats context window size for display.
   */
  const formatContextWindow = (tokens: number): string => {
    return `${Math.round(tokens / 1000)}K context`;
  };

  /**
   * Generates button class names based on selection and availability state.
   */
  const getModelButtonClassName = (model: tauri.ModelInfo): string => {
    const baseClasses =
      "w-full flex items-center justify-between p-3 rounded-lg border transition-colors";

    if (!model.available) {
      return `${baseClasses} opacity-50 cursor-not-allowed border-[var(--border-color)]`;
    }

    if (currentModel() === model.id) {
      return `${baseClasses} border-[var(--accent-color)] bg-[var(--accent-color)]/10`;
    }

    return `${baseClasses} border-[var(--border-color)] hover:border-[var(--border-hover)] hover:bg-[var(--bg-hover)]`;
  };

  return (
    <div class="model-selector">
      <h3 class="text-sm font-medium text-[var(--text-primary)] mb-3">Select Model</h3>

      {/* Error display */}
      <Show when={error()}>
        <div class="mb-3 p-2 text-sm bg-red-500/10 text-red-400 rounded" role="alert">
          {error()}
        </div>
      </Show>

      {/* Loading state */}
      <Show when={models.loading}>
        <div class="text-[var(--text-secondary)] text-sm">Loading models...</div>
      </Show>

      {/* Model list grouped by provider */}
      <Show when={!models.loading && models()}>
        <div class="space-y-4">
          <For each={Object.entries(groupedModels())}>
            {([provider, providerModels]) => (
              <div>
                <div class="text-xs font-medium text-[var(--text-secondary)] uppercase mb-2">
                  {provider}
                </div>
                <div class="space-y-1">
                  <For each={providerModels}>
                    {(model) => (
                      <button
                        class={getModelButtonClassName(model)}
                        onClick={() => model.available && handleModelChange(model.id)}
                        disabled={!model.available || isUpdating()}
                        aria-pressed={currentModel() === model.id}
                      >
                        <div class="text-left">
                          <div class="text-sm font-medium text-[var(--text-primary)]">
                            {model.name}
                          </div>
                          <div class="text-xs text-[var(--text-secondary)]">
                            {formatContextWindow(model.context_window)}
                          </div>
                        </div>
                        <Show when={currentModel() === model.id}>
                          <svg
                            class="w-5 h-5 text-[var(--accent-color)]"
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
              </div>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
};
