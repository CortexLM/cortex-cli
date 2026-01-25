import { type Component } from "solid-js";

/**
 * Risk level for tool execution safety assessment
 */
export type RiskLevel = "low" | "medium" | "high" | "critical";

/**
 * Props for the SafetyIndicator component
 */
export interface SafetyIndicatorProps {
  /** The risk level to display */
  level: RiskLevel;
  /** Whether to show the text label alongside the badge */
  showLabel?: boolean;
  /** Optional additional CSS classes */
  class?: string;
}

/**
 * Risk level configuration mapping
 */
interface RiskConfig {
  /** Label text for the risk level */
  label: string;
  /** Background color class */
  bgColor: string;
  /** Text color class */
  textColor: string;
  /** Border color class */
  borderColor: string;
  /** Icon/emoji for the risk level */
  icon: string;
  /** Accessible description */
  ariaLabel: string;
}

/**
 * Configuration for each risk level
 */
const RISK_CONFIGS: Record<RiskLevel, RiskConfig> = {
  low: {
    label: "Low Risk",
    bgColor: "bg-green-500/15",
    textColor: "text-green-700 dark:text-green-400",
    borderColor: "border-green-500/30",
    icon: "✓",
    ariaLabel: "Low risk operation - safe to proceed",
  },
  medium: {
    label: "Medium Risk",
    bgColor: "bg-yellow-500/15",
    textColor: "text-yellow-700 dark:text-yellow-400",
    borderColor: "border-yellow-500/30",
    icon: "⚠",
    ariaLabel: "Medium risk operation - review before proceeding",
  },
  high: {
    label: "High Risk",
    bgColor: "bg-orange-500/15",
    textColor: "text-orange-700 dark:text-orange-400",
    borderColor: "border-orange-500/30",
    icon: "⚠",
    ariaLabel: "High risk operation - careful review required",
  },
  critical: {
    label: "Critical",
    bgColor: "bg-red-500/15",
    textColor: "text-red-700 dark:text-red-400",
    borderColor: "border-red-500/30",
    icon: "✗",
    ariaLabel: "Critical risk operation - may cause irreversible changes",
  },
};

/**
 * SafetyIndicator displays a colored badge indicating the risk level of a tool operation.
 *
 * Features:
 * - Color-coded by risk level (green, yellow, orange, red)
 * - Optional text label display
 * - Accessible with ARIA attributes
 * - Dark mode support
 *
 * @example
 * ```tsx
 * <SafetyIndicator level="high" showLabel />
 * ```
 */
export const SafetyIndicator: Component<SafetyIndicatorProps> = (props) => {
  const config = () => RISK_CONFIGS[props.level];

  const baseClasses =
    "inline-flex items-center gap-1 rounded-md border px-2 py-0.5 text-xs font-medium transition-colors";

  return (
    <span
      class={`${baseClasses} ${config().bgColor} ${config().textColor} ${config().borderColor} ${props.class ?? ""}`}
      role="status"
      aria-label={config().ariaLabel}
    >
      <span aria-hidden="true" class="text-[10px]">
        {config().icon}
      </span>
      {props.showLabel !== false && <span>{config().label}</span>}
    </span>
  );
};

/**
 * Get the risk level label text
 */
export function getRiskLevelLabel(level: RiskLevel): string {
  return RISK_CONFIGS[level].label;
}

/**
 * Check if a risk level requires explicit user approval
 */
export function requiresApproval(level: RiskLevel): boolean {
  return level === "high" || level === "critical";
}
