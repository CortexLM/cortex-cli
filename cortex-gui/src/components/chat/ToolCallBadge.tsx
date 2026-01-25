import { Show, type Component } from "solid-js";
import type { ToolState } from "../../lib/bindings";

/**
 * Represents a tool execution with its state
 */
interface ToolExecution {
  /** Unique identifier for the tool call */
  callId: string;
  /** Name of the tool being called */
  name: string;
  /** Tool execution state */
  state: ToolState;
}

/**
 * Props for the ToolCallBadge component
 */
interface ToolCallBadgeProps {
  /** The tool execution to display */
  tool: ToolExecution;
}

/**
 * Returns the appropriate status icon based on tool state
 */
function getStatusIcon(state: ToolState): string {
  switch (state.status) {
    case "pending":
      return "⏳";
    case "running":
      return "🔄";
    case "completed":
      return "✓";
    case "error":
      return "✗";
    default:
      return "•";
  }
}

/**
 * Returns the appropriate CSS classes based on tool state
 */
function getStatusClasses(state: ToolState): string {
  const baseClasses = "inline-flex items-center gap-1.5 rounded-md px-2 py-1 text-xs font-medium";

  switch (state.status) {
    case "pending":
      return `${baseClasses} bg-muted text-muted-foreground`;
    case "running":
      return `${baseClasses} bg-accent text-accent-foreground animate-pulse`;
    case "completed":
      return `${baseClasses} bg-primary/20 text-primary`;
    case "error":
      return `${baseClasses} bg-destructive/20 text-destructive`;
    default:
      return `${baseClasses} bg-muted text-muted-foreground`;
  }
}

/**
 * ToolCallBadge displays a compact badge showing tool execution status.
 * Visual state indicates pending, running, completed, or error.
 */
export const ToolCallBadge: Component<ToolCallBadgeProps> = (props) => {
  const statusLabel = () => {
    switch (props.tool.state.status) {
      case "pending":
        return "Pending";
      case "running":
        return props.tool.state.title ?? "Running";
      case "completed":
        return props.tool.state.title;
      case "error":
        return props.tool.state.message;
      default:
        return "Unknown";
    }
  };

  return (
    <div
      class={getStatusClasses(props.tool.state)}
      role="status"
      aria-label={`Tool ${props.tool.name}: ${statusLabel()}`}
    >
      <span aria-hidden="true">{getStatusIcon(props.tool.state)}</span>
      <span class="font-mono">{props.tool.name}</span>
      <Show when={props.tool.state.status === "completed" && props.tool.state.title}>
        <span class="text-muted-foreground">— {statusLabel()}</span>
      </Show>
      <Show when={props.tool.state.status === "error"}>
        <span class="truncate max-w-[150px]" title={statusLabel()}>
          — {statusLabel()}
        </span>
      </Show>
    </div>
  );
};

export type { ToolExecution };
