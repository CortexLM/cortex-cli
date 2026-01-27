//! Core protocol types for Cortex session communication.
//!
//! Uses a SQ (Submission Queue) / EQ (Event Queue) pattern to asynchronously
//! communicate between user and agent.

#![allow(clippy::collapsible_if)]

use std::collections::HashMap;
use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use strum_macros::Display;

use chrono::{DateTime, Utc};

use crate::approvals::{ApplyPatchApprovalRequestEvent, ElicitationRequestEvent};
use crate::config_types::{ReasoningEffort, ReasoningSummary};
use crate::conversation_id::ConversationId;
use crate::items::TurnItem;
use crate::models::ResponseItem;
use crate::user_input::UserInput;

/// Open/close tags for special user-input blocks.
pub const USER_INSTRUCTIONS_OPEN_TAG: &str = "<user_instructions>";
pub const USER_INSTRUCTIONS_CLOSE_TAG: &str = "</user_instructions>";
pub const ENVIRONMENT_CONTEXT_OPEN_TAG: &str = "<environment_context>";
pub const ENVIRONMENT_CONTEXT_CLOSE_TAG: &str = "</environment_context>";
pub const USER_MESSAGE_BEGIN: &str = "## My request for Cortex:";

// ============================================================
// Submission Queue (User -> Agent)
// ============================================================

/// Submission Queue Entry - requests from user to agent.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct Submission {
    /// Unique id for this Submission to correlate with Events.
    pub id: String,
    /// Payload operation.
    pub op: Op,
}

/// Submission operation types.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Op {
    /// Abort current task.
    Interrupt,

    /// Input from the user.
    UserInput { items: Vec<UserInput> },

    /// Full turn with context for a conversation.
    UserTurn {
        items: Vec<UserInput>,
        cwd: PathBuf,
        approval_policy: AskForApproval,
        sandbox_policy: SandboxPolicy,
        model: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        effort: Option<ReasoningEffort>,
        summary: ReasoningSummary,
        final_output_json_schema: Option<serde_json::Value>,
    },

    /// Override parts of the persistent turn context.
    OverrideTurnContext {
        #[serde(skip_serializing_if = "Option::is_none")]
        cwd: Option<PathBuf>,
        #[serde(skip_serializing_if = "Option::is_none")]
        approval_policy: Option<AskForApproval>,
        #[serde(skip_serializing_if = "Option::is_none")]
        sandbox_policy: Option<SandboxPolicy>,
        #[serde(skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        effort: Option<Option<ReasoningEffort>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        summary: Option<ReasoningSummary>,
    },

    /// Approve a command execution.
    ExecApproval {
        id: String,
        decision: ReviewDecision,
    },

    /// Approve a code patch.
    PatchApproval {
        id: String,
        decision: ReviewDecision,
    },

    /// Resolve an MCP elicitation request.
    ResolveElicitation {
        server_name: String,
        request_id: String,
        decision: ElicitationAction,
    },

    /// Add entry to persistent history.
    AddToHistory { text: String },

    /// Request history entry.
    GetHistoryEntryRequest { offset: usize, log_id: u64 },

    /// List available MCP tools.
    ListMcpTools,

    /// Reload all MCP servers.
    ReloadMcpServers,

    /// Enable an MCP server.
    EnableMcpServer { name: String },

    /// Disable an MCP server.
    DisableMcpServer { name: String },

    /// List available custom prompts.
    ListCustomPrompts,

    /// Compact conversation context.
    Compact,

    /// Undo last turn.
    Undo,

    /// Redo last undone turn.
    Redo,

    /// Fork current session at a specific point.
    ForkSession {
        #[serde(skip_serializing_if = "Option::is_none")]
        fork_point_message_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        message_index: Option<usize>,
    },

    /// Request session timeline info.
    GetSessionTimeline,

    /// Request code review.
    Review { review_request: ReviewRequest },

    /// Shutdown the agent.
    Shutdown,

    /// Switch current agent profile.
    SwitchAgent { name: String },

    /// Execute a user shell command (!cmd).
    RunUserShellCommand { command: String },

    /// Share current session.
    Share,

    /// Unshare current session.
    Unshare,
}

// ============================================================
// Event Queue (Agent -> User)
// ============================================================

/// Event Queue Entry - events from agent to UI.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Event {
    /// Submission id this event correlates with.
    pub id: String,
    /// Event payload.
    pub msg: EventMsg,
}

/// Response events from the agent.
#[derive(Debug, Clone, Deserialize, Serialize, Display, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
#[non_exhaustive]
pub enum EventMsg {
    // Lifecycle
    // Note: Large variants are boxed to reduce enum size on stack
    SessionConfigured(Box<SessionConfiguredEvent>),
    TaskStarted(TaskStartedEvent),
    TaskComplete(TaskCompleteEvent),
    TurnAborted(TurnAbortedEvent),
    ShutdownComplete,

    // Messages
    AgentMessage(AgentMessageEvent),
    AgentMessageDelta(AgentMessageDeltaEvent),
    UserMessage(UserMessageEvent),

    // Reasoning
    AgentReasoning(AgentReasoningEvent),
    AgentReasoningDelta(AgentReasoningDeltaEvent),
    AgentReasoningRawContent(AgentReasoningRawContentEvent),
    AgentReasoningRawContentDelta(AgentReasoningRawContentDeltaEvent),
    AgentReasoningSectionBreak(AgentReasoningSectionBreakEvent),

    // Execution
    ExecCommandBegin(ExecCommandBeginEvent),
    ExecCommandOutputDelta(ExecCommandOutputDeltaEvent),
    ExecCommandEnd(Box<ExecCommandEndEvent>),

    // Approvals
    ExecApprovalRequest(ExecApprovalRequestEvent),
    ApplyPatchApprovalRequest(ApplyPatchApprovalRequestEvent),
    ElicitationRequest(ElicitationRequestEvent),

    // MCP
    McpToolCallBegin(McpToolCallBeginEvent),
    McpToolCallEnd(McpToolCallEndEvent),
    McpStartupUpdate(McpStartupUpdateEvent),
    McpStartupComplete(McpStartupCompleteEvent),
    McpListToolsResponse(Box<McpListToolsResponseEvent>),

    // Patches
    PatchApplyBegin(PatchApplyBeginEvent),
    PatchApplyEnd(PatchApplyEndEvent),

    // Tokens
    TokenCount(TokenCountEvent),

    // Errors
    Error(ErrorEvent),
    Warning(WarningEvent),
    StreamError(StreamErrorEvent),

    // History & Context
    TurnDiff(TurnDiffEvent),
    GetHistoryEntryResponse(GetHistoryEntryResponseEvent),
    ListCustomPromptsResponse(ListCustomPromptsResponseEvent),
    BackgroundEvent(BackgroundEventEvent),

    // Undo
    UndoStarted(UndoStartedEvent),
    UndoCompleted(UndoCompletedEvent),

    // Redo
    RedoStarted(RedoStartedEvent),
    RedoCompleted(RedoCompletedEvent),

    // Review
    EnteredReviewMode(ReviewRequest),
    ExitedReviewMode(ExitedReviewModeEvent),

    // Timeline & Forking
    SessionForked(SessionForkedEvent),
    TimelineUpdated(TimelineUpdatedEvent),

    // Deprecation
    DeprecationNotice(DeprecationNoticeEvent),

    // Web Search
    WebSearchBegin(WebSearchBeginEvent),
    WebSearchEnd(WebSearchEndEvent),

    // Image
    ViewImageToolCall(ViewImageToolCallEvent),

    // Plan
    PlanUpdate(PlanUpdateEvent),

    // Share
    SessionShared(SessionSharedEvent),
    SessionUnshared(SessionUnsharedEvent),

    // Items (new unified events)
    ItemStarted(ItemStartedEvent),
    ItemCompleted(ItemCompletedEvent),
    AgentMessageContentDelta(AgentMessageContentDeltaEvent),
    ReasoningContentDelta(ReasoningContentDeltaEvent),
    ReasoningRawContentDelta(ReasoningRawContentDeltaEvent),
    RawResponseItem(RawResponseItemEvent),

    // Message Parts (rich content)
    MessageWithPartsCreated(MessageWithPartsCreatedEvent),
    MessageWithPartsCompleted(MessageWithPartsCompletedEvent),
    PartUpdated(PartUpdatedEvent),
    PartRemoved(PartRemovedEvent),
    PartDelta(PartDeltaEvent),

    /// Catch-all for unknown event types during deserialization.
    /// This prevents deserialization failures when new event types are added.
    #[serde(other)]
    Unknown,
}

// ============================================================
// Policies
// ============================================================

/// Determines when user approval is requested for commands.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Display, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum AskForApproval {
    /// Only auto-approve known safe read-only commands.
    #[serde(rename = "untrusted")]
    #[strum(serialize = "untrusted")]
    UnlessTrusted,

    /// Auto-approve in sandbox, escalate on failure.
    OnFailure,

    /// Model decides when to ask (default).
    #[default]
    OnRequest,

    /// Never ask for approval.
    Never,
}

/// Determines execution restrictions for shell commands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Display, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum SandboxPolicy {
    /// No restrictions. Use with caution.
    #[serde(rename = "danger-full-access")]
    DangerFullAccess,

    /// Read-only access to filesystem.
    #[serde(rename = "read-only")]
    ReadOnly,

    /// Read access + write to workspace.
    #[serde(rename = "workspace-write")]
    WorkspaceWrite {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        writable_roots: Vec<PathBuf>,
        #[serde(default)]
        network_access: bool,
        #[serde(default)]
        exclude_tmpdir_env_var: bool,
        #[serde(default)]
        exclude_slash_tmp: bool,
    },
}

impl Default for SandboxPolicy {
    fn default() -> Self {
        Self::new_workspace_write_policy()
    }
}

/// A writable root path with optional read-only subpaths (e.g., .git directories).
#[derive(Debug, Clone, PartialEq, Eq, JsonSchema)]
pub struct WritableRoot {
    /// Absolute path to the writable root.
    pub root: PathBuf,
    /// Subpaths that should remain read-only (e.g., .git).
    pub read_only_subpaths: Vec<PathBuf>,
}

impl WritableRoot {
    /// Normalize a path by resolving `.` and `..` components without filesystem access.
    fn normalize_path(path: &std::path::Path) -> PathBuf {
        use std::path::Component;
        let mut normalized = PathBuf::new();

        for component in path.components() {
            match component {
                Component::ParentDir => {
                    if !normalized.pop() {
                        if !path.is_absolute() {
                            normalized.push("..");
                        }
                    }
                }
                Component::CurDir => {}
                _ => {
                    normalized.push(component);
                }
            }
        }

        normalized
    }

    /// Check if a path is writable under this root.
    ///
    /// This method:
    /// 1. Canonicalizes both paths to resolve symlinks and relative components
    /// 2. Validates the path is within the writable root
    /// 3. Checks against read-only subpaths
    pub fn is_path_writable(&self, path: &std::path::Path) -> bool {
        // Canonicalize the root path if it exists, otherwise normalize
        let canonical_root = if self.root.exists() {
            match self.root.canonicalize() {
                Ok(p) => p,
                Err(_) => Self::normalize_path(&self.root),
            }
        } else {
            Self::normalize_path(&self.root)
        };

        // Canonicalize the input path if it exists, otherwise normalize
        let canonical_path = if path.exists() {
            match path.canonicalize() {
                Ok(p) => p,
                Err(_) => Self::normalize_path(path),
            }
        } else {
            // For non-existent paths, try to canonicalize the parent
            if let Some(parent) = path.parent() {
                if parent.exists() {
                    match parent.canonicalize() {
                        Ok(canonical_parent) => {
                            if let Some(file_name) = path.file_name() {
                                canonical_parent.join(file_name)
                            } else {
                                Self::normalize_path(path)
                            }
                        }
                        Err(_) => Self::normalize_path(path),
                    }
                } else {
                    Self::normalize_path(path)
                }
            } else {
                Self::normalize_path(path)
            }
        };

        // Check if the canonical path starts with the canonical root
        if !canonical_path.starts_with(&canonical_root) {
            return false;
        }

        // Check if path is under any read-only subpath
        for subpath in &self.read_only_subpaths {
            let canonical_subpath = if subpath.exists() {
                match subpath.canonicalize() {
                    Ok(p) => p,
                    Err(_) => Self::normalize_path(subpath),
                }
            } else {
                Self::normalize_path(subpath)
            };

            if canonical_path.starts_with(&canonical_subpath) {
                return false;
            }
        }

        // Additional check: verify symlinks don't escape the root
        if path.exists() {
            if let Ok(metadata) = std::fs::symlink_metadata(path) {
                if metadata.file_type().is_symlink() {
                    if let Ok(target) = std::fs::read_link(path) {
                        let absolute_target = if target.is_absolute() {
                            target
                        } else {
                            path.parent().map(|p| p.join(&target)).unwrap_or(target)
                        };

                        let target_canonical = if absolute_target.exists() {
                            match absolute_target.canonicalize() {
                                Ok(p) => p,
                                Err(_) => Self::normalize_path(&absolute_target),
                            }
                        } else {
                            Self::normalize_path(&absolute_target)
                        };

                        // Symlink target must also be within root
                        if !target_canonical.starts_with(&canonical_root) {
                            return false;
                        }
                    }
                }
            }
        }

        true
    }
}

impl SandboxPolicy {
    pub fn new_read_only_policy() -> Self {
        Self::ReadOnly
    }

    pub fn new_workspace_write_policy() -> Self {
        Self::WorkspaceWrite {
            writable_roots: vec![],
            network_access: false,
            exclude_tmpdir_env_var: false,
            exclude_slash_tmp: false,
        }
    }

    pub fn has_full_disk_read_access(&self) -> bool {
        true
    }

    pub fn has_full_disk_write_access(&self) -> bool {
        matches!(self, Self::DangerFullAccess)
    }

    pub fn has_full_network_access(&self) -> bool {
        match self {
            Self::DangerFullAccess => true,
            Self::ReadOnly => false,
            Self::WorkspaceWrite { network_access, .. } => *network_access,
        }
    }

    /// Returns the list of writable roots including cwd, /tmp, and $TMPDIR by default.
    pub fn get_writable_roots_with_cwd(&self, cwd: &std::path::Path) -> Vec<WritableRoot> {
        match self {
            Self::DangerFullAccess => Vec::new(),
            Self::ReadOnly => Vec::new(),
            Self::WorkspaceWrite {
                writable_roots,
                exclude_tmpdir_env_var,
                exclude_slash_tmp,
                network_access: _,
            } => {
                let mut roots: Vec<PathBuf> = writable_roots.clone();
                let _ = exclude_slash_tmp; // Used in #[cfg(unix)] block below

                // Always include cwd
                roots.push(cwd.to_path_buf());

                // Include /tmp on Unix unless explicitly excluded
                #[cfg(unix)]
                if !exclude_slash_tmp {
                    let slash_tmp = PathBuf::from("/tmp");
                    if slash_tmp.is_dir() {
                        roots.push(slash_tmp);
                    }
                }

                // Include $TMPDIR unless explicitly excluded (important for macOS)
                if !exclude_tmpdir_env_var
                    && let Some(tmpdir) = std::env::var_os("TMPDIR")
                    && !tmpdir.is_empty()
                {
                    roots.push(PathBuf::from(tmpdir));
                }

                // Include common tool cache directories under $HOME
                // This allows npm, yarn, pip, cargo, etc. to work without permission errors
                if let Some(home) = std::env::var_os("HOME") {
                    let home_path = PathBuf::from(home);
                    // npm cache
                    let npm_cache = home_path.join(".npm");
                    if npm_cache.is_dir() {
                        roots.push(npm_cache);
                    }
                    // General cache directory (used by many tools)
                    let cache_dir = home_path.join(".cache");
                    if cache_dir.is_dir() {
                        roots.push(cache_dir);
                    }
                    // yarn cache
                    let yarn_cache = home_path.join(".yarn");
                    if yarn_cache.is_dir() {
                        roots.push(yarn_cache);
                    }
                    // pnpm cache
                    let pnpm_cache = home_path.join(".pnpm");
                    if pnpm_cache.is_dir() {
                        roots.push(pnpm_cache);
                    }
                    // pip cache
                    let pip_cache = home_path.join(".pip");
                    if pip_cache.is_dir() {
                        roots.push(pip_cache);
                    }
                    // local bin (for tools installed with --user)
                    let local_bin = home_path.join(".local");
                    if local_bin.is_dir() {
                        roots.push(local_bin);
                    }
                }

                // Convert to WritableRoot with .git protection
                roots
                    .into_iter()
                    .map(|root| {
                        let mut subpaths = Vec::new();
                        let top_level_git = root.join(".git");
                        if top_level_git.is_dir() {
                            subpaths.push(top_level_git);
                        }
                        WritableRoot {
                            root,
                            read_only_subpaths: subpaths,
                        }
                    })
                    .collect()
            }
        }
    }
}

/// User's decision for an approval request.
#[derive(
    Debug, Default, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Display, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ReviewDecision {
    /// Approved for execution.
    Approved,
    /// Approved for this and future identical requests.
    ApprovedForSession,
    /// Denied, agent should try something else.
    #[default]
    Denied,
    /// Denied, agent should stop until next user input.
    Abort,
}

/// Action for MCP elicitation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ElicitationAction {
    Approve,
    Deny,
}

// ============================================================
// Message Parts (Rich Message Content Types)
// ============================================================

/// Rich message part types supporting various content kinds.
/// Based on OpenCode's message part system for comprehensive message representation.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MessagePart {
    /// Plain text content.
    Text {
        content: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        synthetic: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        ignored: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        metadata: Option<serde_json::Value>,
    },

    /// Reasoning/thinking content from the model.
    Reasoning {
        content: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        signature: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        metadata: Option<serde_json::Value>,
    },

    /// Tool invocation and result.
    Tool {
        call_id: String,
        name: String,
        input: serde_json::Value,
        state: ToolState,
        #[serde(skip_serializing_if = "Option::is_none")]
        output: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        metadata: Option<serde_json::Value>,
    },

    /// File attachment or reference.
    File {
        path: PathBuf,
        mime_type: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        content: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        filename: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<FilePartSource>,
    },

    /// Git snapshot reference.
    Snapshot {
        snapshot_id: String,
        message: String,
    },

    /// Code patch/diff.
    Patch {
        file_path: PathBuf,
        diff: String,
        additions: u32,
        deletions: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        hash: Option<String>,
    },

    /// Agent switch indicator.
    Agent {
        agent_id: String,
        agent_name: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<TextRange>,
    },

    /// Retry attempt information.
    Retry {
        attempt: u32,
        reason: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<MessagePartError>,
    },

    /// Context compaction marker.
    Compaction {
        original_tokens: u64,
        compacted_tokens: u64,
        summary: String,
        #[serde(default)]
        auto: bool,
    },

    /// Step start marker for multi-step operations.
    StepStart {
        step_id: String,
        model: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        snapshot: Option<String>,
    },

    /// Step completion with metrics.
    StepFinish {
        step_id: String,
        tokens: TokenUsage,
        #[serde(skip_serializing_if = "Option::is_none")]
        cost: Option<f64>,
        duration_ms: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        snapshot: Option<String>,
    },

    /// Subtask delegation.
    Subtask {
        task_id: String,
        description: String,
        status: SubtaskStatus,
        #[serde(skip_serializing_if = "Option::is_none")]
        agent: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        prompt: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        command: Option<String>,
    },
}

/// Tool execution state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, JsonSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ToolState {
    /// Tool call parsed but not yet executed.
    Pending {
        #[serde(skip_serializing_if = "Option::is_none")]
        raw: Option<String>,
    },

    /// Tool is currently executing.
    Running {
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        metadata: Option<serde_json::Value>,
    },

    /// Tool completed successfully.
    Completed {
        title: String,
        metadata: serde_json::Value,
        #[serde(skip_serializing_if = "Option::is_none")]
        attachments: Option<Vec<FileAttachment>>,
    },

    /// Tool execution failed.
    Error {
        message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        metadata: Option<serde_json::Value>,
    },
}

/// Subtask execution status.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SubtaskStatus {
    /// Not yet started.
    Pending,
    /// Currently executing.
    Running,
    /// Successfully completed.
    Completed,
    /// Execution failed.
    Failed,
    /// Cancelled by user or system.
    Cancelled,
}

/// Timing information for message parts.
/// Uses Unix timestamps (milliseconds since epoch) for portability.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PartTiming {
    /// When the part started (Unix timestamp in milliseconds).
    pub start: i64,
    /// When the part completed (Unix timestamp in milliseconds).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<i64>,
    /// When the part was compacted (Unix timestamp in milliseconds).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compacted: Option<i64>,
}

impl PartTiming {
    /// Create a new timing starting now.
    pub fn now() -> Self {
        Self {
            start: Utc::now().timestamp_millis(),
            end: None,
            compacted: None,
        }
    }

    /// Create from explicit start time.
    pub fn from_start(start: DateTime<Utc>) -> Self {
        Self {
            start: start.timestamp_millis(),
            end: None,
            compacted: None,
        }
    }

    /// Create a completed timing.
    pub fn completed(start: DateTime<Utc>, end: DateTime<Utc>) -> Self {
        Self {
            start: start.timestamp_millis(),
            end: Some(end.timestamp_millis()),
            compacted: None,
        }
    }

    /// Mark as completed now.
    pub fn complete(&mut self) {
        self.end = Some(Utc::now().timestamp_millis());
    }

    /// Mark as compacted now.
    pub fn compact(&mut self) {
        self.compacted = Some(Utc::now().timestamp_millis());
    }

    /// Duration in milliseconds.
    ///
    /// Returns `None` if `end` is not set, or if timestamps are corrupted
    /// (e.g., `end < start` or arithmetic overflow).
    pub fn duration_ms(&self) -> Option<u64> {
        self.end.and_then(|end| {
            end.checked_sub(self.start)
                .and_then(|d| if d >= 0 { Some(d as u64) } else { None })
        })
    }

    /// Get start time as DateTime.
    pub fn start_time(&self) -> Option<DateTime<Utc>> {
        DateTime::from_timestamp_millis(self.start)
    }

    /// Get end time as DateTime.
    pub fn end_time(&self) -> Option<DateTime<Utc>> {
        self.end.and_then(DateTime::from_timestamp_millis)
    }

    /// Get compacted time as DateTime.
    pub fn compacted_time(&self) -> Option<DateTime<Utc>> {
        self.compacted.and_then(DateTime::from_timestamp_millis)
    }
}

/// File attachment for tool results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FileAttachment {
    pub path: PathBuf,
    pub mime_type: String,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
}

/// Source information for file parts.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FilePartSource {
    /// Direct file reference.
    File { path: String, text: TextRange },
    /// Symbol reference (function, class, etc.).
    Symbol {
        path: String,
        name: String,
        kind: i32,
        range: LineRange,
        text: TextRange,
    },
}

/// Text range within content.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TextRange {
    pub value: String,
    pub start: i64,
    pub end: i64,
}

/// Line range in a file.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LineRange {
    pub start_line: u32,
    pub start_character: u32,
    pub end_line: u32,
    pub end_character: u32,
}

/// Error information for message parts.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MessagePartError {
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_code: Option<u16>,
    #[serde(default)]
    pub is_retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
}

/// A message with its associated parts.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MessageWithParts {
    /// Message ID.
    pub id: String,
    /// Session ID.
    pub session_id: ConversationId,
    /// Message role.
    pub role: MessageRole,
    /// Message parts.
    pub parts: Vec<IndexedPart>,
    /// Creation time (Unix timestamp in milliseconds).
    pub created_at: i64,
    /// Completion time (Unix timestamp in milliseconds).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    /// Parent message ID (for assistant messages).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    /// Model used (for assistant messages).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    /// Provider used (for assistant messages).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_id: Option<String>,
    /// Agent name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// Token usage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens: Option<TokenUsage>,
    /// Cost in USD.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<f64>,
    /// Error if the message failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<MessagePartError>,
    /// Finish reason.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
}

/// Message role.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum MessageRole {
    User,
    Assistant,
    System,
}

/// A message part with index and timing.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct IndexedPart {
    /// Part ID.
    pub id: String,
    /// Index within the message.
    pub index: usize,
    /// The part content.
    pub part: MessagePart,
    /// Timing information.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timing: Option<PartTiming>,
}

impl IndexedPart {
    /// Create a new indexed part.
    pub fn new(id: String, index: usize, part: MessagePart) -> Self {
        Self {
            id,
            index,
            part,
            timing: Some(PartTiming::now()),
        }
    }

    /// Create a new indexed part with custom timing.
    pub fn with_timing(id: String, index: usize, part: MessagePart, timing: PartTiming) -> Self {
        Self {
            id,
            index,
            part,
            timing: Some(timing),
        }
    }
}

impl MessageWithParts {
    /// Create a new user message.
    pub fn user(id: String, session_id: ConversationId) -> Self {
        Self {
            id,
            session_id,
            role: MessageRole::User,
            parts: Vec::new(),
            created_at: Utc::now().timestamp_millis(),
            completed_at: None,
            parent_id: None,
            model_id: None,
            provider_id: None,
            agent: None,
            tokens: None,
            cost: None,
            error: None,
            finish_reason: None,
        }
    }

    /// Create a new assistant message.
    pub fn assistant(
        id: String,
        session_id: ConversationId,
        parent_id: String,
        model_id: String,
        provider_id: String,
    ) -> Self {
        Self {
            id,
            session_id,
            role: MessageRole::Assistant,
            parts: Vec::new(),
            created_at: Utc::now().timestamp_millis(),
            completed_at: None,
            parent_id: Some(parent_id),
            model_id: Some(model_id),
            provider_id: Some(provider_id),
            agent: None,
            tokens: None,
            cost: None,
            error: None,
            finish_reason: None,
        }
    }

    /// Add a part to the message.
    pub fn add_part(&mut self, id: String, part: MessagePart) {
        let index = self.parts.len();
        self.parts.push(IndexedPart::new(id, index, part));
    }

    /// Add a text part.
    pub fn add_text(&mut self, id: String, content: String) {
        self.add_part(
            id,
            MessagePart::Text {
                content,
                synthetic: None,
                ignored: None,
                metadata: None,
            },
        );
    }

    /// Add a reasoning part.
    pub fn add_reasoning(&mut self, id: String, content: String) {
        self.add_part(
            id,
            MessagePart::Reasoning {
                content,
                signature: None,
                metadata: None,
            },
        );
    }

    /// Add a tool call part.
    pub fn add_tool_call(
        &mut self,
        id: String,
        call_id: String,
        name: String,
        input: serde_json::Value,
    ) {
        self.add_part(
            id,
            MessagePart::Tool {
                call_id,
                name,
                input,
                state: ToolState::Pending { raw: None },
                output: None,
                error: None,
                metadata: None,
            },
        );
    }

    /// Get a part by index.
    pub fn get_part(&self, index: usize) -> Option<&IndexedPart> {
        self.parts.get(index)
    }

    /// Get a mutable part by index.
    pub fn get_part_mut(&mut self, index: usize) -> Option<&mut IndexedPart> {
        self.parts.get_mut(index)
    }

    /// Find a part by ID.
    pub fn find_part(&self, id: &str) -> Option<&IndexedPart> {
        self.parts.iter().find(|p| p.id == id)
    }

    /// Find a mutable part by ID.
    pub fn find_part_mut(&mut self, id: &str) -> Option<&mut IndexedPart> {
        self.parts.iter_mut().find(|p| p.id == id)
    }

    /// Update a tool state by call ID.
    pub fn update_tool_state(&mut self, call_id: &str, new_state: ToolState) -> bool {
        for part in &mut self.parts {
            if let MessagePart::Tool {
                call_id: cid,
                state,
                ..
            } = &mut part.part
            {
                if cid == call_id {
                    *state = new_state;
                    return true;
                }
            }
        }
        false
    }

    /// Complete a tool call.
    pub fn complete_tool(
        &mut self,
        call_id: &str,
        output: String,
        title: String,
        metadata: serde_json::Value,
    ) -> bool {
        for part in &mut self.parts {
            if let MessagePart::Tool {
                call_id: cid,
                state,
                output: out,
                ..
            } = &mut part.part
            {
                if cid == call_id {
                    *state = ToolState::Completed {
                        title,
                        metadata,
                        attachments: None,
                    };
                    *out = Some(output);
                    if let Some(timing) = &mut part.timing {
                        timing.complete();
                    }
                    return true;
                }
            }
        }
        false
    }

    /// Mark tool call as error.
    pub fn error_tool(&mut self, call_id: &str, error_msg: String) -> bool {
        for part in &mut self.parts {
            if let MessagePart::Tool {
                call_id: cid,
                state,
                error,
                ..
            } = &mut part.part
            {
                if cid == call_id {
                    *state = ToolState::Error {
                        message: error_msg.clone(),
                        metadata: None,
                    };
                    *error = Some(error_msg);
                    if let Some(timing) = &mut part.timing {
                        timing.complete();
                    }
                    return true;
                }
            }
        }
        false
    }

    /// Complete the message.
    pub fn complete(&mut self, tokens: TokenUsage, cost: Option<f64>, finish_reason: String) {
        self.completed_at = Some(Utc::now().timestamp_millis());
        self.tokens = Some(tokens);
        self.cost = cost;
        self.finish_reason = Some(finish_reason);
    }

    /// Get all text content concatenated.
    pub fn get_text_content(&self) -> String {
        self.parts
            .iter()
            .filter_map(|p| match &p.part {
                MessagePart::Text {
                    content, ignored, ..
                } if !ignored.unwrap_or(false) => Some(content.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("")
    }

    /// Check if this message has any tool calls.
    pub fn has_tool_calls(&self) -> bool {
        self.parts
            .iter()
            .any(|p| matches!(p.part, MessagePart::Tool { .. }))
    }

    /// Get all tool parts.
    pub fn get_tool_parts(&self) -> Vec<&IndexedPart> {
        self.parts
            .iter()
            .filter(|p| matches!(p.part, MessagePart::Tool { .. }))
            .collect()
    }
}

// ============================================================
// Event Payloads
// ============================================================

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct SessionConfiguredEvent {
    pub session_id: ConversationId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_session_id: Option<ConversationId>,
    pub model: String,
    pub model_provider_id: String,
    pub approval_policy: AskForApproval,
    pub sandbox_policy: SandboxPolicy,
    pub cwd: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<ReasoningEffort>,
    pub history_log_id: u64,
    pub history_entry_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initial_messages: Option<Vec<EventMsg>>,
    pub rollout_path: PathBuf,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct TaskStartedEvent {
    pub model_context_window: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct TaskCompleteEvent {
    pub last_agent_message: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct TurnAbortedEvent {
    pub reason: TurnAbortReason,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TurnAbortReason {
    Interrupted,
    Replaced,
    ReviewEnded,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ErrorEvent {
    pub message: String,
    #[serde(default)]
    pub cortex_error_info: Option<CortexErrorInfo>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CortexErrorInfo {
    ContextWindowExceeded,
    UsageLimitExceeded,
    HttpConnectionFailed { http_status_code: Option<u16> },
    ResponseStreamConnectionFailed { http_status_code: Option<u16> },
    InternalServerError,
    Unauthorized,
    BadRequest,
    SandboxError,
    ResponseStreamDisconnected { http_status_code: Option<u16> },
    ResponseTooManyFailedAttempts { http_status_code: Option<u16> },
    Other,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct WarningEvent {
    pub message: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct StreamErrorEvent {
    pub message: String,
    #[serde(default)]
    pub cortex_error_info: Option<CortexErrorInfo>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct AgentMessageEvent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub message: String,
    /// Reason for message completion (e.g., "stop", "length" for truncation)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct AgentMessageDeltaEvent {
    pub delta: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct UserMessageEvent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub images: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct AgentReasoningEvent {
    pub text: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct AgentReasoningDeltaEvent {
    pub delta: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct AgentReasoningRawContentEvent {
    pub text: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct AgentReasoningRawContentDeltaEvent {
    pub delta: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct AgentReasoningSectionBreakEvent {
    #[serde(default)]
    pub item_id: String,
    #[serde(default)]
    pub summary_index: i64,
}

// Execution events
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum ExecCommandSource {
    #[default]
    Agent,
    UserShell,
    UnifiedExecStartup,
    UnifiedExecInteraction,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ExecCommandBeginEvent {
    pub call_id: String,
    pub turn_id: String,
    pub command: Vec<String>,
    pub cwd: PathBuf,
    pub parsed_cmd: Vec<ParsedCommand>,
    #[serde(default)]
    pub source: ExecCommandSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction_input: Option<String>,
    /// Tool name (e.g., "Read", "Edit", "Execute")
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
    /// Tool arguments as JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_arguments: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ParsedCommand {
    pub program: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExecOutputStream {
    Stdout,
    Stderr,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ExecCommandOutputDeltaEvent {
    pub call_id: String,
    pub stream: ExecOutputStream,
    /// Base64-encoded chunk of output data.
    pub chunk: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ExecCommandEndEvent {
    pub call_id: String,
    pub turn_id: String,
    pub command: Vec<String>,
    pub cwd: PathBuf,
    pub parsed_cmd: Vec<ParsedCommand>,
    #[serde(default)]
    pub source: ExecCommandSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction_input: Option<String>,
    pub stdout: String,
    pub stderr: String,
    #[serde(default)]
    pub aggregated_output: String,
    pub exit_code: i32,
    /// Duration in milliseconds.
    pub duration_ms: u64,
    pub formatted_output: String,
    /// Structured metadata from tool execution (file info, entries, etc.)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
}

// Approval request events
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ExecApprovalRequestEvent {
    pub call_id: String,
    pub turn_id: String,
    pub command: Vec<String>,
    pub cwd: PathBuf,
    #[serde(default)]
    pub sandbox_assessment: Option<SandboxCommandAssessment>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct SandboxCommandAssessment {
    pub risk_level: SandboxRiskLevel,
    pub explanation: String,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SandboxRiskLevel {
    Low,
    Medium,
    High,
}

// MCP events
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema, PartialEq)]
pub struct McpInvocation {
    pub server: String,
    pub tool: String,
    pub arguments: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema, PartialEq)]
pub struct McpToolCallBeginEvent {
    pub call_id: String,
    pub invocation: McpInvocation,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema, PartialEq)]
pub struct McpToolCallEndEvent {
    pub call_id: String,
    pub invocation: McpInvocation,
    /// Duration in milliseconds.
    pub duration_ms: u64,
    pub result: Result<McpToolResult, String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema, PartialEq)]
pub struct McpToolResult {
    pub content: Vec<McpContent>,
    #[serde(default)]
    pub is_error: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum McpContent {
    Text { text: String },
    Image { data: String, mime_type: String },
    Resource { uri: String, text: Option<String> },
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct McpStartupUpdateEvent {
    pub server: String,
    pub status: McpStartupStatus,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case", tag = "state")]
pub enum McpStartupStatus {
    Starting,
    Ready,
    Failed { error: String },
    Cancelled,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema, Default)]
pub struct McpStartupCompleteEvent {
    pub ready: Vec<String>,
    pub failed: Vec<McpStartupFailure>,
    pub cancelled: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct McpStartupFailure {
    pub server: String,
    pub error: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct McpListToolsResponseEvent {
    pub tools: HashMap<String, McpToolDefinition>,
    pub resources: HashMap<String, Vec<McpResource>>,
    pub resource_templates: HashMap<String, Vec<McpResourceTemplate>>,
    pub auth_statuses: HashMap<String, McpAuthStatus>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct McpToolDefinition {
    pub name: String,
    pub description: Option<String>,
    pub input_schema: serde_json::Value,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct McpResource {
    pub uri: String,
    pub name: String,
    pub description: Option<String>,
    pub mime_type: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct McpResourceTemplate {
    pub uri_template: String,
    pub name: String,
    pub description: Option<String>,
    pub mime_type: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum McpAuthStatus {
    Unsupported,
    NotLoggedIn,
    BearerToken,
    OAuth,
}

// Patch events
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct PatchApplyBeginEvent {
    pub call_id: String,
    #[serde(default)]
    pub turn_id: String,
    pub auto_approved: bool,
    pub changes: HashMap<PathBuf, FileChange>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct PatchApplyEndEvent {
    pub call_id: String,
    #[serde(default)]
    pub turn_id: String,
    pub stdout: String,
    pub stderr: String,
    pub success: bool,
    #[serde(default)]
    pub changes: HashMap<PathBuf, FileChange>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FileChange {
    Add {
        content: String,
    },
    Delete {
        content: String,
    },
    Update {
        unified_diff: String,
        move_path: Option<PathBuf>,
    },
}

// Token events
#[derive(Debug, Clone, Deserialize, Serialize, Default, JsonSchema)]
pub struct TokenUsage {
    pub input_tokens: i64,
    pub cached_input_tokens: i64,
    pub output_tokens: i64,
    pub reasoning_output_tokens: i64,
    pub total_tokens: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct TokenUsageInfo {
    pub total_token_usage: TokenUsage,
    pub last_token_usage: TokenUsage,
    pub model_context_window: Option<i64>,
    #[serde(default)]
    pub context_tokens: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct TokenCountEvent {
    pub info: Option<TokenUsageInfo>,
    pub rate_limits: Option<RateLimitSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
pub struct RateLimitSnapshot {
    pub primary: Option<RateLimitWindow>,
    pub secondary: Option<RateLimitWindow>,
    pub credits: Option<CreditsSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
pub struct RateLimitWindow {
    pub used_percent: f64,
    pub window_minutes: Option<i64>,
    pub resets_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
pub struct CreditsSnapshot {
    pub has_credits: bool,
    pub unlimited: bool,
    pub balance: Option<String>,
}

// History & Context events
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct TurnDiffEvent {
    pub unified_diff: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct GetHistoryEntryResponseEvent {
    pub offset: usize,
    pub log_id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<HistoryEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct HistoryEntry {
    pub text: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ListCustomPromptsResponseEvent {
    pub custom_prompts: Vec<CustomPrompt>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct CustomPrompt {
    pub name: String,
    pub prompt: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct BackgroundEventEvent {
    pub message: String,
}

// Undo events
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct UndoStartedEvent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct UndoCompletedEvent {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

// Redo events
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct RedoStartedEvent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct RedoCompletedEvent {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

// Review events
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, JsonSchema)]
pub struct ReviewRequest {
    pub prompt: String,
    pub user_facing_hint: String,
    #[serde(default)]
    pub append_to_original_thread: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ExitedReviewModeEvent {
    pub review_output: Option<ReviewOutputEvent>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, JsonSchema, Default)]
pub struct ReviewOutputEvent {
    pub findings: Vec<ReviewFinding>,
    pub overall_correctness: String,
    pub overall_explanation: String,
    pub overall_confidence_score: f32,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, JsonSchema)]
pub struct ReviewFinding {
    pub title: String,
    pub body: String,
    pub confidence_score: f32,
    pub priority: i32,
    pub code_location: ReviewCodeLocation,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, JsonSchema)]
pub struct ReviewCodeLocation {
    pub absolute_file_path: PathBuf,
    pub line_range: ReviewLineRange,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, JsonSchema)]
pub struct ReviewLineRange {
    pub start: u32,
    pub end: u32,
}

// Timeline & Forking
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct SessionForkedEvent {
    pub new_session_id: ConversationId,
    pub parent_session_id: ConversationId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fork_point_message_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct TimelineUpdatedEvent {
    pub session_id: ConversationId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_session_id: Option<ConversationId>,
    pub child_session_ids: Vec<ConversationId>,
}

// Deprecation
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct DeprecationNoticeEvent {
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
}

// Web Search
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct WebSearchBeginEvent {
    pub call_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct WebSearchEndEvent {
    pub call_id: String,
    pub query: String,
}

// Image
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ViewImageToolCallEvent {
    pub call_id: String,
    pub path: PathBuf,
}

// Plan
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct PlanUpdateEvent {
    pub plan: Vec<PlanItem>,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct PlanItem {
    pub id: String,
    pub title: String,
    pub status: PlanItemStatus,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlanItemStatus {
    Pending,
    InProgress,
    Completed,
    Failed,
}

// Share events
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct SessionSharedEvent {
    pub url: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct SessionUnsharedEvent {
    pub success: bool,
}

// Unified item events
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ItemStartedEvent {
    pub thread_id: ConversationId,
    pub turn_id: String,
    pub item: TurnItem,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ItemCompletedEvent {
    pub thread_id: ConversationId,
    pub turn_id: String,
    pub item: TurnItem,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct AgentMessageContentDeltaEvent {
    pub thread_id: String,
    pub turn_id: String,
    pub item_id: String,
    pub delta: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ReasoningContentDeltaEvent {
    pub thread_id: String,
    pub turn_id: String,
    pub item_id: String,
    pub delta: String,
    #[serde(default)]
    pub summary_index: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ReasoningRawContentDeltaEvent {
    pub thread_id: String,
    pub turn_id: String,
    pub item_id: String,
    pub delta: String,
    #[serde(default)]
    pub content_index: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct RawResponseItemEvent {
    pub item: ResponseItem,
}

// Message Parts events

/// Event emitted when a new message with parts is created.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct MessageWithPartsCreatedEvent {
    /// Session ID.
    pub session_id: ConversationId,
    /// The new message.
    pub message: MessageWithParts,
}

/// Event emitted when a message with parts is completed.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct MessageWithPartsCompletedEvent {
    /// Session ID.
    pub session_id: ConversationId,
    /// Message ID.
    pub message_id: String,
    /// Token usage.
    pub tokens: TokenUsage,
    /// Cost in USD.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<f64>,
    /// Finish reason.
    pub finish_reason: String,
}

/// Event emitted when a message part is updated.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct PartUpdatedEvent {
    /// Session ID.
    pub session_id: ConversationId,
    /// Message ID.
    pub message_id: String,
    /// Part index.
    pub part_index: usize,
    /// Part ID.
    pub part_id: String,
    /// The updated part.
    pub part: MessagePart,
    /// Timing information.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timing: Option<PartTiming>,
}

/// Event emitted when a message part is removed.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct PartRemovedEvent {
    /// Session ID.
    pub session_id: ConversationId,
    /// Message ID.
    pub message_id: String,
    /// Part index that was removed.
    pub part_index: usize,
    /// Part ID that was removed.
    pub part_id: String,
}

/// Event emitted for streaming part content deltas.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct PartDeltaEvent {
    /// Session ID.
    pub session_id: ConversationId,
    /// Message ID.
    pub message_id: String,
    /// Part index.
    pub part_index: usize,
    /// Part ID.
    pub part_id: String,
    /// The delta content.
    pub delta: PartDelta,
}

/// Delta content for streaming part updates.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PartDelta {
    /// Text content delta.
    Text { content: String },
    /// Reasoning content delta.
    Reasoning { content: String },
    /// Tool output delta.
    ToolOutput { output: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_serialize_sandbox_policy() {
        let policy = SandboxPolicy::WorkspaceWrite {
            writable_roots: vec![PathBuf::from("/tmp/test")],
            network_access: true,
            exclude_tmpdir_env_var: false,
            exclude_slash_tmp: false,
        };

        let json = serde_json::to_string(&policy).expect("serialize");
        assert!(json.contains("workspace-write"));
        assert!(json.contains("/tmp/test"));
    }

    #[test]
    fn test_serialize_event() {
        let event = Event {
            id: "1".to_string(),
            msg: EventMsg::TaskComplete(TaskCompleteEvent {
                last_agent_message: Some("Done!".to_string()),
            }),
        };

        let json = serde_json::to_string(&event).expect("serialize");
        assert!(json.contains("task_complete"));
        assert!(json.contains("Done!"));
    }

    #[test]
    fn test_message_part_text() {
        let part = MessagePart::Text {
            content: "Hello, world!".to_string(),
            synthetic: None,
            ignored: None,
            metadata: None,
        };

        let json = serde_json::to_string(&part).expect("serialize");
        assert!(json.contains("\"type\":\"text\""));
        assert!(json.contains("Hello, world!"));

        let deserialized: MessagePart = serde_json::from_str(&json).expect("deserialize");
        match deserialized {
            MessagePart::Text { content, .. } => {
                assert_eq!(content, "Hello, world!");
            }
            _ => panic!("Expected Text part"),
        }
    }

    #[test]
    fn test_message_part_tool() {
        let part = MessagePart::Tool {
            call_id: "call_123".to_string(),
            name: "read_file".to_string(),
            input: serde_json::json!({"path": "/tmp/test.txt"}),
            state: ToolState::Pending { raw: None },
            output: None,
            error: None,
            metadata: None,
        };

        let json = serde_json::to_string(&part).expect("serialize");
        assert!(json.contains("\"type\":\"tool\""));
        assert!(json.contains("call_123"));
        assert!(json.contains("read_file"));
        assert!(json.contains("pending"));
    }

    #[test]
    fn test_tool_state_transitions() {
        // Test Pending state
        let pending = ToolState::Pending {
            raw: Some("raw args".to_string()),
        };
        let json = serde_json::to_string(&pending).expect("serialize");
        assert!(json.contains("pending"));

        // Test Running state
        let running = ToolState::Running {
            title: Some("Reading file...".to_string()),
            metadata: None,
        };
        let json = serde_json::to_string(&running).expect("serialize");
        assert!(json.contains("running"));

        // Test Completed state
        let completed = ToolState::Completed {
            title: "Read file".to_string(),
            metadata: serde_json::json!({"bytes": 100}),
            attachments: None,
        };
        let json = serde_json::to_string(&completed).expect("serialize");
        assert!(json.contains("completed"));

        // Test Error state
        let error = ToolState::Error {
            message: "File not found".to_string(),
            metadata: None,
        };
        let json = serde_json::to_string(&error).expect("serialize");
        assert!(json.contains("error"));
        assert!(json.contains("File not found"));
    }

    #[test]
    fn test_message_part_reasoning() {
        let part = MessagePart::Reasoning {
            content: "Let me think about this...".to_string(),
            signature: Some("sig_123".to_string()),
            metadata: None,
        };

        let json = serde_json::to_string(&part).expect("serialize");
        assert!(json.contains("\"type\":\"reasoning\""));
        assert!(json.contains("think about"));
    }

    #[test]
    fn test_message_part_subtask() {
        let part = MessagePart::Subtask {
            task_id: "task_1".to_string(),
            description: "Analyze codebase".to_string(),
            status: SubtaskStatus::Running,
            agent: Some("code-review".to_string()),
            prompt: None,
            command: None,
        };

        let json = serde_json::to_string(&part).expect("serialize");
        assert!(json.contains("\"type\":\"subtask\""));
        assert!(json.contains("running"));
        assert!(json.contains("Analyze codebase"));
    }

    #[test]
    fn test_message_with_parts() {
        let session_id = ConversationId::new();
        let mut message = MessageWithParts::user("msg_1".to_string(), session_id);

        // Add a text part
        message.add_text("part_1".to_string(), "Hello!".to_string());

        // Add a tool call
        message.add_tool_call(
            "part_2".to_string(),
            "call_123".to_string(),
            "read_file".to_string(),
            serde_json::json!({"path": "/tmp/test"}),
        );

        assert_eq!(message.parts.len(), 2);
        assert!(message.has_tool_calls());

        let text = message.get_text_content();
        assert_eq!(text, "Hello!");
    }

    #[test]
    fn test_part_timing() {
        let mut timing = PartTiming::now();
        assert!(timing.end.is_none());
        assert!(timing.compacted.is_none());

        // Complete the timing
        timing.complete();
        assert!(timing.end.is_some());

        // Check duration is reasonable
        let duration = timing.duration_ms();
        assert!(duration.is_some());
        assert!(duration.unwrap() < 1000); // Less than 1 second
    }

    #[test]
    fn test_part_updated_event() {
        let session_id = ConversationId::new();
        let event = PartUpdatedEvent {
            session_id,
            message_id: "msg_1".to_string(),
            part_index: 0,
            part_id: "part_1".to_string(),
            part: MessagePart::Text {
                content: "Updated content".to_string(),
                synthetic: None,
                ignored: None,
                metadata: None,
            },
            timing: Some(PartTiming::now()),
        };

        let json = serde_json::to_string(&event).expect("serialize");
        assert!(json.contains("msg_1"));
        assert!(json.contains("Updated content"));
    }

    #[test]
    fn test_part_delta_event() {
        let session_id = ConversationId::new();
        let event = PartDeltaEvent {
            session_id,
            message_id: "msg_1".to_string(),
            part_index: 0,
            part_id: "part_1".to_string(),
            delta: PartDelta::Text {
                content: "Hello ".to_string(),
            },
        };

        let json = serde_json::to_string(&event).expect("serialize");
        assert!(json.contains("\"type\":\"text\""));
        assert!(json.contains("Hello "));
    }

    #[test]
    fn test_message_complete_tool() {
        let session_id = ConversationId::new();
        let mut message = MessageWithParts::assistant(
            "msg_1".to_string(),
            session_id,
            "parent_1".to_string(),
            "gpt-4".to_string(),
            "openai".to_string(),
        );

        // Add a tool call
        message.add_tool_call(
            "part_1".to_string(),
            "call_123".to_string(),
            "read_file".to_string(),
            serde_json::json!({"path": "/tmp/test"}),
        );

        // Complete the tool
        let completed = message.complete_tool(
            "call_123",
            "File contents".to_string(),
            "Read /tmp/test".to_string(),
            serde_json::json!({"bytes": 13}),
        );
        assert!(completed);

        // Verify state changed
        let tool_parts = message.get_tool_parts();
        assert_eq!(tool_parts.len(), 1);
        if let MessagePart::Tool { state, output, .. } = &tool_parts[0].part {
            assert!(matches!(state, ToolState::Completed { .. }));
            assert_eq!(output.as_deref(), Some("File contents"));
        }
    }
}
