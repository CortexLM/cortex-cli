/**
 * Tauri API wrapper with typed bindings for Cortex GUI
 *
 * This module provides type-safe wrappers around Tauri's invoke and event APIs,
 * ensuring that all communication with the Rust backend is properly typed.
 */

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  SessionConfig,
  SessionInfo,
  Event,
  EventMsg,
  Submission,
  Op,
  UserInput,
  ReviewDecision,
  ElicitationAction,
  AskForApproval,
  SandboxPolicy,
  ReasoningEffort,
  ReasoningSummary,
  ReviewRequest,
  Checkpoint,
  GitStatus,
} from "./bindings";

// ============================================================
// Configuration Types
// ============================================================

/**
 * Override options for turn context configuration.
 */
export interface TurnContextOverride {
  /** Working directory override */
  cwd?: string;
  /** Model identifier override */
  model?: string;
  /** Approval policy override */
  approval_policy?: string;
  /** Sandbox policy override */
  sandbox_policy?: string;
}

/**
 * Information about an available AI model.
 */
export interface ModelInfo {
  /** Unique model identifier */
  id: string;
  /** Human-readable model name */
  name: string;
  /** Provider name (e.g., 'anthropic', 'openai') */
  provider: string;
  /** Maximum context window size in tokens */
  context_window: number;
  /** Whether the model is currently available for use */
  available: boolean;
}

/**
 * Information about an available agent profile.
 */
export interface AgentInfo {
  /** Agent profile name */
  name: string;
  /** Optional description of the agent's capabilities */
  description?: string | null;
  /** Whether this agent is currently active */
  active: boolean;
}

// ============================================================
// Session Management
// ============================================================

/**
 * Represents a turn in the session timeline for undo/redo navigation.
 */
export interface TimelineTurn {
  /** Index of the turn in the timeline */
  index: number;
  /** Unix timestamp of when the turn occurred */
  timestamp: number;
  /** Whether this turn can be undone */
  can_undo: boolean;
  /** Whether this turn can be redone */
  can_redo: boolean;
  /** Whether this turn has forks branching from it */
  has_fork: boolean;
  /** Optional summary description of the turn */
  summary?: string | null;
}

/**
 * Create a new agent session with the specified configuration.
 *
 * @param config - Session configuration including model, working directory, and policies
 * @returns Promise resolving to session information
 */
export async function createSession(config: SessionConfig): Promise<SessionInfo> {
  return invoke<SessionInfo>("create_session", { config });
}

/**
 * List all active sessions.
 *
 * @returns Promise resolving to an array of session information
 */
export async function listSessions(): Promise<SessionInfo[]> {
  return invoke<SessionInfo[]>("list_sessions");
}

/**
 * Get information about a specific session.
 *
 * @param sessionId - The session identifier
 * @returns Promise resolving to session information or null if not found
 */
export async function getSession(sessionId: string): Promise<SessionInfo | null> {
  return invoke<SessionInfo | null>("get_session", { sessionId });
}

/**
 * Delete and cleanup a session.
 *
 * @param sessionId - The session identifier to delete
 */
export async function deleteSession(sessionId: string): Promise<void> {
  return invoke<void>("delete_session", { sessionId });
}

/**
 * Fork an existing session at a specific point.
 *
 * @param sessionId - The session to fork
 * @param forkPointMessageId - Optional message ID to fork from
 * @returns Promise resolving to the new session information
 */
export async function forkSession(
  sessionId: string,
  forkPointMessageId?: string
): Promise<SessionInfo> {
  return invoke<SessionInfo>("fork_session", {
    sessionId,
    forkPointMessageId: forkPointMessageId ?? null,
  });
}

/**
 * Resume an existing session from a conversation ID.
 *
 * @param conversationId - The conversation identifier to resume
 * @returns Promise resolving to the resumed session information
 */
export async function resumeSession(conversationId: string): Promise<SessionInfo> {
  return invoke<SessionInfo>("resume_session", { conversationId });
}

// ============================================================
// Message Submission
// ============================================================

/**
 * Submit a user message to the agent.
 *
 * @param sessionId - The session to send the message to
 * @param items - Array of user input items (text, images, files, etc.)
 */
export async function submitUserInput(sessionId: string, items: UserInput[]): Promise<void> {
  const submission: Submission = {
    id: crypto.randomUUID(),
    op: { type: "user_input", items },
  };
  return invoke<void>("submit", { sessionId, submission });
}

/**
 * Submit a full user turn with context.
 *
 * @param sessionId - The session identifier
 * @param items - User input items
 * @param options - Turn context options
 */
export async function submitUserTurn(
  sessionId: string,
  items: UserInput[],
  options: {
    cwd: string;
    approvalPolicy: AskForApproval;
    sandboxPolicy: SandboxPolicy;
    model: string;
    effort?: ReasoningEffort | null;
    summary: ReasoningSummary;
    finalOutputJsonSchema?: unknown | null;
  }
): Promise<void> {
  const submission: Submission = {
    id: crypto.randomUUID(),
    op: {
      type: "user_turn",
      items,
      cwd: options.cwd,
      approval_policy: options.approvalPolicy,
      sandbox_policy: options.sandboxPolicy,
      model: options.model,
      effort: options.effort ?? null,
      summary: options.summary,
      final_output_json_schema: options.finalOutputJsonSchema ?? null,
    },
  };
  return invoke<void>("submit", { sessionId, submission });
}

/**
 * Submit a raw operation to the agent.
 *
 * @param sessionId - The session identifier
 * @param op - The operation to submit
 */
export async function submitOp(sessionId: string, op: Op): Promise<void> {
  const submission: Submission = {
    id: crypto.randomUUID(),
    op,
  };
  return invoke<void>("submit", { sessionId, submission });
}

// ============================================================
// Control Operations
// ============================================================

/**
 * Interrupt the current task.
 *
 * @param sessionId - The session to interrupt
 */
export async function interrupt(sessionId: string): Promise<void> {
  return submitOp(sessionId, { type: "interrupt" });
}

/**
 * Shutdown the agent.
 *
 * @param sessionId - The session identifier
 */
export async function shutdown(sessionId: string): Promise<void> {
  return submitOp(sessionId, { type: "shutdown" });
}

// ============================================================
// Context Management (Direct Commands)
// ============================================================

/**
 * Undo the last turn in a session.
 * This is a direct command that doesn't go through submitOp.
 *
 * @param sessionId - The session identifier
 */
export async function undoTurn(sessionId: string): Promise<void> {
  return invoke<void>("undo_turn", { sessionId });
}

/**
 * Redo the last undone turn.
 * This is a direct command that doesn't go through submitOp.
 *
 * @param sessionId - The session identifier
 */
export async function redoTurn(sessionId: string): Promise<void> {
  return invoke<void>("redo_turn", { sessionId });
}

/**
 * Compact the context window of a session.
 * This is a direct command that doesn't go through submitOp.
 *
 * @param sessionId - The session identifier
 */
export async function compactContext(sessionId: string): Promise<void> {
  return invoke<void>("compact_context", { sessionId });
}

/**
 * Undo the last turn in the session.
 * Uses direct command for better error handling.
 *
 * @param sessionId - The session identifier
 */
export async function undo(sessionId: string): Promise<void> {
  return undoTurn(sessionId);
}

/**
 * Redo the last undone turn.
 * Uses direct command for better error handling.
 *
 * @param sessionId - The session identifier
 */
export async function redo(sessionId: string): Promise<void> {
  return redoTurn(sessionId);
}

/**
 * Compact the conversation context.
 * Uses direct command for better error handling.
 *
 * @param sessionId - The session identifier
 */
export async function compact(sessionId: string): Promise<void> {
  return compactContext(sessionId);
}

// ============================================================
// Approval Operations
// ============================================================

/**
 * Extended approval decision options for direct Tauri commands.
 *
 * Maps to ReviewDecision but provides explicit snake_case values
 * that match the Rust enum serialization.
 */
export type ExtendedApprovalDecision = "approved" | "approved_for_session" | "denied" | "abort";

/**
 * Respond to an execution approval request.
 *
 * @param sessionId - The session identifier
 * @param requestId - The approval request ID
 * @param decision - The user's decision
 */
export async function respondToExecApproval(
  sessionId: string,
  requestId: string,
  decision: ReviewDecision
): Promise<void> {
  return submitOp(sessionId, {
    type: "exec_approval",
    id: requestId,
    decision,
  });
}

/**
 * Respond to a patch approval request.
 *
 * @param sessionId - The session identifier
 * @param requestId - The approval request ID
 * @param decision - The user's decision
 */
export async function respondToPatchApproval(
  sessionId: string,
  requestId: string,
  decision: ReviewDecision
): Promise<void> {
  return submitOp(sessionId, {
    type: "patch_approval",
    id: requestId,
    decision,
  });
}

/**
 * Approve or deny a tool execution with extended options.
 *
 * Uses direct Tauri command for better error handling and
 * supports all approval decision types.
 *
 * @param sessionId - The session identifier
 * @param requestId - The approval request ID (call_id)
 * @param decision - The extended approval decision
 *
 * @example
 * ```typescript
 * // Approve single execution
 * await approveToolExtended(sessionId, callId, 'approved');
 *
 * // Approve for entire session
 * await approveToolExtended(sessionId, callId, 'approved_for_session');
 *
 * // Deny and let agent try alternative
 * await approveToolExtended(sessionId, callId, 'denied');
 *
 * // Abort entire operation
 * await approveToolExtended(sessionId, callId, 'abort');
 * ```
 */
export async function approveToolExtended(
  sessionId: string,
  requestId: string,
  decision: ExtendedApprovalDecision
): Promise<void> {
  return invoke<void>("approve_tool_extended", {
    sessionId,
    requestId,
    decision,
  });
}

/**
 * Approve or deny a file patch operation.
 *
 * Uses direct Tauri command for better error handling.
 *
 * @param sessionId - The session identifier
 * @param requestId - The approval request ID (call_id)
 * @param decision - The approval decision
 */
export async function approvePatch(
  sessionId: string,
  requestId: string,
  decision: ExtendedApprovalDecision
): Promise<void> {
  return invoke<void>("approve_patch", {
    sessionId,
    requestId,
    decision,
  });
}

/**
 * Respond to an MCP elicitation request.
 *
 * @param sessionId - The session identifier
 * @param serverName - The MCP server name
 * @param requestId - The request ID
 * @param decision - The user's decision
 */
export async function respondToElicitation(
  sessionId: string,
  serverName: string,
  requestId: string,
  decision: ElicitationAction
): Promise<void> {
  return submitOp(sessionId, {
    type: "resolve_elicitation",
    server_name: serverName,
    request_id: requestId,
    decision,
  });
}

// ============================================================
// MCP Operations
// ============================================================

/**
 * List available MCP tools.
 *
 * @param sessionId - The session identifier
 */
export async function listMcpTools(sessionId: string): Promise<void> {
  return submitOp(sessionId, { type: "list_mcp_tools" });
}

/**
 * Reload all MCP servers.
 *
 * @param sessionId - The session identifier
 */
export async function reloadMcpServers(sessionId: string): Promise<void> {
  return submitOp(sessionId, { type: "reload_mcp_servers" });
}

/**
 * Enable an MCP server.
 *
 * @param sessionId - The session identifier
 * @param name - The server name to enable
 */
export async function enableMcpServer(sessionId: string, name: string): Promise<void> {
  return submitOp(sessionId, { type: "enable_mcp_server", name });
}

/**
 * Disable an MCP server.
 *
 * @param sessionId - The session identifier
 * @param name - The server name to disable
 */
export async function disableMcpServer(sessionId: string, name: string): Promise<void> {
  return submitOp(sessionId, { type: "disable_mcp_server", name });
}

// ============================================================
// Review Operations
// ============================================================

/**
 * Request a code review.
 *
 * @param sessionId - The session identifier
 * @param reviewRequest - The review request configuration
 */
export async function requestReview(
  sessionId: string,
  reviewRequest: ReviewRequest
): Promise<void> {
  return submitOp(sessionId, { type: "review", review_request: reviewRequest });
}

// ============================================================
// Context Operations
// ============================================================

/**
 * Override turn context settings.
 *
 * @param sessionId - The session identifier
 * @param overrides - Partial context overrides
 */
export async function overrideTurnContext(
  sessionId: string,
  overrides: {
    cwd?: string | null;
    approvalPolicy?: AskForApproval | null;
    sandboxPolicy?: SandboxPolicy | null;
    model?: string | null;
    effort?: ReasoningEffort | null;
    summary?: ReasoningSummary | null;
  }
): Promise<void> {
  return submitOp(sessionId, {
    type: "override_turn_context",
    cwd: overrides.cwd,
    approval_policy: overrides.approvalPolicy,
    sandbox_policy: overrides.sandboxPolicy,
    model: overrides.model,
    effort: overrides.effort,
    summary: overrides.summary,
  });
}

/**
 * Switch the active agent profile.
 *
 * @param sessionId - The session identifier
 * @param agentName - The agent name to switch to
 */
export async function switchAgent(sessionId: string, agentName: string): Promise<void> {
  return submitOp(sessionId, { type: "switch_agent", name: agentName });
}

/**
 * List available custom prompts.
 *
 * @param sessionId - The session identifier
 */
export async function listCustomPrompts(sessionId: string): Promise<void> {
  return submitOp(sessionId, { type: "list_custom_prompts" });
}

// ============================================================
// History Operations
// ============================================================

/**
 * Add an entry to persistent history.
 *
 * @param sessionId - The session identifier
 * @param text - The text to add to history
 */
export async function addToHistory(sessionId: string, text: string): Promise<void> {
  return submitOp(sessionId, { type: "add_to_history", text });
}

/**
 * Request a history entry.
 *
 * @param sessionId - The session identifier
 * @param offset - The offset in history
 * @param logId - The history log ID
 */
export async function getHistoryEntry(
  sessionId: string,
  offset: number,
  logId: number
): Promise<void> {
  return submitOp(sessionId, {
    type: "get_history_entry_request",
    offset,
    log_id: logId,
  });
}

/**
 * Get session timeline information with undo/redo states.
 *
 * @param sessionId - The session identifier
 * @returns Promise resolving to an array of timeline turns
 */
export async function getSessionTimeline(sessionId: string): Promise<TimelineTurn[]> {
  return invoke<TimelineTurn[]>("get_session_timeline", { sessionId });
}

// ============================================================
// Share Operations
// ============================================================

/**
 * Result of sharing a session.
 */
export interface ShareResult {
  /** The shareable URL */
  url: string;
  /** Whether the share is public */
  is_public: boolean;
  /** Unix timestamp when the share expires (if applicable) */
  expires_at?: number | null;
}

/**
 * Available export formats.
 */
export type ExportFormat = "json" | "markdown" | "text";

/**
 * Metadata about an exported session.
 */
export interface ExportMetadata {
  /** The session identifier */
  session_id: string;
  /** The conversation identifier (if applicable) */
  conversation_id?: string | null;
  /** Unix timestamp when the export was created */
  exported_at: number;
  /** Number of turns in the exported session */
  turn_count: number;
  /** Model used in the session (if available) */
  model?: string | null;
}

/**
 * Result of exporting a session.
 */
export interface ExportedSession {
  /** The export format used */
  format: ExportFormat;
  /** The exported content */
  content: string;
  /** Metadata about the export */
  metadata: ExportMetadata;
}

/**
 * Share the current session and get a shareable URL.
 *
 * @param sessionId - The session identifier
 * @returns Promise resolving to share result with URL
 */
export async function shareSession(sessionId: string): Promise<ShareResult> {
  return invoke<ShareResult>("share_session", { sessionId });
}

/**
 * Unshare (revoke sharing for) a session.
 *
 * @param sessionId - The session identifier
 */
export async function unshareSession(sessionId: string): Promise<void> {
  return invoke<void>("unshare_session", { sessionId });
}

/**
 * Export a session in the specified format.
 *
 * @param sessionId - The session identifier
 * @param format - The export format
 * @returns Promise resolving to the exported session data
 */
export async function exportSession(
  sessionId: string,
  format: ExportFormat
): Promise<ExportedSession> {
  return invoke<ExportedSession>("export_session", { sessionId, format });
}

/**
 * Import a session from exported data.
 *
 * @param data - The JSON data to import
 * @returns Promise resolving to the new session ID
 */
export async function importSession(data: string): Promise<string> {
  return invoke<string>("import_session", { data });
}

// ============================================================
// Shell Operations
// ============================================================

/**
 * Run a user shell command.
 *
 * @param sessionId - The session identifier
 * @param command - The command to execute
 */
export async function runUserShellCommand(sessionId: string, command: string): Promise<void> {
  return submitOp(sessionId, { type: "run_user_shell_command", command });
}

// ============================================================
// Git Operations
// ============================================================

/**
 * Get the current git status for a session's working directory.
 *
 * @param sessionId - The session identifier
 * @returns Promise resolving to git status information
 */
export async function getGitStatus(sessionId: string): Promise<GitStatus> {
  return invoke<GitStatus>("get_git_status", { sessionId });
}

/**
 * List checkpoints for a session.
 *
 * @param sessionId - The session identifier
 * @param limit - Optional limit on number of checkpoints to return
 * @returns Promise resolving to an array of checkpoints
 */
export async function listCheckpoints(sessionId: string, limit?: number): Promise<Checkpoint[]> {
  return invoke<Checkpoint[]>("list_checkpoints", { sessionId, limit: limit ?? null });
}

/**
 * Restore a session to a specific checkpoint.
 *
 * @param sessionId - The session identifier
 * @param checkpointId - The checkpoint ID to restore to
 */
export async function restoreCheckpoint(sessionId: string, checkpointId: string): Promise<void> {
  return invoke<void>("restore_checkpoint", { sessionId, checkpointId });
}

/**
 * Create a new checkpoint with a custom message.
 *
 * @param sessionId - The session identifier
 * @param message - The checkpoint message
 * @returns Promise resolving to the created checkpoint
 */
export async function createCheckpoint(sessionId: string, message: string): Promise<Checkpoint> {
  return invoke<Checkpoint>("create_checkpoint", { sessionId, message });
}

/**
 * Stage files for commit.
 *
 * @param sessionId - The session identifier
 * @param files - Array of file paths to stage
 */
export async function stageFiles(sessionId: string, files: string[]): Promise<void> {
  return invoke<void>("stage_files", { sessionId, files });
}

/**
 * Unstage files from the staging area.
 *
 * @param sessionId - The session identifier
 * @param files - Array of file paths to unstage
 */
export async function unstageFiles(sessionId: string, files: string[]): Promise<void> {
  return invoke<void>("unstage_files", { sessionId, files });
}

/**
 * Create a git commit with the staged files.
 *
 * @param sessionId - The session identifier
 * @param message - The commit message
 * @returns Promise resolving to the commit hash
 */
export async function createCommit(sessionId: string, message: string): Promise<string> {
  return invoke<string>("create_commit", { sessionId, message });
}

// ============================================================
// Settings & Configuration Functions
// ============================================================

/**
 * Update session context with new configuration.
 *
 * @param sessionId - The session identifier
 * @param context - The context overrides to apply
 */
export async function updateSessionContext(
  sessionId: string,
  context: TurnContextOverride
): Promise<void> {
  return invoke<void>("update_session_context", { sessionId, context });
}

/**
 * List all available AI models.
 *
 * @returns Promise resolving to an array of available models
 */
export async function listAvailableModels(): Promise<ModelInfo[]> {
  return invoke<ModelInfo[]>("list_available_models", {});
}

/**
 * List all available agent profiles for a session.
 *
 * @param sessionId - The session identifier
 * @returns Promise resolving to an array of available agents
 */
export async function listAvailableAgents(sessionId: string): Promise<AgentInfo[]> {
  return invoke<AgentInfo[]>("list_available_agents", { sessionId });
}

// ============================================================
// Event Listeners
// ============================================================

/**
 * Listen for agent events on a specific session.
 *
 * @param sessionId - The session identifier to listen to
 * @param callback - Callback function invoked for each event
 * @returns Promise resolving to an unlisten function
 */
export function onAgentEvent(
  sessionId: string,
  callback: (event: Event) => void
): Promise<UnlistenFn> {
  return listen<Event>(`agent-event-${sessionId}`, (e) => callback(e.payload));
}

/**
 * Listen for all agent events (global listener).
 *
 * @param callback - Callback function invoked for each event
 * @returns Promise resolving to an unlisten function
 */
export function onAnyAgentEvent(callback: (event: Event) => void): Promise<UnlistenFn> {
  return listen<Event>("agent-event", (e) => callback(e.payload));
}

/**
 * Listen for specific event types.
 *
 * @param sessionId - The session identifier
 * @param eventType - The event type to filter for
 * @param callback - Callback function invoked for matching events
 * @returns Promise resolving to an unlisten function
 */
export function onEventType<T extends EventMsg["type"]>(
  sessionId: string,
  eventType: T,
  callback: (event: Extract<EventMsg, { type: T }>) => void
): Promise<UnlistenFn> {
  return listen<Event>(`agent-event-${sessionId}`, (e) => {
    if (e.payload.msg.type === eventType) {
      callback(e.payload.msg as Extract<EventMsg, { type: T }>);
    }
  });
}

// ============================================================
// Utility Functions
// ============================================================

/**
 * Check if the Tauri API is available (running in Tauri context).
 */
export function isTauriAvailable(): boolean {
  return typeof window !== "undefined" && "__TAURI__" in window;
}

/**
 * Get the current window's label (if running in Tauri).
 */
export async function getCurrentWindowLabel(): Promise<string | null> {
  if (!isTauriAvailable()) {
    return null;
  }
  try {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    return getCurrentWindow().label;
  } catch {
    return null;
  }
}

// ============================================================
// Type Guards for Events
// ============================================================

/**
 * Type guard for message delta events
 */
export function isAgentMessageDelta(
  msg: EventMsg
): msg is EventMsg & { type: "agent_message_delta" } {
  return msg.type === "agent_message_delta";
}

/**
 * Type guard for task complete events
 */
export function isTaskComplete(msg: EventMsg): msg is EventMsg & { type: "task_complete" } {
  return msg.type === "task_complete";
}

/**
 * Type guard for error events
 */
export function isErrorEvent(msg: EventMsg): msg is EventMsg & { type: "error" } {
  return msg.type === "error";
}

/**
 * Type guard for approval request events
 */
export function isApprovalRequest(
  msg: EventMsg
): msg is EventMsg & { type: "exec_approval_request" | "apply_patch_approval_request" } {
  return msg.type === "exec_approval_request" || msg.type === "apply_patch_approval_request";
}

/**
 * Type guard for tool execution events
 */
export function isToolExecutionEvent(msg: EventMsg): msg is EventMsg & {
  type: "exec_command_begin" | "exec_command_end" | "mcp_tool_call_begin" | "mcp_tool_call_end";
} {
  return (
    msg.type === "exec_command_begin" ||
    msg.type === "exec_command_end" ||
    msg.type === "mcp_tool_call_begin" ||
    msg.type === "mcp_tool_call_end"
  );
}

// ============================================================
// Plan Mode
// ============================================================

/**
 * Plan mode state enumeration.
 */
export type PlanModeState = "inactive" | "planning" | "awaiting_answer" | "plan_ready";

/**
 * A question asked during the planning phase.
 */
export interface PlanQuestion {
  /** Unique question identifier */
  id: string;
  /** The question text */
  question: string;
  /** Suggested answers */
  suggestions: string[];
  /** Whether an answer is required */
  required: boolean;
}

/**
 * Current state of the plan.
 */
export interface PlanState {
  /** Current plan mode state */
  state: PlanModeState;
  /** Plan summary text */
  summary: string | null;
  /** Pending questions */
  questions: PlanQuestion[];
  /** Number of questions answered */
  answered_count: number;
}

/**
 * Toggle plan mode on or off for a session.
 *
 * @param sessionId - The session identifier
 * @param enabled - Whether to enable plan mode
 * @returns Promise resolving to the new plan mode state
 */
export async function togglePlanMode(sessionId: string, enabled: boolean): Promise<PlanModeState> {
  return invoke<PlanModeState>("toggle_plan_mode", { sessionId, enabled });
}

/**
 * Get the current plan state for a session.
 *
 * @param sessionId - The session identifier
 * @returns Promise resolving to the current plan state
 */
export async function getPlanState(sessionId: string): Promise<PlanState> {
  return invoke<PlanState>("get_plan_state", { sessionId });
}

/**
 * Answer a plan question.
 *
 * @param sessionId - The session identifier
 * @param questionId - The question identifier
 * @param answer - The answer text
 */
export async function answerPlanQuestion(
  sessionId: string,
  questionId: string,
  answer: string
): Promise<void> {
  return invoke<void>("answer_plan_question", { sessionId, questionId, answer });
}

/**
 * Execute the current plan.
 *
 * @param sessionId - The session identifier
 */
export async function executePlan(sessionId: string): Promise<void> {
  return invoke<void>("execute_plan", { sessionId });
}

// ============================================================
// File Mentions
// ============================================================

/**
 * Information about a file in the project.
 */
export interface FileInfo {
  /** Full path to the file */
  path: string;
  /** File name */
  name: string;
  /** File extension (without dot), null for directories or extensionless files */
  extension: string | null;
  /** Whether this is a directory */
  is_dir: boolean;
}

/**
 * List project files for a session.
 *
 * @param sessionId - The session identifier
 * @param limit - Optional limit on number of files to return
 * @returns Promise resolving to an array of file info
 */
export async function listProjectFiles(sessionId: string, limit?: number): Promise<FileInfo[]> {
  return invoke<FileInfo[]>("list_project_files", { sessionId, limit: limit ?? null });
}

/**
 * Fuzzy search files in a project.
 *
 * @param sessionId - The session identifier
 * @param query - The search query
 * @param limit - Optional limit on number of results
 * @returns Promise resolving to an array of matching file info
 */
export async function fuzzySearchFiles(
  sessionId: string,
  query: string,
  limit?: number
): Promise<FileInfo[]> {
  return invoke<FileInfo[]>("fuzzy_search_files", { sessionId, query, limit: limit ?? null });
}

// ============================================================
// GitHub Types
// ============================================================

/**
 * Represents a GitHub repository.
 */
export interface GitHubRepo {
  id: number;
  name: string;
  full_name: string;
  description: string | null;
  default_branch: string;
  private: boolean;
  html_url: string;
}

/**
 * Represents a GitHub pull request.
 */
export interface GitHubPr {
  number: number;
  title: string;
  body: string | null;
  state: string;
  html_url: string;
  head_branch: string;
  base_branch: string;
  author: string;
  created_at: string;
  updated_at: string;
  draft: boolean;
  mergeable: boolean | null;
}

/**
 * Represents a GitHub issue.
 */
export interface GitHubIssue {
  number: number;
  title: string;
  body: string | null;
  state: string;
  html_url: string;
  author: string;
  labels: string[];
  created_at: string;
  updated_at: string;
}

/**
 * Represents a GitHub check run status.
 */
export interface GitHubCheck {
  name: string;
  status: string;
  conclusion: string | null;
  html_url: string | null;
}

// ============================================================
// GitHub Functions
// ============================================================

/**
 * List GitHub repositories for the authenticated user.
 *
 * @param limit - Optional limit on number of repositories
 * @returns Promise resolving to an array of repositories
 */
export async function listGitHubRepos(limit?: number): Promise<GitHubRepo[]> {
  return invoke<GitHubRepo[]>("list_github_repos", { limit });
}

/**
 * List pull requests for a repository.
 *
 * @param owner - Repository owner
 * @param repo - Repository name
 * @param state - Optional PR state filter (open, closed, all)
 * @returns Promise resolving to an array of pull requests
 */
export async function listGitHubPrs(
  owner: string,
  repo: string,
  state?: string
): Promise<GitHubPr[]> {
  return invoke<GitHubPr[]>("list_github_prs", { owner, repo, state });
}

/**
 * List issues for a repository.
 *
 * @param owner - Repository owner
 * @param repo - Repository name
 * @param state - Optional issue state filter (open, closed, all)
 * @returns Promise resolving to an array of issues
 */
export async function listGitHubIssues(
  owner: string,
  repo: string,
  state?: string
): Promise<GitHubIssue[]> {
  return invoke<GitHubIssue[]>("list_github_issues", { owner, repo, state });
}

// ============================================================
// Terminal
// ============================================================

/**
 * Result of a command execution.
 */
export interface CommandResult {
  /** Exit code (0 = success) */
  exit_code: number;
  /** Standard output */
  stdout: string;
  /** Standard error */
  stderr: string;
}

/**
 * Execute a shell command in the session's working directory.
 *
 * @param sessionId - The session identifier (for cwd)
 * @param command - The command to execute
 * @param args - Optional command arguments
 * @returns Promise resolving to the command result
 */
export async function executeCommand(
  sessionId: string,
  command: string,
  args?: string[]
): Promise<CommandResult> {
  return invoke<CommandResult>("execute_command", { sessionId, command, args });
}

/**
 * Execute a shell command with streaming output.
 *
 * Emits events for stdout/stderr as they arrive:
 * - `terminal-stdout-{sessionId}` for stdout lines
 * - `terminal-stderr-{sessionId}` for stderr lines
 *
 * @param sessionId - The session identifier (for cwd)
 * @param command - The command to execute
 * @param args - Optional command arguments
 * @returns Promise resolving to the exit code
 */
export async function executeCommandStreaming(
  sessionId: string,
  command: string,
  args?: string[]
): Promise<number> {
  return invoke<number>("execute_command_streaming", { sessionId, command, args });
}

/**
 * Get the default shell for the current platform.
 *
 * @returns Promise resolving to the shell path
 */
export async function getDefaultShell(): Promise<string> {
  return invoke<string>("get_default_shell", {});
}
