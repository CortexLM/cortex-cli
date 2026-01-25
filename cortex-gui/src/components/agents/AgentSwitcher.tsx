/**
 * AgentSwitcher component
 *
 * A compact dropdown switcher for quickly changing between agent profiles.
 * Designed for integration in status bars or toolbars.
 */

import { Component, createSignal, createResource, For, Show, onCleanup } from "solid-js";
import * as tauri from "../../lib/tauri";

/**
 * Logger utility for AgentSwitcher operations
 */
const logger = {
  error: (message: string, context: Record<string, unknown>) => {
    if (import.meta.env.DEV) {
      console.error(`[AgentSwitcher] ${message}`, context);
    }
  },
  info: (message: string, context: Record<string, unknown>) => {
    if (import.meta.env.DEV) {
      console.info(`[AgentSwitcher] ${message}`, context);
    }
  },
};

/**
 * Props for the AgentSwitcher component
 */
interface AgentSwitcherProps {
  /** The session identifier to manage agents for */
  sessionId: string;
}

/**
 * User icon SVG component
 */
const UserIcon: Component = () => (
  <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
    <path
      stroke-linecap="round"
      stroke-linejoin="round"
      stroke-width="2"
      d="M16 7a4 4 0 11-8 0 4 4 0 018 0zM12 14a7 7 0 00-7 7h14a7 7 0 00-7-7z"
    />
  </svg>
);

/**
 * Chevron icon SVG component
 */
const ChevronIcon: Component<{ isOpen: boolean }> = (props) => (
  <svg
    class={`w-3 h-3 transition-transform ${props.isOpen ? "rotate-180" : ""}`}
    fill="none"
    stroke="currentColor"
    viewBox="0 0 24 24"
    aria-hidden="true"
  >
    <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7" />
  </svg>
);

/**
 * AgentSwitcher provides a compact dropdown for switching between agent profiles.
 *
 * Features:
 * - Displays currently active agent
 * - Dropdown menu with all available agents
 * - Visual indicator for active agent
 * - Keyboard accessible (Escape to close)
 * - Closes on outside click
 * - Positioned above the trigger (for status bar use)
 *
 * @example
 * ```tsx
 * <AgentSwitcher sessionId={currentSessionId} />
 * ```
 */
export const AgentSwitcher: Component<AgentSwitcherProps> = (props) => {
  const [isOpen, setIsOpen] = createSignal(false);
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
   * Get the currently active agent
   */
  const activeAgent = () => agents()?.find((a) => a.active);

  /**
   * Handle agent selection
   */
  const handleSelect = async (agentName: string) => {
    try {
      logger.info("Switching agent", {
        sessionId: props.sessionId,
        agentName,
      });

      await tauri.switchAgent(props.sessionId, agentName);
      refetch();
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      logger.error("Failed to switch agent", {
        sessionId: props.sessionId,
        agentName,
        error: errorMessage,
      });
    } finally {
      setIsOpen(false);
    }
  };

  /**
   * Handle click outside to close dropdown
   */
  const handleClickOutside = (event: MouseEvent) => {
    const target = event.target as HTMLElement;
    if (!target.closest(".agent-switcher")) {
      setIsOpen(false);
    }
  };

  /**
   * Handle keyboard events for accessibility
   */
  const handleKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      setIsOpen(false);
    }
  };

  // Set up global event listeners for closing the dropdown
  if (typeof document !== "undefined") {
    document.addEventListener("click", handleClickOutside);
    document.addEventListener("keydown", handleKeyDown);

    onCleanup(() => {
      document.removeEventListener("click", handleClickOutside);
      document.removeEventListener("keydown", handleKeyDown);
    });
  }

  /**
   * Toggle dropdown open state
   */
  const handleToggle = (event: MouseEvent) => {
    event.stopPropagation();
    setIsOpen(!isOpen());
  };

  return (
    <div class="agent-switcher relative">
      <button
        type="button"
        class="flex items-center gap-1.5 px-2 py-1 rounded text-xs text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] transition-colors"
        onClick={handleToggle}
        title="Switch Agent"
        aria-haspopup="listbox"
        aria-expanded={isOpen()}
      >
        <UserIcon />
        <span>{activeAgent()?.name ?? "default"}</span>
        <ChevronIcon isOpen={isOpen()} />
      </button>

      <Show when={isOpen()}>
        <div
          class="absolute bottom-full left-0 mb-1 w-48 py-1 rounded-lg bg-[var(--bg-primary)] border border-[var(--border-color)] shadow-lg z-50"
          role="listbox"
          aria-label="Available agents"
        >
          <div class="px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] uppercase">
            Switch Agent
          </div>
          <div class="border-t border-[var(--border-color)] my-1" aria-hidden="true" />
          <For each={agents() ?? []}>
            {(agent) => (
              <button
                type="button"
                class={`w-full flex items-center gap-2 px-3 py-1.5 text-left text-sm ${
                  agent.active
                    ? "bg-[var(--accent-color)]/10 text-[var(--accent-color)]"
                    : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                }`}
                onClick={() => handleSelect(agent.name)}
                disabled={agent.active}
                role="option"
                aria-selected={agent.active}
              >
                <div
                  class={`w-1.5 h-1.5 rounded-full ${
                    agent.active ? "bg-[var(--accent-color)]" : "bg-transparent"
                  }`}
                  aria-hidden="true"
                />
                {agent.name}
              </button>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
};
