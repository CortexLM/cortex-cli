// Auto-generated TypeScript bindings for cortex-protocol
// Source: /root/cortex-app/crates/cli/cortex-protocol/src/protocol.rs

import type { UserInput } from "./user-input";
import type { TurnItem } from "./items";
import type { ResponseItem } from "./models";
import type { ApplyPatchApprovalRequestEvent, ElicitationRequestEvent } from "./approvals";

// ============================================================
// Core Types
// ============================================================

/** UUID-based conversation identifier */
export type ConversationId = string;

/** Unique identifier for sessions */
export type SessionId = string;

/** Reasoning effort level for models that support it */
export type ReasoningEffort = "low" | "medium" | "high";

/** How reasoning summaries should be delivered */
export type ReasoningSummary = "none" | "brief" | "detailed" | "auto";

// ============================================================
// Submission Queue (User -> Agent)
// ============================================================

/** Submission Queue Entry - requests from user to agent */
export interface Submission {
  /** Unique id for this Submission to correlate with Events */
  id: string;
  /** Payload operation */
  op: Op;
}

/** Submission operation types */
export type Op =
  | { type: "interrupt" }
  | { type: "user_input"; items: UserInput[] }
  | {
      type: "user_turn";
      items: UserInput[];
      cwd: string;
      approval_policy: AskForApproval;
      sandbox_policy: SandboxPolicy;
      model: string;
      effort?: ReasoningEffort | null;
      summary: ReasoningSummary;
      final_output_json_schema?: unknown | null;
    }
  | {
      type: "override_turn_context";
      cwd?: string | null;
      approval_policy?: AskForApproval | null;
      sandbox_policy?: SandboxPolicy | null;
      model?: string | null;
      effort?: ReasoningEffort | null;
      summary?: ReasoningSummary | null;
    }
  | { type: "exec_approval"; id: string; decision: ReviewDecision }
  | { type: "patch_approval"; id: string; decision: ReviewDecision }
  | {
      type: "resolve_elicitation";
      server_name: string;
      request_id: string;
      decision: ElicitationAction;
    }
  | { type: "add_to_history"; text: string }
  | { type: "get_history_entry_request"; offset: number; log_id: number }
  | { type: "list_mcp_tools" }
  | { type: "reload_mcp_servers" }
  | { type: "enable_mcp_server"; name: string }
  | { type: "disable_mcp_server"; name: string }
  | { type: "list_custom_prompts" }
  | { type: "compact" }
  | { type: "undo" }
  | { type: "redo" }
  | {
      type: "fork_session";
      fork_point_message_id?: string | null;
      message_index?: number | null;
    }
  | { type: "get_session_timeline" }
  | { type: "review"; review_request: ReviewRequest }
  | { type: "shutdown" }
  | { type: "switch_agent"; name: string }
  | { type: "run_user_shell_command"; command: string }
  | { type: "share" }
  | { type: "unshare" };

// ============================================================
// Event Queue (Agent -> User)
// ============================================================

/** Event Queue Entry - events from agent to UI */
export interface Event {
  /** Submission id this event correlates with */
  id: string;
  /** Event payload */
  msg: EventMsg;
}

/** Response events from the agent */
export type EventMsg =
  // Lifecycle
  | ({ type: "session_configured" } & SessionConfiguredEvent)
  | ({ type: "task_started" } & TaskStartedEvent)
  | ({ type: "task_complete" } & TaskCompleteEvent)
  | ({ type: "turn_aborted" } & TurnAbortedEvent)
  | { type: "shutdown_complete" }
  // Messages
  | ({ type: "agent_message" } & AgentMessageEvent)
  | ({ type: "agent_message_delta" } & AgentMessageDeltaEvent)
  | ({ type: "user_message" } & UserMessageEvent)
  // Reasoning
  | ({ type: "agent_reasoning" } & AgentReasoningEvent)
  | ({ type: "agent_reasoning_delta" } & AgentReasoningDeltaEvent)
  | ({ type: "agent_reasoning_raw_content" } & AgentReasoningRawContentEvent)
  | ({ type: "agent_reasoning_raw_content_delta" } & AgentReasoningRawContentDeltaEvent)
  | ({ type: "agent_reasoning_section_break" } & AgentReasoningSectionBreakEvent)
  // Execution
  | ({ type: "exec_command_begin" } & ExecCommandBeginEvent)
  | ({ type: "exec_command_output_delta" } & ExecCommandOutputDeltaEvent)
  | ({ type: "exec_command_end" } & ExecCommandEndEvent)
  // Approvals
  | ({ type: "exec_approval_request" } & ExecApprovalRequestEvent)
  | ({ type: "apply_patch_approval_request" } & ApplyPatchApprovalRequestEvent)
  | ({ type: "elicitation_request" } & ElicitationRequestEvent)
  // MCP
  | ({ type: "mcp_tool_call_begin" } & McpToolCallBeginEvent)
  | ({ type: "mcp_tool_call_end" } & McpToolCallEndEvent)
  | ({ type: "mcp_startup_update" } & McpStartupUpdateEvent)
  | ({ type: "mcp_startup_complete" } & McpStartupCompleteEvent)
  | ({ type: "mcp_list_tools_response" } & McpListToolsResponseEvent)
  // Patches
  | ({ type: "patch_apply_begin" } & PatchApplyBeginEvent)
  | ({ type: "patch_apply_end" } & PatchApplyEndEvent)
  // Tokens
  | ({ type: "token_count" } & TokenCountEvent)
  // Errors
  | ({ type: "error" } & ErrorEvent)
  | ({ type: "warning" } & WarningEvent)
  | ({ type: "stream_error" } & StreamErrorEvent)
  // History & Context
  | ({ type: "turn_diff" } & TurnDiffEvent)
  | ({ type: "get_history_entry_response" } & GetHistoryEntryResponseEvent)
  | ({ type: "list_custom_prompts_response" } & ListCustomPromptsResponseEvent)
  | ({ type: "background_event" } & BackgroundEventEvent)
  // Undo/Redo
  | ({ type: "undo_started" } & UndoStartedEvent)
  | ({ type: "undo_completed" } & UndoCompletedEvent)
  | ({ type: "redo_started" } & RedoStartedEvent)
  | ({ type: "redo_completed" } & RedoCompletedEvent)
  // Review
  | ({ type: "entered_review_mode" } & ReviewRequest)
  | ({ type: "exited_review_mode" } & ExitedReviewModeEvent)
  // Timeline & Forking
  | ({ type: "session_forked" } & SessionForkedEvent)
  | ({ type: "timeline_updated" } & TimelineUpdatedEvent)
  // Deprecation
  | ({ type: "deprecation_notice" } & DeprecationNoticeEvent)
  // Web Search
  | ({ type: "web_search_begin" } & WebSearchBeginEvent)
  | ({ type: "web_search_end" } & WebSearchEndEvent)
  // Image
  | ({ type: "view_image_tool_call" } & ViewImageToolCallEvent)
  // Plan
  | ({ type: "plan_update" } & PlanUpdateEvent)
  // Share
  | ({ type: "session_shared" } & SessionSharedEvent)
  | ({ type: "session_unshared" } & SessionUnsharedEvent)
  // Items (unified events)
  | ({ type: "item_started" } & ItemStartedEvent)
  | ({ type: "item_completed" } & ItemCompletedEvent)
  | ({ type: "agent_message_content_delta" } & AgentMessageContentDeltaEvent)
  | ({ type: "reasoning_content_delta" } & ReasoningContentDeltaEvent)
  | ({ type: "reasoning_raw_content_delta" } & ReasoningRawContentDeltaEvent)
  | ({ type: "raw_response_item" } & RawResponseItemEvent)
  // Message Parts (rich content)
  | ({ type: "message_with_parts_created" } & MessageWithPartsCreatedEvent)
  | ({ type: "message_with_parts_completed" } & MessageWithPartsCompletedEvent)
  | ({ type: "part_updated" } & PartUpdatedEvent)
  | ({ type: "part_removed" } & PartRemovedEvent)
  | ({ type: "part_delta" } & PartDeltaEvent)
  // Unknown catch-all
  | { type: "unknown" };

// ============================================================
// Policies
// ============================================================

/** Determines when user approval is requested for commands */
export type AskForApproval = "untrusted" | "on-failure" | "on-request" | "never";

/** Determines execution restrictions for shell commands */
export type SandboxPolicy =
  | { type: "danger-full-access" }
  | { type: "read-only" }
  | {
      type: "workspace-write";
      writable_roots: string[];
      network_access: boolean;
      exclude_tmpdir_env_var: boolean;
      exclude_slash_tmp: boolean;
    };

/** User's decision for an approval request */
export type ReviewDecision = "approved" | "approved_for_session" | "denied" | "abort";

/** Action for MCP elicitation */
export type ElicitationAction = "approve" | "deny";

// ============================================================
// Message Parts (Rich Message Content Types)
// ============================================================

/** Rich message part types supporting various content kinds */
export type MessagePart =
  | {
      type: "text";
      content: string;
      synthetic?: boolean | null;
      ignored?: boolean | null;
      metadata?: unknown | null;
    }
  | {
      type: "reasoning";
      content: string;
      signature?: string | null;
      metadata?: unknown | null;
    }
  | {
      type: "tool";
      call_id: string;
      name: string;
      input: unknown;
      state: ToolState;
      output?: string | null;
      error?: string | null;
      metadata?: unknown | null;
    }
  | {
      type: "file";
      path: string;
      mime_type: string;
      content?: string | null;
      url?: string | null;
      filename?: string | null;
      source?: FilePartSource | null;
    }
  | {
      type: "snapshot";
      snapshot_id: string;
      message: string;
    }
  | {
      type: "patch";
      file_path: string;
      diff: string;
      additions: number;
      deletions: number;
      hash?: string | null;
    }
  | {
      type: "agent";
      agent_id: string;
      agent_name: string;
      source?: TextRange | null;
    }
  | {
      type: "retry";
      attempt: number;
      reason: string;
      error?: MessagePartError | null;
    }
  | {
      type: "compaction";
      original_tokens: number;
      compacted_tokens: number;
      summary: string;
      auto: boolean;
    }
  | {
      type: "step_start";
      step_id: string;
      model: string;
      snapshot?: string | null;
    }
  | {
      type: "step_finish";
      step_id: string;
      tokens: TokenUsage;
      cost?: number | null;
      duration_ms: number;
      reason?: string | null;
      snapshot?: string | null;
    }
  | {
      type: "subtask";
      task_id: string;
      description: string;
      status: SubtaskStatus;
      agent?: string | null;
      prompt?: string | null;
      command?: string | null;
    };

/** Tool execution state */
export type ToolState =
  | { status: "pending"; raw?: string | null }
  | { status: "running"; title?: string | null; metadata?: unknown | null }
  | { status: "completed"; title: string; metadata: unknown; attachments?: FileAttachment[] | null }
  | { status: "error"; message: string; metadata?: unknown | null };

/** Subtask execution status */
export type SubtaskStatus = "pending" | "running" | "completed" | "failed" | "cancelled";

/** Timing information for message parts */
export interface PartTiming {
  /** When the part started (Unix timestamp in milliseconds) */
  start: number;
  /** When the part completed (Unix timestamp in milliseconds) */
  end?: number | null;
  /** When the part was compacted (Unix timestamp in milliseconds) */
  compacted?: number | null;
}

/** File attachment for tool results */
export interface FileAttachment {
  path: string;
  mime_type: string;
  url: string;
  filename?: string | null;
}

/** Source information for file parts */
export type FilePartSource =
  | { type: "file"; path: string; text: TextRange }
  | {
      type: "symbol";
      path: string;
      name: string;
      kind: number;
      range: LineRange;
      text: TextRange;
    };

/** Text range within content */
export interface TextRange {
  value: string;
  start: number;
  end: number;
}

/** Line range in a file */
export interface LineRange {
  start_line: number;
  start_character: number;
  end_line: number;
  end_character: number;
}

/** Error information for message parts */
export interface MessagePartError {
  message: string;
  status_code?: number | null;
  is_retryable: boolean;
  metadata?: Record<string, string> | null;
}

/** A message with its associated parts */
export interface MessageWithParts {
  /** Message ID */
  id: string;
  /** Session ID */
  session_id: ConversationId;
  /** Message role */
  role: MessageRole;
  /** Message parts */
  parts: IndexedPart[];
  /** Creation time (Unix timestamp in milliseconds) */
  created_at: number;
  /** Completion time (Unix timestamp in milliseconds) */
  completed_at?: number | null;
  /** Parent message ID (for assistant messages) */
  parent_id?: string | null;
  /** Model used (for assistant messages) */
  model_id?: string | null;
  /** Provider used (for assistant messages) */
  provider_id?: string | null;
  /** Agent name */
  agent?: string | null;
  /** Token usage */
  tokens?: TokenUsage | null;
  /** Cost in USD */
  cost?: number | null;
  /** Error if the message failed */
  error?: MessagePartError | null;
  /** Finish reason */
  finish_reason?: string | null;
}

/** Message role */
export type MessageRole = "user" | "assistant" | "system";

/** A message part with index and timing */
export interface IndexedPart {
  /** Part ID */
  id: string;
  /** Index within the message */
  index: number;
  /** The part content */
  part: MessagePart;
  /** Timing information */
  timing?: PartTiming | null;
}

// ============================================================
// Event Payloads
// ============================================================

export interface SessionConfiguredEvent {
  session_id: ConversationId;
  parent_session_id?: ConversationId | null;
  model: string;
  model_provider_id: string;
  approval_policy: AskForApproval;
  sandbox_policy: SandboxPolicy;
  cwd: string;
  reasoning_effort?: ReasoningEffort | null;
  history_log_id: number;
  history_entry_count: number;
  initial_messages?: EventMsg[] | null;
  rollout_path: string;
}

export interface TaskStartedEvent {
  model_context_window?: number | null;
}

export interface TaskCompleteEvent {
  last_agent_message?: string | null;
}

export interface TurnAbortedEvent {
  reason: TurnAbortReason;
}

export type TurnAbortReason = "interrupted" | "replaced" | "review_ended";

export interface ErrorEvent {
  message: string;
  fabric_error_info?: CortexErrorInfo | null;
}

export type CortexErrorInfo =
  | "context_window_exceeded"
  | "usage_limit_exceeded"
  | { http_connection_failed: { http_status_code?: number | null } }
  | { response_stream_connection_failed: { http_status_code?: number | null } }
  | "internal_server_error"
  | "unauthorized"
  | "bad_request"
  | "sandbox_error"
  | { response_stream_disconnected: { http_status_code?: number | null } }
  | { response_too_many_failed_attempts: { http_status_code?: number | null } }
  | "other";

export interface WarningEvent {
  message: string;
}

export interface StreamErrorEvent {
  message: string;
  fabric_error_info?: CortexErrorInfo | null;
}

export interface AgentMessageEvent {
  id?: string | null;
  parent_id?: string | null;
  message: string;
}

export interface AgentMessageDeltaEvent {
  delta: string;
}

export interface UserMessageEvent {
  id?: string | null;
  parent_id?: string | null;
  message: string;
  images?: string[] | null;
}

export interface AgentReasoningEvent {
  text: string;
}

export interface AgentReasoningDeltaEvent {
  delta: string;
}

export interface AgentReasoningRawContentEvent {
  text: string;
}

export interface AgentReasoningRawContentDeltaEvent {
  delta: string;
}

export interface AgentReasoningSectionBreakEvent {
  item_id: string;
  summary_index: number;
}

// Execution events
export type ExecCommandSource =
  | "agent"
  | "user_shell"
  | "unified_exec_startup"
  | "unified_exec_interaction";

export interface ExecCommandBeginEvent {
  call_id: string;
  turn_id: string;
  command: string[];
  cwd: string;
  parsed_cmd: ParsedCommand[];
  source: ExecCommandSource;
  interaction_input?: string | null;
  /** Tool name (e.g., "Read", "Edit", "Execute") */
  tool_name?: string | null;
  /** Tool arguments as JSON */
  tool_arguments?: unknown | null;
}

export interface ParsedCommand {
  program: string;
  args: string[];
}

export type ExecOutputStream = "stdout" | "stderr";

export interface ExecCommandOutputDeltaEvent {
  call_id: string;
  stream: ExecOutputStream;
  /** Base64-encoded chunk of output data */
  chunk: string;
}

export interface ExecCommandEndEvent {
  call_id: string;
  turn_id: string;
  command: string[];
  cwd: string;
  parsed_cmd: ParsedCommand[];
  source: ExecCommandSource;
  interaction_input?: string | null;
  stdout: string;
  stderr: string;
  aggregated_output: string;
  exit_code: number;
  /** Duration in milliseconds */
  duration_ms: number;
  formatted_output: string;
  /** Structured metadata from tool execution */
  metadata?: unknown | null;
}

// Approval request events
export interface ExecApprovalRequestEvent {
  call_id: string;
  turn_id: string;
  command: string[];
  cwd: string;
  sandbox_assessment?: SandboxCommandAssessment | null;
}

export interface SandboxCommandAssessment {
  risk_level: SandboxRiskLevel;
  explanation: string;
}

export type SandboxRiskLevel = "low" | "medium" | "high";

// MCP events
export interface McpInvocation {
  server: string;
  tool: string;
  arguments?: unknown | null;
}

export interface McpToolCallBeginEvent {
  call_id: string;
  invocation: McpInvocation;
}

export interface McpToolCallEndEvent {
  call_id: string;
  invocation: McpInvocation;
  /** Duration in milliseconds */
  duration_ms: number;
  result: McpToolResult | { error: string };
}

export interface McpToolResult {
  content: McpContent[];
  is_error?: boolean | null;
}

export type McpContent =
  | { type: "text"; text: string }
  | { type: "image"; data: string; mime_type: string }
  | { type: "resource"; uri: string; text?: string | null };

export interface McpStartupUpdateEvent {
  server: string;
  status: McpStartupStatus;
}

export type McpStartupStatus =
  | { state: "starting" }
  | { state: "ready" }
  | { state: "failed"; error: string }
  | { state: "cancelled" };

export interface McpStartupCompleteEvent {
  ready: string[];
  failed: McpStartupFailure[];
  cancelled: string[];
}

export interface McpStartupFailure {
  server: string;
  error: string;
}

export interface McpListToolsResponseEvent {
  tools: Record<string, McpToolDefinition>;
  resources: Record<string, McpResource[]>;
  resource_templates: Record<string, McpResourceTemplate[]>;
  auth_statuses: Record<string, McpAuthStatus>;
}

export interface McpToolDefinition {
  name: string;
  description?: string | null;
  input_schema: unknown;
}

export interface McpResource {
  uri: string;
  name: string;
  description?: string | null;
  mime_type?: string | null;
}

export interface McpResourceTemplate {
  uri_template: string;
  name: string;
  description?: string | null;
  mime_type?: string | null;
}

export type McpAuthStatus = "unsupported" | "not_logged_in" | "bearer_token" | "oauth";

// Patch events
export interface PatchApplyBeginEvent {
  call_id: string;
  turn_id: string;
  auto_approved: boolean;
  changes: Record<string, FileChange>;
}

export interface PatchApplyEndEvent {
  call_id: string;
  turn_id: string;
  stdout: string;
  stderr: string;
  success: boolean;
  changes: Record<string, FileChange>;
}

export type FileChange =
  | { type: "add"; content: string }
  | { type: "delete"; content: string }
  | { type: "update"; unified_diff: string; move_path?: string | null };

// Token events
export interface TokenUsage {
  input_tokens: number;
  cached_input_tokens: number;
  output_tokens: number;
  reasoning_output_tokens: number;
  total_tokens: number;
}

export interface TokenUsageInfo {
  total_token_usage: TokenUsage;
  last_token_usage: TokenUsage;
  model_context_window?: number | null;
  context_tokens: number;
}

export interface TokenCountEvent {
  info?: TokenUsageInfo | null;
  rate_limits?: RateLimitSnapshot | null;
}

export interface RateLimitSnapshot {
  primary?: RateLimitWindow | null;
  secondary?: RateLimitWindow | null;
  credits?: CreditsSnapshot | null;
}

export interface RateLimitWindow {
  used_percent: number;
  window_minutes?: number | null;
  resets_at?: number | null;
}

export interface CreditsSnapshot {
  has_credits: boolean;
  unlimited: boolean;
  balance?: string | null;
}

// History & Context events
export interface TurnDiffEvent {
  unified_diff: string;
}

export interface GetHistoryEntryResponseEvent {
  offset: number;
  log_id: number;
  entry?: HistoryEntry | null;
}

export interface HistoryEntry {
  text: string;
  timestamp: string;
}

export interface ListCustomPromptsResponseEvent {
  custom_prompts: CustomPrompt[];
}

export interface CustomPrompt {
  name: string;
  prompt: string;
  description?: string | null;
}

export interface BackgroundEventEvent {
  message: string;
}

// Undo events
export interface UndoStartedEvent {
  message?: string | null;
}

export interface UndoCompletedEvent {
  success: boolean;
  message?: string | null;
}

// Redo events
export interface RedoStartedEvent {
  message?: string | null;
}

export interface RedoCompletedEvent {
  success: boolean;
  message?: string | null;
}

// Review events
export interface ReviewRequest {
  prompt: string;
  user_facing_hint: string;
  append_to_original_thread: boolean;
}

export interface ExitedReviewModeEvent {
  review_output?: ReviewOutputEvent | null;
}

export interface ReviewOutputEvent {
  findings: ReviewFinding[];
  overall_correctness: string;
  overall_explanation: string;
  overall_confidence_score: number;
}

export interface ReviewFinding {
  title: string;
  body: string;
  confidence_score: number;
  priority: number;
  code_location: ReviewCodeLocation;
}

export interface ReviewCodeLocation {
  absolute_file_path: string;
  line_range: ReviewLineRange;
}

export interface ReviewLineRange {
  start: number;
  end: number;
}

// Timeline & Forking
export interface SessionForkedEvent {
  new_session_id: ConversationId;
  parent_session_id: ConversationId;
  fork_point_message_id?: string | null;
}

export interface TimelineUpdatedEvent {
  session_id: ConversationId;
  parent_session_id?: ConversationId | null;
  child_session_ids: ConversationId[];
}

// Deprecation
export interface DeprecationNoticeEvent {
  summary: string;
  details?: string | null;
}

// Web Search
export interface WebSearchBeginEvent {
  call_id: string;
}

export interface WebSearchEndEvent {
  call_id: string;
  query: string;
}

// Image
export interface ViewImageToolCallEvent {
  call_id: string;
  path: string;
}

// Plan
export interface PlanUpdateEvent {
  plan: PlanItem[];
}

export interface PlanItem {
  id: string;
  title: string;
  status: PlanItemStatus;
}

export type PlanItemStatus = "pending" | "in_progress" | "completed" | "failed";

// Share events
export interface SessionSharedEvent {
  url: string;
}

export interface SessionUnsharedEvent {
  success: boolean;
}

// Unified item events
export interface ItemStartedEvent {
  thread_id: ConversationId;
  turn_id: string;
  item: TurnItem;
}

export interface ItemCompletedEvent {
  thread_id: ConversationId;
  turn_id: string;
  item: TurnItem;
}

export interface AgentMessageContentDeltaEvent {
  thread_id: string;
  turn_id: string;
  item_id: string;
  delta: string;
}

export interface ReasoningContentDeltaEvent {
  thread_id: string;
  turn_id: string;
  item_id: string;
  delta: string;
  summary_index: number;
}

export interface ReasoningRawContentDeltaEvent {
  thread_id: string;
  turn_id: string;
  item_id: string;
  delta: string;
  content_index: number;
}

export interface RawResponseItemEvent {
  item: ResponseItem;
}

// Message Parts events

/** Event emitted when a new message with parts is created */
export interface MessageWithPartsCreatedEvent {
  /** Session ID */
  session_id: ConversationId;
  /** The new message */
  message: MessageWithParts;
}

/** Event emitted when a message with parts is completed */
export interface MessageWithPartsCompletedEvent {
  /** Session ID */
  session_id: ConversationId;
  /** Message ID */
  message_id: string;
  /** Token usage */
  tokens: TokenUsage;
  /** Cost in USD */
  cost?: number | null;
  /** Finish reason */
  finish_reason: string;
}

/** Event emitted when a message part is updated */
export interface PartUpdatedEvent {
  /** Session ID */
  session_id: ConversationId;
  /** Message ID */
  message_id: string;
  /** Part index */
  part_index: number;
  /** Part ID */
  part_id: string;
  /** The updated part */
  part: MessagePart;
  /** Timing information */
  timing?: PartTiming | null;
}

/** Event emitted when a message part is removed */
export interface PartRemovedEvent {
  /** Session ID */
  session_id: ConversationId;
  /** Message ID */
  message_id: string;
  /** Part index that was removed */
  part_index: number;
  /** Part ID that was removed */
  part_id: string;
}

/** Event emitted for streaming part content deltas */
export interface PartDeltaEvent {
  /** Session ID */
  session_id: ConversationId;
  /** Message ID */
  message_id: string;
  /** Part index */
  part_index: number;
  /** Part ID */
  part_id: string;
  /** The delta content */
  delta: PartDelta;
}

/** Delta content for streaming part updates */
export type PartDelta =
  | { type: "text"; content: string }
  | { type: "reasoning"; content: string }
  | { type: "tool_output"; output: string };
