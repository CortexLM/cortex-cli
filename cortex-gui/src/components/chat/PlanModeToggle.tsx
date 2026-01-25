import { Component } from "solid-js";

interface PlanModeToggleProps {
  enabled: boolean;
  onToggle: (enabled: boolean) => void;
  disabled?: boolean;
}

export const PlanModeToggle: Component<PlanModeToggleProps> = (props) => {
  return (
    <button
      class={`plan-mode-toggle flex items-center gap-1.5 px-2 py-1 rounded text-xs transition-colors duration-150 ${
        props.enabled
          ? "bg-primary/20 text-primary border border-primary/50"
          : "bg-secondary text-secondary-foreground border border-border hover:border-primary"
      }`}
      onClick={() => props.onToggle(!props.enabled)}
      disabled={props.disabled}
      title="Toggle Plan Mode (Alt+T)"
    >
      <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
        <path
          stroke-linecap="round"
          stroke-linejoin="round"
          stroke-width="2"
          d="M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2M9 5a2 2 0 002 2h2a2 2 0 002-2M9 5a2 2 0 012-2h2a2 2 0 012 2m-6 9l2 2 4-4"
        />
      </svg>
      <span>Plan</span>
    </button>
  );
};
