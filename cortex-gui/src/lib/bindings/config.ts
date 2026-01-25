// Auto-generated TypeScript bindings for configuration types
// Source: /root/cortex-app/crates/cli/cortex-protocol/src/config_types.rs

import type { ReasoningEffort, ReasoningSummary } from "./protocol";

// Re-export for convenience
export type { ReasoningEffort, ReasoningSummary };

/**
 * Sandbox mode configuration.
 * NOTE: Fabric uses DangerFullAccess by default (no sandbox).
 */
export type SandboxMode = "danger-full-access" | "read-only" | "workspace-write";

/**
 * Trust level for projects.
 */
export type TrustLevel = "trusted" | "untrusted";

/**
 * Forced login method restriction.
 */
export type ForcedLoginMethod = "api-key" | "chat-gpt";

/**
 * Verbosity level for model output.
 */
export type Verbosity = "terse" | "normal" | "verbose";

/**
 * Format for reasoning summaries.
 */
export type ReasoningSummaryFormat = "text" | "structured";

/**
 * Default values for configuration options
 */
export const CONFIG_DEFAULTS = {
  reasoningEffort: "medium" as const satisfies ReasoningEffort,
  reasoningSummary: "none" as const satisfies ReasoningSummary,
  sandboxMode: "danger-full-access" as const satisfies SandboxMode,
  reasoningSummaryFormat: "text" as const satisfies ReasoningSummaryFormat,
};

/**
 * Session configuration options
 */
export interface SessionConfig {
  /** Model identifier to use */
  model: string;
  /** Working directory for the session */
  cwd: string;
  /** Approval policy for commands */
  approval_policy: import("./protocol").AskForApproval;
  /** Sandbox policy for execution */
  sandbox_policy: import("./protocol").SandboxPolicy;
  /** Reasoning effort level */
  reasoning_effort?: ReasoningEffort | null;
  /** Reasoning summary mode */
  reasoning_summary: ReasoningSummary;
  /** Optional final output JSON schema */
  final_output_json_schema?: unknown | null;
}

/**
 * Session information returned after creation
 */
export interface SessionInfo {
  /** Unique session identifier */
  session_id: string;
  /** Parent session ID if forked */
  parent_session_id?: string | null;
  /** Model being used */
  model: string;
  /** Model provider identifier */
  model_provider_id: string;
  /** Current working directory */
  cwd: string;
  /** Active approval policy */
  approval_policy: import("./protocol").AskForApproval;
  /** Active sandbox policy */
  sandbox_policy: import("./protocol").SandboxPolicy;
  /** Reasoning effort level */
  reasoning_effort?: ReasoningEffort | null;
  /** History log identifier */
  history_log_id: number;
  /** Number of history entries */
  history_entry_count: number;
  /** Path to rollout data */
  rollout_path: string;
}

/**
 * Create a default session configuration
 */
export function createDefaultSessionConfig(model: string, cwd: string): SessionConfig {
  return {
    model,
    cwd,
    approval_policy: "on-request",
    sandbox_policy: { type: "danger-full-access" },
    reasoning_effort: CONFIG_DEFAULTS.reasoningEffort,
    reasoning_summary: CONFIG_DEFAULTS.reasoningSummary,
    final_output_json_schema: null,
  };
}

/**
 * Create a sandbox-restricted session configuration
 */
export function createSandboxedSessionConfig(
  model: string,
  cwd: string,
  writableRoots: string[] = []
): SessionConfig {
  return {
    model,
    cwd,
    approval_policy: "untrusted",
    sandbox_policy: {
      type: "workspace-write",
      writable_roots: writableRoots.length > 0 ? writableRoots : [cwd],
      network_access: false,
      exclude_tmpdir_env_var: false,
      exclude_slash_tmp: false,
    },
    reasoning_effort: CONFIG_DEFAULTS.reasoningEffort,
    reasoning_summary: CONFIG_DEFAULTS.reasoningSummary,
    final_output_json_schema: null,
  };
}
