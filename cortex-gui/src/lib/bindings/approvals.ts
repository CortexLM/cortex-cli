// Auto-generated TypeScript bindings for approval types
// Source: /root/cortex-app/crates/cli/cortex-protocol/src/approvals.rs

import type { SandboxRiskLevel } from "./protocol";

/**
 * Request for approval to apply a patch.
 */
export interface ApplyPatchApprovalRequestEvent {
  /** Unique identifier for this approval request */
  call_id: string;
  /** Turn ID this request belongs to */
  turn_id: string;
  /** The patch content to apply */
  patch: string;
  /** Files that will be modified */
  files: string[];
  /** Summary of changes */
  summary: PatchSummary;
}

/**
 * Summary of a patch.
 */
export interface PatchSummary {
  /** Number of files added */
  files_added: number;
  /** Number of files modified */
  files_modified: number;
  /** Number of files deleted */
  files_deleted: number;
  /** Total lines added */
  lines_added: number;
  /** Total lines removed */
  lines_removed: number;
}

/**
 * Request for MCP elicitation (user input required by MCP server).
 */
export interface ElicitationRequestEvent {
  /** Name of the MCP server requesting elicitation */
  server_name: string;
  /** Request ID from the MCP server */
  request_id: string;
  /** Message to display to the user */
  message: string;
  /** Schema for the expected input */
  schema?: unknown | null;
}

/**
 * Assessment of command risk level.
 */
export interface CommandRiskAssessment {
  /** Overall risk level */
  level: SandboxRiskLevel;
  /** Explanation of the risk assessment */
  explanation: string;
  /** Specific concerns identified */
  concerns: string[];
  /** Whether the command is reversible */
  reversible: boolean;
}

/**
 * Create a low-risk assessment
 */
export function createLowRiskAssessment(explanation: string): CommandRiskAssessment {
  return {
    level: "low",
    explanation,
    concerns: [],
    reversible: true,
  };
}

/**
 * Create a medium-risk assessment
 */
export function createMediumRiskAssessment(
  explanation: string,
  concerns: string[]
): CommandRiskAssessment {
  return {
    level: "medium",
    explanation,
    concerns,
    reversible: true,
  };
}

/**
 * Create a high-risk assessment
 */
export function createHighRiskAssessment(
  explanation: string,
  concerns: string[]
): CommandRiskAssessment {
  return {
    level: "high",
    explanation,
    concerns,
    reversible: false,
  };
}

/**
 * Check if a patch summary is empty
 */
export function isPatchSummaryEmpty(summary: PatchSummary): boolean {
  return summary.files_added === 0 && summary.files_modified === 0 && summary.files_deleted === 0;
}

/**
 * Get total number of files affected in a patch
 */
export function getTotalFilesAffected(summary: PatchSummary): number {
  return summary.files_added + summary.files_modified + summary.files_deleted;
}

/**
 * Get total lines changed in a patch
 */
export function getTotalLinesChanged(summary: PatchSummary): number {
  return summary.lines_added + summary.lines_removed;
}
