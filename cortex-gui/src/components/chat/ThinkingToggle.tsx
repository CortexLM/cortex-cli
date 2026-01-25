import { Component, Show, For, createEffect } from "solid-js";
import { thinkingStore, ThinkingLevel } from "../../stores/thinkingStore";

interface ThinkingToggleProps {
  sessionId: string;
  agentType?: "claude" | "codex";
}

export const ThinkingToggle: Component<ThinkingToggleProps> = (props) => {
  createEffect(() => {
    thinkingStore.setSessionId(props.sessionId, props.agentType);
  });

  const levelColor = () => {
    switch (thinkingStore.level) {
      case "off":
        return "text-[var(--text-tertiary)]";
      case "on":
        return "text-blue-400";
      case "low":
        return "text-green-400";
      case "medium":
        return "text-yellow-400";
      case "high":
        return "text-orange-400";
      case "xhigh":
        return "text-red-400";
    }
  };

  const codexLevels: ThinkingLevel[] = ["off", "low", "medium", "high", "xhigh"];

  return (
    <div class="thinking-toggle flex items-center gap-2">
      <Show
        when={props.agentType === "codex"}
        fallback={
          // Claude: Simple toggle
          <button
            onClick={() => thinkingStore.toggle()}
            class={`flex items-center gap-1.5 px-2 py-1 rounded text-xs transition-colors hover:bg-[var(--bg-hover)] ${levelColor()}`}
            title="Toggle thinking mode"
          >
            <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="2"
                d="M9.663 17h4.673M12 3v1m6.364 1.636l-.707.707M21 12h-1M4 12H3m3.343-5.657l-.707-.707m2.828 9.9a5 5 0 117.072 0l-.548.547A3.374 3.374 0 0014 18.469V19a2 2 0 11-4 0v-.531c0-.895-.356-1.754-.988-2.386l-.548-.547z"
              />
            </svg>
            <span>{thinkingStore.label}</span>
          </button>
        }
      >
        {/* Codex: Level selector */}
        <div class="flex items-center gap-1 bg-[var(--bg-secondary)] rounded-lg p-0.5">
          <For each={codexLevels}>
            {(level) => (
              <button
                onClick={() => thinkingStore.setLevel(level)}
                class={`px-2 py-1 text-xs rounded transition-colors ${
                  thinkingStore.level === level
                    ? "bg-[var(--accent-color)] text-white"
                    : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                }`}
              >
                {level === "off" ? "Off" : level === "xhigh" ? "XH" : level.charAt(0).toUpperCase()}
              </button>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
};
