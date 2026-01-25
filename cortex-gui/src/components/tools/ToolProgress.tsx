import { Match, Switch, type Component } from "solid-js";

/**
 * Tool execution status values
 */
export type ToolStatus = "pending" | "running" | "completed" | "error" | "approval_required";

/**
 * Props for the ToolProgress component
 */
export interface ToolProgressProps {
  /** Current status of the tool execution */
  status: ToolStatus;
  /** Optional additional CSS classes */
  class?: string;
}

/**
 * Status configuration for visual display
 */
interface StatusConfig {
  /** CSS classes for styling */
  classes: string;
  /** Accessible label */
  ariaLabel: string;
}

/**
 * Configuration for each status state
 */
const STATUS_CONFIGS: Record<ToolStatus, StatusConfig> = {
  pending: {
    classes: "text-muted-foreground",
    ariaLabel: "Pending - waiting to execute",
  },
  running: {
    classes: "text-accent-foreground animate-spin",
    ariaLabel: "Running - execution in progress",
  },
  completed: {
    classes: "text-green-600 dark:text-green-400",
    ariaLabel: "Completed successfully",
  },
  error: {
    classes: "text-destructive",
    ariaLabel: "Failed with error",
  },
  approval_required: {
    classes: "text-yellow-600 dark:text-yellow-400 animate-pulse",
    ariaLabel: "Approval required before execution",
  },
};

/**
 * Spinner SVG for running state
 */
const SpinnerIcon: Component<{ class?: string }> = (props) => (
  <svg
    class={props.class}
    xmlns="http://www.w3.org/2000/svg"
    width="16"
    height="16"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path d="M21 12a9 9 0 1 1-6.219-8.56" />
  </svg>
);

/**
 * Checkmark SVG for completed state
 */
const CheckIcon: Component<{ class?: string }> = (props) => (
  <svg
    class={props.class}
    xmlns="http://www.w3.org/2000/svg"
    width="16"
    height="16"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path d="M20 6 9 17l-5-5" />
  </svg>
);

/**
 * X icon for error state
 */
const XIcon: Component<{ class?: string }> = (props) => (
  <svg
    class={props.class}
    xmlns="http://www.w3.org/2000/svg"
    width="16"
    height="16"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path d="M18 6 6 18" />
    <path d="m6 6 12 12" />
  </svg>
);

/**
 * Clock icon for pending state
 */
const ClockIcon: Component<{ class?: string }> = (props) => (
  <svg
    class={props.class}
    xmlns="http://www.w3.org/2000/svg"
    width="16"
    height="16"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <circle cx="12" cy="12" r="10" />
    <polyline points="12 6 12 12 16 14" />
  </svg>
);

/**
 * Shield icon for approval required state
 */
const ShieldIcon: Component<{ class?: string }> = (props) => (
  <svg
    class={props.class}
    xmlns="http://www.w3.org/2000/svg"
    width="16"
    height="16"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10" />
    <path d="M12 8v4" />
    <path d="M12 16h.01" />
  </svg>
);

/**
 * ToolProgress displays an animated indicator representing the current execution status.
 *
 * Features:
 * - Spinner animation for 'running' state
 * - Checkmark icon for 'completed' state
 * - X icon for 'error' state
 * - Clock icon for 'pending' state
 * - Shield icon with pulse for 'approval_required' state
 * - Accessible with ARIA attributes
 *
 * @example
 * ```tsx
 * <ToolProgress status="running" />
 * ```
 */
export const ToolProgress: Component<ToolProgressProps> = (props) => {
  const config = () => STATUS_CONFIGS[props.status];

  return (
    <span
      class={`inline-flex items-center justify-center ${props.class ?? ""}`}
      role="status"
      aria-label={config().ariaLabel}
    >
      <Switch>
        <Match when={props.status === "pending"}>
          <ClockIcon class={config().classes} />
        </Match>
        <Match when={props.status === "running"}>
          <SpinnerIcon class={config().classes} />
        </Match>
        <Match when={props.status === "completed"}>
          <CheckIcon class={config().classes} />
        </Match>
        <Match when={props.status === "error"}>
          <XIcon class={config().classes} />
        </Match>
        <Match when={props.status === "approval_required"}>
          <ShieldIcon class={config().classes} />
        </Match>
      </Switch>
    </span>
  );
};

/**
 * Check if a status represents a terminal state (no more updates expected)
 */
export function isTerminalStatus(status: ToolStatus): boolean {
  return status === "completed" || status === "error";
}

/**
 * Check if a status requires user interaction
 */
export function requiresUserAction(status: ToolStatus): boolean {
  return status === "approval_required";
}
