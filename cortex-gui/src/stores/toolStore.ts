/**
 * Tool store for managing tool executions and approval requests
 *
 * Provides reactive state management for:
 * - Pending approval requests
 * - Tool execution states
 * - Approval/denial actions via Tauri
 */

import { createStore } from "solid-js/store";
import { respondToExecApproval, respondToPatchApproval } from "../lib/tauri";
import type { ReviewDecision, SandboxRiskLevel } from "../lib/bindings";

/**
 * Risk level for tool operations
 */
export type RiskLevel = "low" | "medium" | "high" | "critical";

/**
 * Approval request for a tool execution
 */
export interface ApprovalRequest {
  /** Unique identifier for this approval request */
  id: string;
  /** Session ID this request belongs to */
  sessionId: string;
  /** Type of approval request */
  type: "exec" | "patch";
  /** Name of the tool requesting approval */
  toolName: string;
  /** Command or content to be executed */
  command?: string;
  /** Description of the operation */
  description?: string;
  /** Risk level assessment */
  riskLevel: RiskLevel;
  /** Explanation of the risk */
  riskExplanation?: string;
  /** Files affected (for patch approvals) */
  files?: string[];
  /** Timestamp when the request was created */
  createdAt: number;
}

/**
 * Tool execution tracking information
 */
export interface ToolExecution {
  /** Unique call ID for the execution */
  callId: string;
  /** Session ID this execution belongs to */
  sessionId: string;
  /** Name of the tool being executed */
  toolName: string;
  /** Current execution status */
  status: "pending" | "running" | "completed" | "error" | "approval_required";
  /** Tool output content */
  output?: string;
  /** Error message if failed */
  error?: string;
  /** Risk level */
  riskLevel?: RiskLevel;
  /** Start timestamp */
  startedAt: number;
  /** Completion timestamp */
  completedAt?: number;
  /** Duration in milliseconds */
  durationMs?: number;
}

/**
 * Tool store state shape
 */
interface ToolState {
  /** List of pending approval requests */
  pendingApprovals: ApprovalRequest[];
  /** Map of tool executions by call ID */
  toolExecutions: Record<string, ToolExecution>;
  /** Whether an approval action is in progress */
  isProcessing: boolean;
  /** Error message from last failed operation */
  error: string | null;
}

const [state, setState] = createStore<ToolState>({
  pendingApprovals: [],
  toolExecutions: {},
  isProcessing: false,
  error: null,
});

/**
 * Map sandbox risk level to our risk level type
 */
function mapSandboxRiskLevel(level: SandboxRiskLevel): RiskLevel {
  switch (level) {
    case "low":
      return "low";
    case "medium":
      return "medium";
    case "high":
      return "high";
    default:
      return "medium";
  }
}

/**
 * Clear any existing error state
 */
function clearError(): void {
  if (state.error !== null) {
    setState("error", null);
  }
}

/**
 * Set error state with proper string conversion
 */
function setError(error: unknown): void {
  const errorMessage = error instanceof Error ? error.message : String(error);
  setState("error", errorMessage);
}

/**
 * Tool store with reactive getters and async actions
 */
export const toolStore = {
  // ========================================
  // Getters
  // ========================================

  /** Get all pending approval requests */
  get pendingApprovals(): ApprovalRequest[] {
    return state.pendingApprovals;
  },

  /** Get the oldest pending approval (next to process) */
  get nextPendingApproval(): ApprovalRequest | undefined {
    return state.pendingApprovals[0];
  },

  /** Check if there are any pending approvals */
  get hasPendingApprovals(): boolean {
    return state.pendingApprovals.length > 0;
  },

  /** Get all tool executions */
  get toolExecutions(): Record<string, ToolExecution> {
    return state.toolExecutions;
  },

  /** Get whether an approval action is in progress */
  get isProcessing(): boolean {
    return state.isProcessing;
  },

  /** Get current error message */
  get error(): string | null {
    return state.error;
  },

  // ========================================
  // Actions - Approval Requests
  // ========================================

  /**
   * Add a new pending approval request
   *
   * @param request - The approval request to add
   */
  addPendingApproval(request: ApprovalRequest): void {
    setState("pendingApprovals", (prev) => [...prev, request]);
  },

  /**
   * Create and add an exec approval request from an event
   *
   * @param sessionId - The session ID
   * @param callId - The call ID
   * @param command - The command to execute
   * @param riskLevel - The sandbox risk level
   * @param explanation - Risk explanation
   */
  addExecApprovalFromEvent(
    sessionId: string,
    callId: string,
    command: string[],
    riskLevel?: SandboxRiskLevel,
    explanation?: string
  ): void {
    const request: ApprovalRequest = {
      id: callId,
      sessionId,
      type: "exec",
      toolName: "Execute",
      command: command.join(" "),
      riskLevel: riskLevel ? mapSandboxRiskLevel(riskLevel) : "medium",
      riskExplanation: explanation,
      createdAt: Date.now(),
    };
    this.addPendingApproval(request);
  },

  /**
   * Create and add a patch approval request from an event
   *
   * @param sessionId - The session ID
   * @param callId - The call ID
   * @param patch - The patch content
   * @param files - Files affected
   */
  addPatchApprovalFromEvent(
    sessionId: string,
    callId: string,
    patch: string,
    files: string[]
  ): void {
    const request: ApprovalRequest = {
      id: callId,
      sessionId,
      type: "patch",
      toolName: "ApplyPatch",
      command: patch,
      files,
      riskLevel: "medium",
      description: `Modify ${files.length} file(s)`,
      createdAt: Date.now(),
    };
    this.addPendingApproval(request);
  },

  /**
   * Remove a pending approval request by ID
   *
   * @param requestId - The request ID to remove
   */
  removePendingApproval(requestId: string): void {
    setState("pendingApprovals", (prev) => prev.filter((r) => r.id !== requestId));
  },

  /**
   * Approve a pending request
   *
   * @param requestId - The request ID to approve
   * @param forSession - Whether to approve for the entire session
   */
  async approve(requestId: string, forSession: boolean = false): Promise<void> {
    const request = state.pendingApprovals.find((r) => r.id === requestId);
    if (!request) {
      setError(`Approval request not found: ${requestId}`);
      return;
    }

    setState("isProcessing", true);
    clearError();

    try {
      const decision: ReviewDecision = forSession ? "approved_for_session" : "approved";

      if (request.type === "exec") {
        await respondToExecApproval(request.sessionId, requestId, decision);
      } else {
        await respondToPatchApproval(request.sessionId, requestId, decision);
      }

      this.removePendingApproval(requestId);
    } catch (error) {
      setError(error);
      throw error;
    } finally {
      setState("isProcessing", false);
    }
  },

  /**
   * Deny a pending request
   *
   * @param requestId - The request ID to deny
   * @param abort - Whether to abort the entire turn
   */
  async deny(requestId: string, abort: boolean = false): Promise<void> {
    const request = state.pendingApprovals.find((r) => r.id === requestId);
    if (!request) {
      setError(`Approval request not found: ${requestId}`);
      return;
    }

    setState("isProcessing", true);
    clearError();

    try {
      const decision: ReviewDecision = abort ? "abort" : "denied";

      if (request.type === "exec") {
        await respondToExecApproval(request.sessionId, requestId, decision);
      } else {
        await respondToPatchApproval(request.sessionId, requestId, decision);
      }

      this.removePendingApproval(requestId);
    } catch (error) {
      setError(error);
      throw error;
    } finally {
      setState("isProcessing", false);
    }
  },

  // ========================================
  // Actions - Tool Executions
  // ========================================

  /**
   * Start tracking a tool execution
   *
   * @param execution - The execution to track
   */
  startExecution(execution: Omit<ToolExecution, "startedAt" | "status">): void {
    setState("toolExecutions", execution.callId, {
      ...execution,
      status: "running",
      startedAt: Date.now(),
    });
  },

  /**
   * Update an existing tool execution
   *
   * @param callId - The call ID to update
   * @param updates - Partial updates to apply
   */
  updateExecution(callId: string, updates: Partial<ToolExecution>): void {
    if (state.toolExecutions[callId]) {
      setState("toolExecutions", callId, updates);
    }
  },

  /**
   * Mark a tool execution as completed
   *
   * @param callId - The call ID
   * @param output - The execution output
   * @param durationMs - Duration in milliseconds
   */
  completeExecution(callId: string, output: string, durationMs: number): void {
    if (state.toolExecutions[callId]) {
      setState("toolExecutions", callId, {
        status: "completed",
        output,
        durationMs,
        completedAt: Date.now(),
      });
    }
  },

  /**
   * Mark a tool execution as failed
   *
   * @param callId - The call ID
   * @param error - The error message
   */
  failExecution(callId: string, error: string): void {
    if (state.toolExecutions[callId]) {
      setState("toolExecutions", callId, {
        status: "error",
        error,
        completedAt: Date.now(),
      });
    }
  },

  /**
   * Get a specific tool execution by call ID
   *
   * @param callId - The call ID to look up
   */
  getExecution(callId: string): ToolExecution | undefined {
    return state.toolExecutions[callId];
  },

  /**
   * Clear all tool executions for a session
   *
   * @param sessionId - The session ID to clear
   */
  clearSessionExecutions(sessionId: string): void {
    setState("toolExecutions", (prev) => {
      const filtered: Record<string, ToolExecution> = {};
      for (const [key, value] of Object.entries(prev)) {
        if (value.sessionId !== sessionId) {
          filtered[key] = value;
        }
      }
      return filtered;
    });
  },

  /**
   * Clear all pending approvals for a session
   *
   * @param sessionId - The session ID to clear
   */
  clearSessionApprovals(sessionId: string): void {
    setState("pendingApprovals", (prev) => prev.filter((r) => r.sessionId !== sessionId));
  },

  /**
   * Clear all state for a session
   *
   * @param sessionId - The session ID to clear
   */
  clearSession(sessionId: string): void {
    this.clearSessionExecutions(sessionId);
    this.clearSessionApprovals(sessionId);
  },

  /**
   * Clear the current error state
   */
  clearError(): void {
    clearError();
  },
};
