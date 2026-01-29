//! Plugin hook system for intercepting and modifying Cortex behavior.
//!
//! Hooks allow plugins to:
//! - Intercept tool execution (before/after)
//! - Process chat messages (before/after AI response)
//! - Override permission requests
//! - React to session events
//! - Intercept file operations (create/edit/delete)
//! - Intercept command execution
//! - Intercept user input
//! - Modify AI prompts (prompt injection)
//! - Handle errors and diagnostics
//! - React to configuration changes
//! - Intercept clipboard operations
//! - React to focus/blur events
//! - Custom context providers
//!
//! # Hook Priority
//! Hooks are executed in priority order (lowest value first).
//! A hook can:
//! - Continue: Allow the operation and next hooks to run
//! - Skip: Skip remaining hooks but allow the operation
//! - Abort: Cancel the operation entirely
//! - Replace: Replace the result with custom data
//! - Modify: Modify the input/output in place

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::Result;
use crate::manifest::HookType;

/// Hook priority - lower values run first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct HookPriority(pub i32);

impl Default for HookPriority {
    fn default() -> Self {
        Self(100)
    }
}

impl HookPriority {
    /// Highest priority (runs first)
    pub const HIGHEST: Self = Self(0);
    /// High priority
    pub const HIGH: Self = Self(25);
    /// Normal priority
    pub const NORMAL: Self = Self(100);
    /// Low priority
    pub const LOW: Self = Self(175);
    /// Lowest priority (runs last)
    pub const LOWEST: Self = Self(255);
}

/// Hook execution result.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum HookResult {
    /// Continue with normal execution
    #[default]
    Continue,
    /// Skip further hooks and continue
    Skip,
    /// Abort the operation
    Abort { reason: String },
    /// Replace the operation result
    Replace { result: serde_json::Value },
}

// ============================================================================
// Tool Execute Before Hook
// ============================================================================

/// Input for tool.execute.before hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecuteBeforeInput {
    /// Tool name
    pub tool: String,
    /// Session ID
    pub session_id: String,
    /// Call ID
    pub call_id: String,
    /// Tool arguments
    pub args: serde_json::Value,
}

/// Output for tool.execute.before hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecuteBeforeOutput {
    /// Modified tool arguments
    pub args: serde_json::Value,
    /// Hook result
    pub result: HookResult,
}

impl ToolExecuteBeforeOutput {
    /// Create a new output with the original args.
    pub fn new(args: serde_json::Value) -> Self {
        Self {
            args,
            result: HookResult::Continue,
        }
    }
}

/// Handler for tool.execute.before hook.
#[async_trait]
pub trait ToolExecuteBeforeHook: Send + Sync {
    /// Get the priority of this hook.
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Get the tool pattern this hook applies to (None = all tools).
    fn pattern(&self) -> Option<&str> {
        None
    }

    /// Execute the hook.
    async fn execute(
        &self,
        input: &ToolExecuteBeforeInput,
        output: &mut ToolExecuteBeforeOutput,
    ) -> Result<()>;
}

// ============================================================================
// Tool Execute After Hook
// ============================================================================

/// Input for tool.execute.after hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecuteAfterInput {
    /// Tool name
    pub tool: String,
    /// Session ID
    pub session_id: String,
    /// Call ID
    pub call_id: String,
    /// Whether the tool execution succeeded
    pub success: bool,
    /// Execution duration in milliseconds
    pub duration_ms: u64,
}

/// Output for tool.execute.after hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecuteAfterOutput {
    /// Tool output title
    pub title: Option<String>,
    /// Tool output content
    pub output: String,
    /// Additional metadata
    pub metadata: HashMap<String, serde_json::Value>,
    /// Hook result
    pub result: HookResult,
}

impl ToolExecuteAfterOutput {
    /// Create a new output with the tool output.
    pub fn new(output: String) -> Self {
        Self {
            title: None,
            output,
            metadata: HashMap::new(),
            result: HookResult::Continue,
        }
    }
}

/// Handler for tool.execute.after hook.
#[async_trait]
pub trait ToolExecuteAfterHook: Send + Sync {
    /// Get the priority of this hook.
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Get the tool pattern this hook applies to (None = all tools).
    fn pattern(&self) -> Option<&str> {
        None
    }

    /// Execute the hook.
    async fn execute(
        &self,
        input: &ToolExecuteAfterInput,
        output: &mut ToolExecuteAfterOutput,
    ) -> Result<()>;
}

// ============================================================================
// Chat Message Hook
// ============================================================================

/// Input for chat.message hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessageInput {
    /// Session ID
    pub session_id: String,
    /// Message ID
    pub message_id: Option<String>,
    /// Message role (user, assistant, system)
    pub role: String,
    /// Agent name
    pub agent: Option<String>,
    /// Model name
    pub model: Option<String>,
}

/// Output for chat.message hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessageOutput {
    /// Message content
    pub content: String,
    /// Message parts (for multipart messages)
    pub parts: Vec<MessagePart>,
    /// Hook result
    pub result: HookResult,
}

impl ChatMessageOutput {
    /// Create a new output with the message content.
    pub fn new(content: String) -> Self {
        Self {
            content,
            parts: Vec::new(),
            result: HookResult::Continue,
        }
    }
}

/// Message part for multipart messages.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MessagePart {
    /// Text content
    Text { content: String },
    /// Image content
    Image { url: String, alt: Option<String> },
    /// Tool call
    ToolCall {
        tool: String,
        args: serde_json::Value,
    },
}

/// Handler for chat.message hook.
#[async_trait]
pub trait ChatMessageHook: Send + Sync {
    /// Get the priority of this hook.
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Execute the hook.
    async fn execute(&self, input: &ChatMessageInput, output: &mut ChatMessageOutput)
    -> Result<()>;
}

// ============================================================================
// Permission Ask Hook
// ============================================================================

/// Input for permission.ask hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionAskInput {
    /// Session ID
    pub session_id: String,
    /// Permission type
    pub permission: String,
    /// Resource being accessed
    pub resource: String,
    /// Reason for the permission request
    pub reason: Option<String>,
}

/// Output for permission.ask hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionAskOutput {
    /// Permission decision
    pub decision: PermissionDecision,
    /// Reason for the decision
    pub reason: Option<String>,
}

impl PermissionAskOutput {
    /// Create a new output that defers to the user.
    pub fn ask() -> Self {
        Self {
            decision: PermissionDecision::Ask,
            reason: None,
        }
    }
}

/// Permission decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PermissionDecision {
    /// Ask the user
    Ask,
    /// Automatically allow
    Allow,
    /// Automatically deny
    Deny,
}

/// Handler for permission.ask hook.
#[async_trait]
pub trait PermissionAskHook: Send + Sync {
    /// Get the priority of this hook.
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Execute the hook.
    async fn execute(
        &self,
        input: &PermissionAskInput,
        output: &mut PermissionAskOutput,
    ) -> Result<()>;
}

// ============================================================================
// Prompt Injection Hook (NEW - VSCode-like feature)
// ============================================================================

/// Input for prompt.inject hook - allows modifying prompts before AI processing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptInjectInput {
    /// Session ID
    pub session_id: String,
    /// Current agent
    pub agent: Option<String>,
    /// Current model
    pub model: Option<String>,
    /// User's original message
    pub user_message: String,
    /// Conversation history length
    pub history_length: usize,
    /// Current working directory
    pub cwd: Option<PathBuf>,
}

/// Output for prompt.inject hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptInjectOutput {
    /// System prompt to prepend
    pub system_prepend: Option<String>,
    /// System prompt to append
    pub system_append: Option<String>,
    /// Context to inject before user message
    pub context_prepend: Option<String>,
    /// Context to inject after user message
    pub context_append: Option<String>,
    /// Modified user message
    pub user_message: String,
    /// Extra context documents
    pub context_documents: Vec<ContextDocument>,
    /// Hook result
    pub result: HookResult,
}

impl PromptInjectOutput {
    /// Create a new output with the original user message.
    pub fn new(user_message: String) -> Self {
        Self {
            system_prepend: None,
            system_append: None,
            context_prepend: None,
            context_append: None,
            user_message,
            context_documents: Vec::new(),
            result: HookResult::Continue,
        }
    }

    /// Add a context document.
    pub fn add_context(&mut self, doc: ContextDocument) {
        self.context_documents.push(doc);
    }
}

/// Context document for prompt injection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextDocument {
    /// Document title
    pub title: String,
    /// Document content
    pub content: String,
    /// Source (file path, URL, etc.)
    pub source: Option<String>,
    /// Document type (code, docs, data, etc.)
    pub doc_type: ContextDocumentType,
    /// Priority (higher = more important)
    pub priority: i32,
}

/// Context document types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextDocumentType {
    /// Source code
    Code,
    /// Documentation
    Documentation,
    /// Data (JSON, CSV, etc.)
    Data,
    /// Configuration
    Config,
    /// Reference material
    Reference,
    /// Custom type
    Custom,
}

/// Handler for prompt.inject hook.
#[async_trait]
pub trait PromptInjectHook: Send + Sync {
    /// Get the priority of this hook.
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Execute the hook.
    async fn execute(
        &self,
        input: &PromptInjectInput,
        output: &mut PromptInjectOutput,
    ) -> Result<()>;
}

// ============================================================================
// AI Response Hook (NEW)
// ============================================================================

/// Input for ai.response.before hook - before AI starts generating.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiResponseBeforeInput {
    /// Session ID
    pub session_id: String,
    /// Request ID
    pub request_id: String,
    /// Model being used
    pub model: String,
    /// Temperature setting
    pub temperature: Option<f32>,
    /// Max tokens
    pub max_tokens: Option<u32>,
    /// Whether streaming is enabled
    pub streaming: bool,
}

/// Output for ai.response.before hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiResponseBeforeOutput {
    /// Modified model (can switch models)
    pub model: String,
    /// Modified temperature
    pub temperature: Option<f32>,
    /// Modified max tokens
    pub max_tokens: Option<u32>,
    /// Additional parameters to pass to the model
    pub extra_params: HashMap<String, serde_json::Value>,
    /// Hook result
    pub result: HookResult,
}

impl AiResponseBeforeOutput {
    /// Create a new output with the original settings.
    pub fn new(model: String, temperature: Option<f32>, max_tokens: Option<u32>) -> Self {
        Self {
            model,
            temperature,
            max_tokens,
            extra_params: HashMap::new(),
            result: HookResult::Continue,
        }
    }
}

/// Handler for ai.response.before hook.
#[async_trait]
pub trait AiResponseBeforeHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    async fn execute(
        &self,
        input: &AiResponseBeforeInput,
        output: &mut AiResponseBeforeOutput,
    ) -> Result<()>;
}

/// Input for ai.response.stream hook - called for each streaming chunk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiResponseStreamInput {
    /// Session ID
    pub session_id: String,
    /// Request ID
    pub request_id: String,
    /// Chunk index
    pub chunk_index: usize,
    /// Whether this is the final chunk
    pub is_final: bool,
}

/// Output for ai.response.stream hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiResponseStreamOutput {
    /// Chunk content
    pub content: String,
    /// Hook result
    pub result: HookResult,
}

impl AiResponseStreamOutput {
    pub fn new(content: String) -> Self {
        Self {
            content,
            result: HookResult::Continue,
        }
    }
}

/// Handler for ai.response.stream hook.
#[async_trait]
pub trait AiResponseStreamHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    async fn execute(
        &self,
        input: &AiResponseStreamInput,
        output: &mut AiResponseStreamOutput,
    ) -> Result<()>;
}

/// Input for ai.response.after hook - after AI finishes generating.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiResponseAfterInput {
    /// Session ID
    pub session_id: String,
    /// Request ID
    pub request_id: String,
    /// Model used
    pub model: String,
    /// Token usage
    pub usage: Option<TokenUsage>,
    /// Duration in milliseconds
    pub duration_ms: u64,
    /// Whether the response was successful
    pub success: bool,
}

/// Token usage statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenUsage {
    /// Prompt tokens
    pub prompt_tokens: u32,
    /// Completion tokens
    pub completion_tokens: u32,
    /// Total tokens
    pub total_tokens: u32,
    /// Cached tokens (if any)
    pub cached_tokens: Option<u32>,
}

/// Output for ai.response.after hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiResponseAfterOutput {
    /// Response content
    pub content: String,
    /// Whether to save to history
    pub save_to_history: bool,
    /// Additional metadata
    pub metadata: HashMap<String, serde_json::Value>,
    /// Hook result
    pub result: HookResult,
}

impl AiResponseAfterOutput {
    pub fn new(content: String) -> Self {
        Self {
            content,
            save_to_history: true,
            metadata: HashMap::new(),
            result: HookResult::Continue,
        }
    }
}

/// Handler for ai.response.after hook.
#[async_trait]
pub trait AiResponseAfterHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    async fn execute(
        &self,
        input: &AiResponseAfterInput,
        output: &mut AiResponseAfterOutput,
    ) -> Result<()>;
}

// ============================================================================
// File Operation Hooks (NEW)
// ============================================================================

/// File operation types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileOperation {
    Create,
    Read,
    Write,
    Delete,
    Rename,
    Move,
    Copy,
}

/// Input for file.operation.before hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileOperationBeforeInput {
    /// Session ID
    pub session_id: String,
    /// Operation type
    pub operation: FileOperation,
    /// Source path
    pub path: PathBuf,
    /// Destination path (for rename/move/copy)
    pub dest_path: Option<PathBuf>,
    /// Tool that initiated the operation
    pub tool: Option<String>,
}

/// Output for file.operation.before hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileOperationBeforeOutput {
    /// Modified path
    pub path: PathBuf,
    /// Modified destination path
    pub dest_path: Option<PathBuf>,
    /// Whether to allow the operation
    pub allow: bool,
    /// Reason for denial (if any)
    pub deny_reason: Option<String>,
    /// Hook result
    pub result: HookResult,
}

impl FileOperationBeforeOutput {
    pub fn new(path: PathBuf, dest_path: Option<PathBuf>) -> Self {
        Self {
            path,
            dest_path,
            allow: true,
            deny_reason: None,
            result: HookResult::Continue,
        }
    }

    /// Deny the operation with a reason.
    pub fn deny(&mut self, reason: impl Into<String>) {
        self.allow = false;
        self.deny_reason = Some(reason.into());
        self.result = HookResult::Abort {
            reason: self.deny_reason.clone().unwrap_or_default(),
        };
    }
}

/// Handler for file.operation.before hook.
#[async_trait]
pub trait FileOperationBeforeHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Get the file patterns this hook applies to (None = all files).
    fn patterns(&self) -> Option<Vec<String>> {
        None
    }

    /// Get the operations this hook applies to (None = all operations).
    fn operations(&self) -> Option<Vec<FileOperation>> {
        None
    }

    async fn execute(
        &self,
        input: &FileOperationBeforeInput,
        output: &mut FileOperationBeforeOutput,
    ) -> Result<()>;
}

/// Input for file.operation.after hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileOperationAfterInput {
    /// Session ID
    pub session_id: String,
    /// Operation type
    pub operation: FileOperation,
    /// Path
    pub path: PathBuf,
    /// Destination path (for rename/move/copy)
    pub dest_path: Option<PathBuf>,
    /// Whether the operation succeeded
    pub success: bool,
    /// Error message if failed
    pub error: Option<String>,
}

/// Output for file.operation.after hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileOperationAfterOutput {
    /// Additional actions to perform
    pub post_actions: Vec<FilePostAction>,
    /// Hook result
    pub result: HookResult,
}

impl FileOperationAfterOutput {
    pub fn new() -> Self {
        Self {
            post_actions: Vec::new(),
            result: HookResult::Continue,
        }
    }
}

impl Default for FileOperationAfterOutput {
    fn default() -> Self {
        Self::new()
    }
}

/// Post-operation actions.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FilePostAction {
    /// Refresh file in editor
    RefreshFile { path: PathBuf },
    /// Run linter
    RunLinter { path: PathBuf },
    /// Run formatter
    RunFormatter { path: PathBuf },
    /// Show notification
    Notify { message: String },
    /// Custom action
    Custom {
        action: String,
        data: serde_json::Value,
    },
}

/// Handler for file.operation.after hook.
#[async_trait]
pub trait FileOperationAfterHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    async fn execute(
        &self,
        input: &FileOperationAfterInput,
        output: &mut FileOperationAfterOutput,
    ) -> Result<()>;
}

// ============================================================================
// Command Execution Hooks (NEW)
// ============================================================================

/// Input for command.execute.before hook - before slash command execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandExecuteBeforeInput {
    /// Session ID
    pub session_id: String,
    /// Command name (without /)
    pub command: String,
    /// Command arguments
    pub args: Vec<String>,
    /// Raw input
    pub raw_input: String,
}

/// Output for command.execute.before hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandExecuteBeforeOutput {
    /// Modified command name
    pub command: String,
    /// Modified arguments
    pub args: Vec<String>,
    /// Whether to allow execution
    pub allow: bool,
    /// Alternative output (skip execution and show this instead)
    pub alternative_output: Option<String>,
    /// Hook result
    pub result: HookResult,
}

impl CommandExecuteBeforeOutput {
    pub fn new(command: String, args: Vec<String>) -> Self {
        Self {
            command,
            args,
            allow: true,
            alternative_output: None,
            result: HookResult::Continue,
        }
    }

    /// Replace the command output.
    pub fn replace_output(&mut self, output: impl Into<String>) {
        self.allow = false;
        self.alternative_output = Some(output.into());
        self.result = HookResult::Replace {
            result: serde_json::json!({ "output": self.alternative_output }),
        };
    }
}

/// Handler for command.execute.before hook.
#[async_trait]
pub trait CommandExecuteBeforeHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Get command patterns this hook applies to (None = all commands).
    fn patterns(&self) -> Option<Vec<String>> {
        None
    }

    async fn execute(
        &self,
        input: &CommandExecuteBeforeInput,
        output: &mut CommandExecuteBeforeOutput,
    ) -> Result<()>;
}

/// Input for command.execute.after hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandExecuteAfterInput {
    /// Session ID
    pub session_id: String,
    /// Command name
    pub command: String,
    /// Command arguments
    pub args: Vec<String>,
    /// Whether execution succeeded
    pub success: bool,
    /// Duration in milliseconds
    pub duration_ms: u64,
}

/// Output for command.execute.after hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandExecuteAfterOutput {
    /// Command output
    pub output: String,
    /// Additional messages to show
    pub messages: Vec<String>,
    /// Hook result
    pub result: HookResult,
}

impl CommandExecuteAfterOutput {
    pub fn new(output: String) -> Self {
        Self {
            output,
            messages: Vec::new(),
            result: HookResult::Continue,
        }
    }
}

/// Handler for command.execute.after hook.
#[async_trait]
pub trait CommandExecuteAfterHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    async fn execute(
        &self,
        input: &CommandExecuteAfterInput,
        output: &mut CommandExecuteAfterOutput,
    ) -> Result<()>;
}

// ============================================================================
// User Input Hook (NEW)
// ============================================================================

/// Input for input.intercept hook - intercepts user input before processing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputInterceptInput {
    /// Session ID
    pub session_id: String,
    /// Raw input text
    pub text: String,
    /// Whether it's a command (starts with /)
    pub is_command: bool,
    /// Cursor position
    pub cursor_position: usize,
}

/// Output for input.intercept hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputInterceptOutput {
    /// Modified input text
    pub text: String,
    /// Whether to process the input
    pub process: bool,
    /// Alternative action to take
    pub action: Option<InputAction>,
    /// Autocomplete suggestions
    pub suggestions: Vec<InputSuggestion>,
    /// Hook result
    pub result: HookResult,
}

impl InputInterceptOutput {
    pub fn new(text: String) -> Self {
        Self {
            text,
            process: true,
            action: None,
            suggestions: Vec::new(),
            result: HookResult::Continue,
        }
    }
}

/// Input actions that can be triggered by hooks.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InputAction {
    /// Expand text (e.g., snippet expansion)
    Expand { text: String },
    /// Show quick pick
    QuickPick { items: Vec<QuickPickItem> },
    /// Open file
    OpenFile { path: PathBuf },
    /// Show help
    ShowHelp { topic: Option<String> },
    /// Custom action
    Custom {
        action: String,
        data: serde_json::Value,
    },
}

/// Quick pick item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuickPickItem {
    /// Label
    pub label: String,
    /// Description
    pub description: Option<String>,
    /// Detail
    pub detail: Option<String>,
    /// Value to insert
    pub value: String,
}

/// Input suggestion for autocomplete.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputSuggestion {
    /// Suggestion text
    pub text: String,
    /// Label to display
    pub label: String,
    /// Description
    pub description: Option<String>,
    /// Kind of suggestion
    pub kind: SuggestionKind,
    /// Sort priority
    pub sort_priority: i32,
}

/// Suggestion kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuggestionKind {
    Command,
    File,
    Snippet,
    Variable,
    Keyword,
    Custom,
}

/// Handler for input.intercept hook.
#[async_trait]
pub trait InputInterceptHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    async fn execute(
        &self,
        input: &InputInterceptInput,
        output: &mut InputInterceptOutput,
    ) -> Result<()>;
}

// ============================================================================
// Error Hook (NEW)
// ============================================================================

/// Input for error.handle hook - when an error occurs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorHandleInput {
    /// Session ID
    pub session_id: String,
    /// Error source
    pub source: ErrorSource,
    /// Error code (if any)
    pub code: Option<String>,
    /// Error message
    pub message: String,
    /// Stack trace (if available)
    pub stack: Option<String>,
    /// Context data
    pub context: HashMap<String, serde_json::Value>,
}

/// Error sources.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorSource {
    /// Tool execution error
    Tool { tool: String },
    /// AI/model error
    Ai { model: String },
    /// Command error
    Command { command: String },
    /// Plugin error
    Plugin { plugin_id: String },
    /// File operation error
    File { path: PathBuf },
    /// Network error
    Network { url: String },
    /// Permission error
    Permission { resource: String },
    /// Parse error
    Parse { input: String },
    /// Unknown error
    Unknown,
}

/// Output for error.handle hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorHandleOutput {
    /// Whether error was handled
    pub handled: bool,
    /// User-friendly message to show
    pub user_message: Option<String>,
    /// Recovery action
    pub recovery: Option<ErrorRecovery>,
    /// Whether to retry the operation
    pub retry: bool,
    /// Whether to suppress the error
    pub suppress: bool,
    /// Hook result
    pub result: HookResult,
}

impl ErrorHandleOutput {
    pub fn new() -> Self {
        Self {
            handled: false,
            user_message: None,
            recovery: None,
            retry: false,
            suppress: false,
            result: HookResult::Continue,
        }
    }

    /// Handle the error with a user message.
    pub fn handle(&mut self, message: impl Into<String>) {
        self.handled = true;
        self.user_message = Some(message.into());
    }
}

impl Default for ErrorHandleOutput {
    fn default() -> Self {
        Self::new()
    }
}

/// Error recovery actions.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ErrorRecovery {
    /// Suggest an alternative command
    SuggestCommand { command: String, args: Vec<String> },
    /// Show documentation
    ShowDocs { topic: String },
    /// Retry with different parameters
    RetryWith {
        params: HashMap<String, serde_json::Value>,
    },
    /// Open a file
    OpenFile { path: PathBuf },
    /// Custom recovery
    Custom {
        action: String,
        data: serde_json::Value,
    },
}

/// Handler for error.handle hook.
#[async_trait]
pub trait ErrorHandleHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Get error sources this hook handles (None = all).
    fn sources(&self) -> Option<Vec<String>> {
        None
    }

    async fn execute(&self, input: &ErrorHandleInput, output: &mut ErrorHandleOutput)
    -> Result<()>;
}

// ============================================================================
// Config Changed Hook (NEW)
// ============================================================================

/// Input for config.changed hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigChangedInput {
    /// Configuration key that changed
    pub key: String,
    /// Old value
    pub old_value: Option<serde_json::Value>,
    /// New value
    pub new_value: serde_json::Value,
    /// Source of the change
    pub source: ConfigChangeSource,
}

/// Config change sources.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigChangeSource {
    /// User changed via command
    User,
    /// Changed via config file
    File,
    /// Changed by a plugin
    Plugin { plugin_id: String },
    /// System/auto change
    System,
}

/// Output for config.changed hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigChangedOutput {
    /// Additional actions to take
    pub actions: Vec<ConfigChangeAction>,
    /// Hook result
    pub result: HookResult,
}

impl ConfigChangedOutput {
    pub fn new() -> Self {
        Self {
            actions: Vec::new(),
            result: HookResult::Continue,
        }
    }
}

impl Default for ConfigChangedOutput {
    fn default() -> Self {
        Self::new()
    }
}

/// Actions triggered by config changes.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ConfigChangeAction {
    /// Reload component
    Reload { component: String },
    /// Show notification
    Notify { message: String },
    /// Restart required
    RestartRequired { reason: String },
}

/// Handler for config.changed hook.
#[async_trait]
pub trait ConfigChangedHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Get config key patterns this hook watches (None = all).
    fn patterns(&self) -> Option<Vec<String>> {
        None
    }

    async fn execute(
        &self,
        input: &ConfigChangedInput,
        output: &mut ConfigChangedOutput,
    ) -> Result<()>;
}

// ============================================================================
// Session Hooks (NEW)
// ============================================================================

/// Input for session.start hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionStartInput {
    /// Session ID
    pub session_id: String,
    /// Agent name
    pub agent: Option<String>,
    /// Model name
    pub model: Option<String>,
    /// Working directory
    pub cwd: PathBuf,
    /// Is this a resumed session?
    pub resumed: bool,
}

/// Output for session.start hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionStartOutput {
    /// Initial system prompt additions
    pub system_prompt_additions: Vec<String>,
    /// Initial context to provide
    pub initial_context: Vec<ContextDocument>,
    /// Greeting message
    pub greeting: Option<String>,
    /// Hook result
    pub result: HookResult,
}

impl SessionStartOutput {
    pub fn new() -> Self {
        Self {
            system_prompt_additions: Vec::new(),
            initial_context: Vec::new(),
            greeting: None,
            result: HookResult::Continue,
        }
    }
}

impl Default for SessionStartOutput {
    fn default() -> Self {
        Self::new()
    }
}

/// Handler for session.start hook.
#[async_trait]
pub trait SessionStartHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    async fn execute(
        &self,
        input: &SessionStartInput,
        output: &mut SessionStartOutput,
    ) -> Result<()>;
}

/// Input for session.end hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionEndInput {
    /// Session ID
    pub session_id: String,
    /// Duration in seconds
    pub duration_secs: u64,
    /// Total messages
    pub total_messages: usize,
    /// Total tokens used
    pub total_tokens: Option<u64>,
    /// Whether session was saved
    pub saved: bool,
}

/// Output for session.end hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionEndOutput {
    /// Summary to generate
    pub generate_summary: bool,
    /// Actions to perform
    pub actions: Vec<SessionEndAction>,
    /// Hook result
    pub result: HookResult,
}

impl SessionEndOutput {
    pub fn new() -> Self {
        Self {
            generate_summary: false,
            actions: Vec::new(),
            result: HookResult::Continue,
        }
    }
}

impl Default for SessionEndOutput {
    fn default() -> Self {
        Self::new()
    }
}

/// Session end actions.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionEndAction {
    /// Save session summary
    SaveSummary { path: PathBuf },
    /// Export chat
    ExportChat { format: String, path: PathBuf },
    /// Show statistics
    ShowStats,
    /// Custom action
    Custom {
        action: String,
        data: serde_json::Value,
    },
}

/// Handler for session.end hook.
#[async_trait]
pub trait SessionEndHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    async fn execute(&self, input: &SessionEndInput, output: &mut SessionEndOutput) -> Result<()>;
}

// ============================================================================
// Workspace Hook (NEW)
// ============================================================================

/// Input for workspace.changed hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceChangedInput {
    /// Session ID
    pub session_id: String,
    /// Previous working directory
    pub old_cwd: Option<PathBuf>,
    /// New working directory
    pub new_cwd: PathBuf,
    /// Detected project type
    pub project_type: Option<ProjectType>,
}

/// Project types that can be detected.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectType {
    Rust,
    JavaScript,
    TypeScript,
    Python,
    Go,
    Java,
    CSharp,
    Ruby,
    Php,
    Swift,
    Kotlin,
    Other { name: String },
}

/// Output for workspace.changed hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceChangedOutput {
    /// Context to add based on workspace
    pub context: Vec<ContextDocument>,
    /// Configuration overrides for this workspace
    pub config_overrides: HashMap<String, serde_json::Value>,
    /// Suggested agent
    pub suggested_agent: Option<String>,
    /// Hook result
    pub result: HookResult,
}

impl WorkspaceChangedOutput {
    pub fn new() -> Self {
        Self {
            context: Vec::new(),
            config_overrides: HashMap::new(),
            suggested_agent: None,
            result: HookResult::Continue,
        }
    }
}

impl Default for WorkspaceChangedOutput {
    fn default() -> Self {
        Self::new()
    }
}

/// Handler for workspace.changed hook.
#[async_trait]
pub trait WorkspaceChangedHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    async fn execute(
        &self,
        input: &WorkspaceChangedInput,
        output: &mut WorkspaceChangedOutput,
    ) -> Result<()>;
}

// ============================================================================
// Clipboard Hook (NEW)
// ============================================================================

/// Input for clipboard.copy hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardCopyInput {
    /// Session ID
    pub session_id: String,
    /// Content being copied
    pub content: String,
    /// Source of the copy (output, code, selection)
    pub source: ClipboardSource,
}

/// Clipboard sources.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipboardSource {
    /// AI output
    Output,
    /// Code block
    Code { language: Option<String> },
    /// User selection
    Selection,
    /// Command result
    CommandResult,
}

/// Output for clipboard.copy hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardCopyOutput {
    /// Modified content to copy
    pub content: String,
    /// Whether to allow the copy
    pub allow: bool,
    /// Hook result
    pub result: HookResult,
}

impl ClipboardCopyOutput {
    pub fn new(content: String) -> Self {
        Self {
            content,
            allow: true,
            result: HookResult::Continue,
        }
    }
}

/// Handler for clipboard.copy hook.
#[async_trait]
pub trait ClipboardCopyHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    async fn execute(
        &self,
        input: &ClipboardCopyInput,
        output: &mut ClipboardCopyOutput,
    ) -> Result<()>;
}

/// Input for clipboard.paste hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardPasteInput {
    /// Session ID
    pub session_id: String,
    /// Content being pasted
    pub content: String,
}

/// Output for clipboard.paste hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardPasteOutput {
    /// Modified content to paste
    pub content: String,
    /// Whether to process as file content
    pub process_as_file: bool,
    /// Detected language for code
    pub language: Option<String>,
    /// Hook result
    pub result: HookResult,
}

impl ClipboardPasteOutput {
    pub fn new(content: String) -> Self {
        Self {
            content,
            process_as_file: false,
            language: None,
            result: HookResult::Continue,
        }
    }
}

/// Handler for clipboard.paste hook.
#[async_trait]
pub trait ClipboardPasteHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    async fn execute(
        &self,
        input: &ClipboardPasteInput,
        output: &mut ClipboardPasteOutput,
    ) -> Result<()>;
}

// ============================================================================
// UI Render Hook (NEW)
// ============================================================================

/// Input for ui.render hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiRenderInput {
    /// Session ID
    pub session_id: String,
    /// Component being rendered
    pub component: UiComponent,
    /// Current theme
    pub theme: String,
}

/// UI components that can be customized.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiComponent {
    /// Chat message
    ChatMessage { role: String, message_id: String },
    /// Tool output
    ToolOutput { tool: String, call_id: String },
    /// Status bar
    StatusBar,
    /// Input area
    InputArea,
    /// Header
    Header,
    /// Sidebar
    Sidebar,
}

/// Output for ui.render hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiRenderOutput {
    /// Custom styles to apply
    pub styles: HashMap<String, String>,
    /// Additional content to render
    pub extra_content: Option<String>,
    /// Widgets to add
    pub widgets: Vec<UiWidget>,
    /// Hook result
    pub result: HookResult,
}

impl UiRenderOutput {
    pub fn new() -> Self {
        Self {
            styles: HashMap::new(),
            extra_content: None,
            widgets: Vec::new(),
            result: HookResult::Continue,
        }
    }
}

impl Default for UiRenderOutput {
    fn default() -> Self {
        Self::new()
    }
}

/// Custom UI widgets.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiWidget {
    /// Progress bar
    ProgressBar { value: f32, label: Option<String> },
    /// Status indicator
    StatusIndicator {
        status: String,
        color: Option<String>,
    },
    /// Button
    Button { label: String, action: String },
    /// Badge
    Badge { text: String, color: Option<String> },
    /// Custom widget
    Custom {
        widget_type: String,
        data: serde_json::Value,
    },
}

/// Handler for ui.render hook.
#[async_trait]
pub trait UiRenderHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Get components this hook applies to (None = all).
    fn components(&self) -> Option<Vec<String>> {
        None
    }

    async fn execute(&self, input: &UiRenderInput, output: &mut UiRenderOutput) -> Result<()>;
}

// ============================================================================
// Focus Hook (NEW)
// ============================================================================

/// Input for focus.change hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FocusChangeInput {
    /// Session ID
    pub session_id: String,
    /// Whether the app gained or lost focus
    pub gained: bool,
    /// Previous focus state duration in seconds
    pub previous_state_duration: u64,
}

/// Output for focus.change hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FocusChangeOutput {
    /// Actions to take
    pub actions: Vec<FocusAction>,
    /// Hook result
    pub result: HookResult,
}

impl FocusChangeOutput {
    pub fn new() -> Self {
        Self {
            actions: Vec::new(),
            result: HookResult::Continue,
        }
    }
}

impl Default for FocusChangeOutput {
    fn default() -> Self {
        Self::new()
    }
}

/// Focus change actions.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FocusAction {
    /// Refresh workspace
    RefreshWorkspace,
    /// Check for file changes
    CheckFileChanges,
    /// Resume paused operation
    Resume,
    /// Pause operation
    Pause,
    /// Custom action
    Custom {
        action: String,
        data: serde_json::Value,
    },
}

/// Handler for focus.change hook.
#[async_trait]
pub trait FocusChangeHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    async fn execute(&self, input: &FocusChangeInput, output: &mut FocusChangeOutput)
    -> Result<()>;
}

// ============================================================================
// Hook Registry
// ============================================================================

/// Registered hook with metadata for a specific hook type.
struct RegisteredToolBeforeHook {
    plugin_id: String,
    hook: Arc<dyn ToolExecuteBeforeHook>,
    priority: HookPriority,
}

struct RegisteredToolAfterHook {
    plugin_id: String,
    hook: Arc<dyn ToolExecuteAfterHook>,
    priority: HookPriority,
}

struct RegisteredChatHook {
    plugin_id: String,
    hook: Arc<dyn ChatMessageHook>,
    priority: HookPriority,
}

struct RegisteredPermissionHook {
    plugin_id: String,
    hook: Arc<dyn PermissionAskHook>,
    priority: HookPriority,
}

/// Registry for all hook handlers.
pub struct HookRegistry {
    tool_execute_before: RwLock<Vec<RegisteredToolBeforeHook>>,
    tool_execute_after: RwLock<Vec<RegisteredToolAfterHook>>,
    chat_message: RwLock<Vec<RegisteredChatHook>>,
    permission_ask: RwLock<Vec<RegisteredPermissionHook>>,
}

impl HookRegistry {
    /// Create a new empty registry.
    pub fn new() -> Self {
        Self {
            tool_execute_before: RwLock::new(Vec::new()),
            tool_execute_after: RwLock::new(Vec::new()),
            chat_message: RwLock::new(Vec::new()),
            permission_ask: RwLock::new(Vec::new()),
        }
    }

    /// Register a tool.execute.before hook.
    pub async fn register_tool_execute_before(
        &self,
        plugin_id: &str,
        hook: Arc<dyn ToolExecuteBeforeHook>,
    ) {
        let priority = hook.priority();
        let mut hooks = self.tool_execute_before.write().await;
        hooks.push(RegisteredToolBeforeHook {
            plugin_id: plugin_id.to_string(),
            hook,
            priority,
        });
        hooks.sort_by_key(|h| h.priority);
    }

    /// Register a tool.execute.after hook.
    pub async fn register_tool_execute_after(
        &self,
        plugin_id: &str,
        hook: Arc<dyn ToolExecuteAfterHook>,
    ) {
        let priority = hook.priority();
        let mut hooks = self.tool_execute_after.write().await;
        hooks.push(RegisteredToolAfterHook {
            plugin_id: plugin_id.to_string(),
            hook,
            priority,
        });
        hooks.sort_by_key(|h| h.priority);
    }

    /// Register a chat.message hook.
    pub async fn register_chat_message(&self, plugin_id: &str, hook: Arc<dyn ChatMessageHook>) {
        let priority = hook.priority();
        let mut hooks = self.chat_message.write().await;
        hooks.push(RegisteredChatHook {
            plugin_id: plugin_id.to_string(),
            hook,
            priority,
        });
        hooks.sort_by_key(|h| h.priority);
    }

    /// Register a permission.ask hook.
    pub async fn register_permission_ask(&self, plugin_id: &str, hook: Arc<dyn PermissionAskHook>) {
        let priority = hook.priority();
        let mut hooks = self.permission_ask.write().await;
        hooks.push(RegisteredPermissionHook {
            plugin_id: plugin_id.to_string(),
            hook,
            priority,
        });
        hooks.sort_by_key(|h| h.priority);
    }

    /// Unregister all hooks for a plugin.
    pub async fn unregister_plugin(&self, plugin_id: &str) {
        {
            let mut hooks = self.tool_execute_before.write().await;
            hooks.retain(|h| h.plugin_id != plugin_id);
        }
        {
            let mut hooks = self.tool_execute_after.write().await;
            hooks.retain(|h| h.plugin_id != plugin_id);
        }
        {
            let mut hooks = self.chat_message.write().await;
            hooks.retain(|h| h.plugin_id != plugin_id);
        }
        {
            let mut hooks = self.permission_ask.write().await;
            hooks.retain(|h| h.plugin_id != plugin_id);
        }
    }

    /// Get hook count for a specific type.
    pub async fn hook_count(&self, hook_type: HookType) -> usize {
        match hook_type {
            HookType::ToolExecuteBefore => self.tool_execute_before.read().await.len(),
            HookType::ToolExecuteAfter => self.tool_execute_after.read().await.len(),
            HookType::ChatMessage => self.chat_message.read().await.len(),
            HookType::PermissionAsk => self.permission_ask.read().await.len(),
            _ => 0,
        }
    }
}

impl Default for HookRegistry {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Hook Dispatcher
// ============================================================================

/// Dispatcher for executing hooks.
pub struct HookDispatcher {
    registry: Arc<HookRegistry>,
}

impl HookDispatcher {
    /// Create a new dispatcher.
    pub fn new(registry: Arc<HookRegistry>) -> Self {
        Self { registry }
    }

    /// Trigger tool.execute.before hooks.
    pub async fn trigger_tool_execute_before(
        &self,
        input: ToolExecuteBeforeInput,
    ) -> Result<ToolExecuteBeforeOutput> {
        let mut output = ToolExecuteBeforeOutput::new(input.args.clone());
        let hooks = self.registry.tool_execute_before.read().await;

        for registered in hooks.iter() {
            // Check pattern match
            if let Some(pattern) = registered.hook.pattern() {
                if !Self::matches_pattern(&input.tool, pattern) {
                    continue;
                }
            }

            registered.hook.execute(&input, &mut output).await?;

            // Check if we should stop
            match &output.result {
                HookResult::Skip | HookResult::Abort { .. } | HookResult::Replace { .. } => break,
                HookResult::Continue => {}
            }
        }

        Ok(output)
    }

    /// Trigger tool.execute.after hooks.
    pub async fn trigger_tool_execute_after(
        &self,
        input: ToolExecuteAfterInput,
        tool_output: String,
    ) -> Result<ToolExecuteAfterOutput> {
        let mut output = ToolExecuteAfterOutput::new(tool_output);
        let hooks = self.registry.tool_execute_after.read().await;

        for registered in hooks.iter() {
            // Check pattern match
            if let Some(pattern) = registered.hook.pattern() {
                if !Self::matches_pattern(&input.tool, pattern) {
                    continue;
                }
            }

            registered.hook.execute(&input, &mut output).await?;

            match &output.result {
                HookResult::Skip | HookResult::Abort { .. } | HookResult::Replace { .. } => break,
                HookResult::Continue => {}
            }
        }

        Ok(output)
    }

    /// Trigger chat.message hooks.
    pub async fn trigger_chat_message(
        &self,
        input: ChatMessageInput,
        content: String,
    ) -> Result<ChatMessageOutput> {
        let mut output = ChatMessageOutput::new(content);
        let hooks = self.registry.chat_message.read().await;

        for registered in hooks.iter() {
            registered.hook.execute(&input, &mut output).await?;

            match &output.result {
                HookResult::Skip | HookResult::Abort { .. } | HookResult::Replace { .. } => break,
                HookResult::Continue => {}
            }
        }

        Ok(output)
    }

    /// Trigger permission.ask hooks.
    pub async fn trigger_permission_ask(
        &self,
        input: PermissionAskInput,
    ) -> Result<PermissionAskOutput> {
        let mut output = PermissionAskOutput::ask();
        let hooks = self.registry.permission_ask.read().await;

        for registered in hooks.iter() {
            registered.hook.execute(&input, &mut output).await?;

            // Stop if a decision was made
            if output.decision != PermissionDecision::Ask {
                break;
            }
        }

        Ok(output)
    }

    /// Check if a tool name matches a pattern.
    fn matches_pattern(tool: &str, pattern: &str) -> bool {
        if pattern == "*" {
            return true;
        }

        if pattern.contains('*') {
            // Simple glob matching
            let parts: Vec<&str> = pattern.split('*').collect();
            if parts.len() == 2 {
                let prefix = parts[0];
                let suffix = parts[1];
                return tool.starts_with(prefix) && tool.ends_with(suffix);
            }
        }

        tool == pattern
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestBeforeHook {
        priority: HookPriority,
    }

    #[async_trait]
    impl ToolExecuteBeforeHook for TestBeforeHook {
        fn priority(&self) -> HookPriority {
            self.priority
        }

        async fn execute(
            &self,
            _input: &ToolExecuteBeforeInput,
            output: &mut ToolExecuteBeforeOutput,
        ) -> Result<()> {
            if let Some(obj) = output.args.as_object_mut() {
                obj.insert("modified".to_string(), serde_json::json!(true));
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn test_hook_registry() {
        let registry = HookRegistry::new();

        let hook = Arc::new(TestBeforeHook {
            priority: HookPriority::NORMAL,
        });

        registry
            .register_tool_execute_before("test-plugin", hook)
            .await;

        assert_eq!(registry.hook_count(HookType::ToolExecuteBefore).await, 1);
    }

    #[tokio::test]
    async fn test_hook_dispatcher() {
        let registry = Arc::new(HookRegistry::new());

        let hook = Arc::new(TestBeforeHook {
            priority: HookPriority::NORMAL,
        });

        registry
            .register_tool_execute_before("test-plugin", hook)
            .await;

        let dispatcher = HookDispatcher::new(registry);

        let input = ToolExecuteBeforeInput {
            tool: "read".to_string(),
            session_id: "session-1".to_string(),
            call_id: "call-1".to_string(),
            args: serde_json::json!({"original": "value"}),
        };

        let output = dispatcher.trigger_tool_execute_before(input).await.unwrap();

        assert_eq!(output.args["modified"], true);
        assert_eq!(output.args["original"], "value");
    }

    #[test]
    fn test_pattern_matching() {
        assert!(HookDispatcher::matches_pattern("read", "read"));
        assert!(HookDispatcher::matches_pattern("read", "*"));
        assert!(HookDispatcher::matches_pattern("read_file", "read*"));
        assert!(HookDispatcher::matches_pattern("async_read", "*read"));
        assert!(!HookDispatcher::matches_pattern("write", "read"));
    }

    #[tokio::test]
    async fn test_hook_priority_ordering() {
        let registry = HookRegistry::new();

        let hook_low = Arc::new(TestBeforeHook {
            priority: HookPriority::LOW,
        });
        let hook_high = Arc::new(TestBeforeHook {
            priority: HookPriority::HIGH,
        });
        let hook_normal = Arc::new(TestBeforeHook {
            priority: HookPriority::NORMAL,
        });

        // Register in wrong order
        registry
            .register_tool_execute_before("plugin-1", hook_low)
            .await;
        registry
            .register_tool_execute_before("plugin-2", hook_high)
            .await;
        registry
            .register_tool_execute_before("plugin-3", hook_normal)
            .await;

        // Check ordering
        let hooks = registry.tool_execute_before.read().await;
        assert_eq!(hooks[0].priority, HookPriority::HIGH);
        assert_eq!(hooks[1].priority, HookPriority::NORMAL);
        assert_eq!(hooks[2].priority, HookPriority::LOW);
    }
}
