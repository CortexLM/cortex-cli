/**
 * AgentList component
 *
 * Displays a list of available agent profiles with their status.
 * Allows users to view agent descriptions and switch between agents.
 */

import { Component, createResource, For, Show } from "solid-js";
import * as tauri from "../../lib/tauri";

/**
 * Logger utility for AgentList operations
 */
const logger = {
  error: (message: string, context: Record<string, unknown>) => {
    if (import.meta.env.DEV) {
      console.error(`[AgentList] ${message}`, context);
    }
  },
  info: (message: string, context: Record<string, unknown>) => {
    if (import.meta.env.DEV) {
      console.info(`[AgentList] ${message}`, context);
    }
  },
};

/**
 * Props for the AgentList component
 */
interface AgentListProps {
  /** The session identifier to list agents for */
  sessionId: string;
  /** Optional callback when an agent is selected */
  onSelect?: (agentName: string) => void;
}

/**
 * AgentList displays all available agent profiles for a session.
 *
 * Features:
 * - Lists all available agents with their status
 * - Shows active agent indicator
 * - Displays agent descriptions when available
 * - Handles loading and error states
 * - Supports agent switching via click
 *
 * @example
 * ```tsx
 * <AgentList
 *   sessionId={currentSessionId}
 *   onSelect={(name) => console.log('Selected agent:', name)}
 * />
 * ```
 */
export const AgentList: Component<AgentListProps> = (props) => {
  const [agents, { refetch }] = createResource(
    () => props.sessionId,
    async (sessionId) => {
      try {
        return await tauri.listAvailableAgents(sessionId);
      } catch (error) {
        const errorMessage = error instanceof Error ? error.message : String(error);
        logger.error("Failed to fetch agents", {
          sessionId,
          error: errorMessage,
        });
        throw error;
      }
    }
  );

  /**
   * Handle agent selection and switching
   */
  const handleAgentClick = async (agent: tauri.AgentInfo) => {
    if (agent.active) {
      return;
    }

    try {
      logger.info("Switching agent", {
        sessionId: props.sessionId,
        agentName: agent.name,
      });

      await tauri.switchAgent(props.sessionId, agent.name);
      refetch();
      props.onSelect?.(agent.name);
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      logger.error("Failed to switch agent", {
        sessionId: props.sessionId,
        agentName: agent.name,
        error: errorMessage,
      });
    }
  };

  return (
    <div class="agent-list">
      <Show when={agents.loading}>
        <div class="p-4 text-center text-[var(--text-secondary)] text-sm">Loading agents...</div>
      </Show>

      <Show when={agents.error}>
        <div class="p-4 text-center text-red-400 text-sm">Failed to load agents</div>
      </Show>

      <Show when={!agents.loading && agents()}>
        <div class="space-y-1">
          <For each={agents()}>
            {(agent) => (
              <button
                type="button"
                class={`w-full flex items-center gap-3 p-3 rounded-lg transition-colors ${
                  agent.active
                    ? "bg-[var(--accent-color)]/10 border border-[var(--accent-color)]"
                    : "hover:bg-[var(--bg-hover)] border border-transparent"
                }`}
                onClick={() => handleAgentClick(agent)}
                disabled={agent.active}
                aria-pressed={agent.active}
                aria-label={`${agent.name}${agent.active ? " (active)" : ""}`}
              >
                <div
                  class={`w-2 h-2 rounded-full ${
                    agent.active ? "bg-[var(--accent-color)]" : "bg-[var(--text-secondary)]"
                  }`}
                  aria-hidden="true"
                />
                <div class="flex-1 text-left">
                  <div class="text-sm font-medium text-[var(--text-primary)]">{agent.name}</div>
                  <Show when={agent.description}>
                    <div class="text-xs text-[var(--text-secondary)]">{agent.description}</div>
                  </Show>
                </div>
                <Show when={agent.active}>
                  <span class="text-xs px-2 py-0.5 rounded bg-[var(--accent-color)]/20 text-[var(--accent-color)]">
                    Active
                  </span>
                </Show>
              </button>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
};
