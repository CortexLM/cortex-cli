import { Show, type Component } from "solid-js";
import { SafetyIndicator, type RiskLevel } from "./SafetyIndicator";
import { ToolProgress, type ToolStatus } from "./ToolProgress";
import { ToolOutput } from "./ToolOutput";

/**
 * Props for the ToolCallDisplay component
 */
export interface ToolCallDisplayProps {
  /** Name of the tool being called */
  toolName: string;
  /** Optional description of what the tool does */
  description?: string;
  /** Current execution status */
  status: ToolStatus;
  /** Tool output content (shown when completed) */
  output?: string;
  /** Error message (shown when status is 'error') */
  error?: string;
  /** Request ID for approval operations */
  requestId?: string;
  /** Risk level assessment */
  riskLevel?: RiskLevel;
  /** Callback when user approves (for approval_required status) */
  onApprove?: () => void;
  /** Callback when user denies (for approval_required status) */
  onDeny?: () => void;
  /** Optional additional CSS classes */
  class?: string;
}

/**
 * Get the appropriate border color based on status
 */
function getStatusBorderClass(status: ToolStatus): string {
  switch (status) {
    case "completed":
      return "border-green-500/30";
    case "error":
      return "border-destructive/30";
    case "approval_required":
      return "border-yellow-500/30";
    case "running":
      return "border-accent/50";
    default:
      return "border-border";
  }
}

/**
 * Get the appropriate background color based on status
 */
function getStatusBgClass(status: ToolStatus): string {
  switch (status) {
    case "completed":
      return "bg-green-500/5";
    case "error":
      return "bg-destructive/5";
    case "approval_required":
      return "bg-yellow-500/5";
    default:
      return "bg-card";
  }
}

/**
 * Status badge component showing current execution state
 */
const StatusBadge: Component<{ status: ToolStatus }> = (props) => {
  const getLabel = () => {
    switch (props.status) {
      case "pending":
        return "Pending";
      case "running":
        return "Running";
      case "completed":
        return "Completed";
      case "error":
        return "Failed";
      case "approval_required":
        return "Needs Approval";
      default:
        return "Unknown";
    }
  };

  const getClasses = () => {
    const base = "inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium";
    switch (props.status) {
      case "pending":
        return `${base} bg-muted text-muted-foreground`;
      case "running":
        return `${base} bg-accent text-accent-foreground`;
      case "completed":
        return `${base} bg-green-500/15 text-green-700 dark:text-green-400`;
      case "error":
        return `${base} bg-destructive/15 text-destructive`;
      case "approval_required":
        return `${base} bg-yellow-500/15 text-yellow-700 dark:text-yellow-400`;
      default:
        return `${base} bg-muted text-muted-foreground`;
    }
  };

  return (
    <span class={getClasses()} role="status">
      {getLabel()}
    </span>
  );
};

/**
 * ToolCallDisplay renders a complete tool execution display with status, output, and approval controls.
 *
 * Features:
 * - Visual status indicator (progress icon)
 * - Tool name and optional description
 * - Risk level badge when provided
 * - Output display when completed
 * - Error display when failed
 * - Approve/Deny buttons when approval is required
 * - Animated state transitions
 * - Dark mode support
 *
 * @example
 * ```tsx
 * <ToolCallDisplay
 *   toolName="Execute"
 *   description="Running shell command"
 *   status="running"
 *   riskLevel="medium"
 * />
 * ```
 */
export const ToolCallDisplay: Component<ToolCallDisplayProps> = (props) => {
  const borderClass = () => getStatusBorderClass(props.status);
  const bgClass = () => getStatusBgClass(props.status);

  return (
    <div
      class={`overflow-hidden rounded-lg border transition-all duration-200 ${borderClass()} ${bgClass()} ${props.class ?? ""}`}
      role="article"
      aria-label={`Tool execution: ${props.toolName}`}
    >
      {/* Header */}
      <div class="flex items-center gap-3 px-4 py-3">
        <ToolProgress status={props.status} />

        <div class="min-w-0 flex-1">
          <div class="flex items-center gap-2">
            <span class="truncate font-mono text-sm font-medium text-foreground">
              {props.toolName}
            </span>
            <Show when={props.riskLevel}>
              <SafetyIndicator level={props.riskLevel!} showLabel={false} />
            </Show>
          </div>
          <Show when={props.description}>
            <p class="mt-0.5 truncate text-xs text-muted-foreground">{props.description}</p>
          </Show>
        </div>

        {/* Status badge */}
        <StatusBadge status={props.status} />
      </div>

      {/* Approval actions */}
      <Show when={props.status === "approval_required" && props.onApprove && props.onDeny}>
        <div class="border-t border-border bg-yellow-500/5 px-4 py-3">
          <div class="flex items-center justify-between gap-4">
            <p class="text-sm text-yellow-700 dark:text-yellow-400">
              This tool requires your approval before execution.
            </p>
            <div class="flex gap-2">
              <button
                type="button"
                onClick={() => props.onDeny?.()}
                class="inline-flex items-center justify-center rounded-md border border-destructive/50 bg-destructive/10 px-3 py-1.5 text-xs font-medium text-destructive transition-colors hover:bg-destructive/20 focus:outline-none focus:ring-2 focus:ring-destructive focus:ring-offset-2 focus:ring-offset-background"
              >
                Deny
              </button>
              <button
                type="button"
                onClick={() => props.onApprove?.()}
                class="inline-flex items-center justify-center rounded-md bg-green-600 px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-green-700 focus:outline-none focus:ring-2 focus:ring-green-500 focus:ring-offset-2 focus:ring-offset-background"
              >
                Approve
              </button>
            </div>
          </div>
        </div>
      </Show>

      {/* Error display */}
      <Show when={props.status === "error" && props.error}>
        <div class="border-t border-destructive/30 bg-destructive/5 px-4 py-3">
          <div class="flex items-start gap-2">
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
              class="mt-0.5 flex-shrink-0 text-destructive"
              aria-hidden="true"
            >
              <circle cx="12" cy="12" r="10" />
              <path d="M12 8v4" />
              <path d="M12 16h.01" />
            </svg>
            <pre class="flex-1 overflow-auto whitespace-pre-wrap font-mono text-xs text-destructive">
              {props.error}
            </pre>
          </div>
        </div>
      </Show>

      {/* Output display */}
      <Show when={props.status === "completed" && props.output}>
        <div class="border-t border-border px-4 py-3">
          <ToolOutput content={props.output!} isCode collapseThreshold={500} maxHeight={300} />
        </div>
      </Show>
    </div>
  );
};
