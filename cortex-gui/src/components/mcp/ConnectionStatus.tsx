/**
 * ConnectionStatus component
 *
 * Visual indicator for MCP server connection status.
 * Displays a colored dot with optional label and pulse animation.
 */

import type { Component } from "solid-js";
import type { McpServerStatus } from "../../lib/bindings";

/**
 * Props for the ConnectionStatus component
 */
interface ConnectionStatusProps {
  /** Current connection status */
  status: McpServerStatus;
  /** Whether to show the status label */
  showLabel?: boolean;
  /** Optional size variant */
  size?: "sm" | "md" | "lg";
  /** Optional additional CSS classes */
  class?: string;
}

/**
 * Configuration for each status type
 */
interface StatusConfig {
  /** CSS color class for the indicator */
  color: string;
  /** Human-readable label */
  label: string;
  /** Whether to show pulse animation */
  pulse: boolean;
}

/**
 * Get configuration for a given status
 */
function getStatusConfig(status: McpServerStatus): StatusConfig {
  switch (status) {
    case "connected":
      return {
        color: "bg-green-500",
        label: "Connected",
        pulse: false,
      };
    case "connecting":
      return {
        color: "bg-yellow-500",
        label: "Connecting",
        pulse: true,
      };
    case "disconnected":
      return {
        color: "bg-gray-500",
        label: "Disconnected",
        pulse: false,
      };
    case "error":
      return {
        color: "bg-red-500",
        label: "Error",
        pulse: false,
      };
    default: {
      const exhaustiveCheck: never = status;
      return {
        color: "bg-gray-500",
        label: String(exhaustiveCheck),
        pulse: false,
      };
    }
  }
}

/**
 * Get size classes for the indicator dot
 */
function getSizeClasses(size: "sm" | "md" | "lg"): string {
  switch (size) {
    case "sm":
      return "h-2 w-2";
    case "md":
      return "h-2.5 w-2.5";
    case "lg":
      return "h-3 w-3";
    default:
      return "h-2.5 w-2.5";
  }
}

/**
 * ConnectionStatus displays a visual indicator of MCP server connection state.
 *
 * Features:
 * - Colored dot indicator (green/yellow/gray/red)
 * - Optional text label
 * - Pulse animation for 'connecting' state
 * - Three size variants (sm, md, lg)
 * - Accessible with proper ARIA attributes
 *
 * @example
 * ```tsx
 * <ConnectionStatus status="connected" showLabel />
 * <ConnectionStatus status="connecting" size="lg" />
 * ```
 */
export const ConnectionStatus: Component<ConnectionStatusProps> = (props) => {
  const config = () => getStatusConfig(props.status);
  const sizeClass = () => getSizeClasses(props.size ?? "md");

  return (
    <div
      class={`flex items-center gap-2 ${props.class ?? ""}`}
      role="status"
      aria-label={`Server status: ${config().label}`}
    >
      <span
        class={`rounded-full ${sizeClass()} ${config().color} ${
          config().pulse ? "animate-pulse" : ""
        }`}
        aria-hidden="true"
      />
      {props.showLabel && <span class="text-xs text-muted-foreground">{config().label}</span>}
    </div>
  );
};
