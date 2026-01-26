//! Builder for cortex_protocol Submission messages.
//!
//! This module provides a clean, ergonomic API for constructing the various
//! submission types that can be sent to fabric-core.
//!
//! # Example
//!
//! ```rust,ignore
//! use cortex_tui::bridge::SubmissionBuilder;
//!
//! // Simple text message
//! let submission = SubmissionBuilder::user_message("Hello, world!")
//!     .build()
//!     .expect("valid submission");
//!
//! // Interrupt the current task
//! let interrupt = SubmissionBuilder::interrupt()
//!     .build()
//!     .expect("valid submission");
//!
//! // Approve a tool execution
//! let approval = SubmissionBuilder::approve("call-123")
//!     .build()
//!     .expect("valid submission");
//! ```

use cortex_protocol::{Op, ReviewDecision, Submission, UserInput};
use uuid::Uuid;

// ============================================================================
// SubmissionBuilder
// ============================================================================

/// Builder for creating cortex_protocol Submission messages.
///
/// The builder provides a fluent API for constructing submissions with
/// automatically generated IDs and type-safe operation variants.
///
/// # Example
///
/// ```rust,ignore
/// let submission = SubmissionBuilder::user_message("Hello, world!")
///     .build();
/// ```
#[derive(Debug, Clone)]
pub struct SubmissionBuilder {
    id: String,
    op: Option<Op>,
}

impl SubmissionBuilder {
    /// Create a new builder with a generated UUID.
    ///
    /// The UUID is generated using `Uuid::new_v4()` for uniqueness.
    pub fn new() -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            op: None,
        }
    }

    /// Create a new builder with a specific ID.
    ///
    /// Use this when you need to correlate submissions with responses
    /// or maintain specific ID sequences.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let builder = SubmissionBuilder::with_id("custom-id-123");
    /// ```
    pub fn with_id(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            op: None,
        }
    }

    /// Get the submission ID.
    ///
    /// Useful for tracking submissions before building.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Build the Submission.
    ///
    /// Returns `None` if no operation was set on the builder.
    /// This can happen if only `new()` or `with_id()` was called
    /// without setting an operation.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let submission = SubmissionBuilder::user_message("Hello")
    ///     .build()
    ///     .expect("operation was set");
    /// ```
    pub fn build(self) -> Option<Submission> {
        self.op.map(|op| Submission { id: self.id, op })
    }

    /// Build the Submission, panicking if no operation was set.
    ///
    /// # Panics
    ///
    /// Panics if no operation was set on the builder.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let submission = SubmissionBuilder::interrupt().build_expect();
    /// ```
    pub fn build_expect(self) -> Submission {
        self.build().expect("SubmissionBuilder: no operation set")
    }
}

impl Default for SubmissionBuilder {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// User Input Methods
// ============================================================================

impl SubmissionBuilder {
    /// Create a simple text message submission.
    ///
    /// This is the most common way to send user input to the agent.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let submission = SubmissionBuilder::user_message("What is 2 + 2?")
    ///     .build()
    ///     .unwrap();
    /// ```
    pub fn user_message(text: impl Into<String>) -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::UserInput {
            items: vec![UserInput::Text { text: text.into() }],
        });
        builder
    }

    /// Create a user input with multiple items (text, files, images).
    ///
    /// Use this when you need to send multiple input items in a single
    /// submission, such as text with attached files.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let items = vec![
    ///     SubmissionBuilder::text_input("Analyze this file:"),
    ///     SubmissionBuilder::file_input("/path/to/file.rs"),
    /// ];
    /// let submission = SubmissionBuilder::user_input(items)
    ///     .build()
    ///     .unwrap();
    /// ```
    pub fn user_input(items: Vec<UserInput>) -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::UserInput { items });
        builder
    }

    /// Create a text input item.
    ///
    /// Helper method for constructing `UserInput::Text` variants.
    pub fn text_input(text: impl Into<String>) -> UserInput {
        UserInput::Text { text: text.into() }
    }

    /// Create a file input item.
    ///
    /// The file will be read and its content sent to the agent.
    ///
    /// # Note
    ///
    /// The path should be a valid file path string. The file content
    /// is not read at builder time - it's handled by fabric-core.
    pub fn file_input(path: impl Into<String>) -> UserInput {
        UserInput::File {
            path: path.into(),
            content: None,
        }
    }

    /// Create a file input item with pre-loaded content.
    ///
    /// Use this when you've already read the file content.
    pub fn file_input_with_content(
        path: impl Into<String>,
        content: impl Into<String>,
    ) -> UserInput {
        UserInput::File {
            path: path.into(),
            content: Some(content.into()),
        }
    }

    /// Create an image input item from base64 data.
    ///
    /// # Arguments
    ///
    /// * `data` - Base64-encoded image data
    /// * `media_type` - MIME type (e.g., "image/png", "image/jpeg")
    pub fn image_input(data: impl Into<String>, media_type: impl Into<String>) -> UserInput {
        UserInput::Image {
            data: data.into(),
            media_type: media_type.into(),
        }
    }

    /// Create an image input item from a URL.
    ///
    /// The image will be fetched from the URL by fabric-core.
    pub fn image_url_input(url: impl Into<String>) -> UserInput {
        UserInput::ImageUrl {
            url: url.into(),
            detail: None,
        }
    }

    /// Create an image URL input with detail level.
    ///
    /// # Arguments
    ///
    /// * `url` - URL to the image
    /// * `detail` - Detail level (e.g., "low", "high", "auto")
    pub fn image_url_input_with_detail(
        url: impl Into<String>,
        detail: impl Into<String>,
    ) -> UserInput {
        UserInput::ImageUrl {
            url: url.into(),
            detail: Some(detail.into()),
        }
    }
}

// ============================================================================
// Control Operations
// ============================================================================

impl SubmissionBuilder {
    /// Create an interrupt submission.
    ///
    /// Sends an interrupt signal to abort the current agent task.
    /// The agent will stop processing and return control to the user.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// // User pressed Ctrl+C
    /// let interrupt = SubmissionBuilder::interrupt().build_expect();
    /// sender.send(interrupt).await?;
    /// ```
    pub fn interrupt() -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::Interrupt);
        builder
    }

    /// Create a shutdown submission.
    ///
    /// Gracefully shuts down the agent session. This should be used
    /// when the user wants to exit the application.
    pub fn shutdown() -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::Shutdown);
        builder
    }

    /// Create a compact (context compression) submission.
    ///
    /// Requests the agent to compress the conversation context
    /// to reduce token usage while preserving important information.
    pub fn compact() -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::Compact);
        builder
    }

    /// Create an undo submission.
    ///
    /// Undoes the last agent turn, restoring the previous state.
    pub fn undo() -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::Undo);
        builder
    }

    /// Create a redo submission.
    ///
    /// Redoes the last undone turn.
    pub fn redo() -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::Redo);
        builder
    }
}

// ============================================================================
// Approval Operations
// ============================================================================

impl SubmissionBuilder {
    /// Create an execution approval submission with a specific decision.
    ///
    /// This is the general method for creating approval responses.
    /// For common cases, prefer the convenience methods like `approve()`,
    /// `deny()`, etc.
    ///
    /// # Arguments
    ///
    /// * `call_id` - The ID of the tool call being approved/denied
    /// * `decision` - The review decision
    pub fn approval(call_id: impl Into<String>, decision: ReviewDecision) -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::ExecApproval {
            id: call_id.into(),
            decision,
        });
        builder
    }

    /// Approve a tool execution.
    ///
    /// The tool will be executed once.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let approval = SubmissionBuilder::approve("call-123").build_expect();
    /// ```
    pub fn approve(call_id: impl Into<String>) -> Self {
        Self::approval(call_id, ReviewDecision::Approved)
    }

    /// Approve a tool execution for this session only.
    ///
    /// The tool (and similar tools) will be auto-approved for the
    /// remainder of this session.
    pub fn approve_session(call_id: impl Into<String>) -> Self {
        Self::approval(call_id, ReviewDecision::ApprovedForSession)
    }

    /// Deny a tool execution.
    ///
    /// The agent will try an alternative approach.
    pub fn deny(call_id: impl Into<String>) -> Self {
        Self::approval(call_id, ReviewDecision::Denied)
    }

    /// Abort the current turn.
    ///
    /// Denies the tool execution and stops the agent until the next
    /// user input.
    pub fn abort(call_id: impl Into<String>) -> Self {
        Self::approval(call_id, ReviewDecision::Abort)
    }

    /// Create a patch approval submission.
    ///
    /// Used for approving code patches/edits.
    pub fn patch_approval(call_id: impl Into<String>, decision: ReviewDecision) -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::PatchApproval {
            id: call_id.into(),
            decision,
        });
        builder
    }

    /// Approve a patch.
    pub fn approve_patch(call_id: impl Into<String>) -> Self {
        Self::patch_approval(call_id, ReviewDecision::Approved)
    }

    /// Deny a patch.
    pub fn deny_patch(call_id: impl Into<String>) -> Self {
        Self::patch_approval(call_id, ReviewDecision::Denied)
    }
}

// ============================================================================
// Session Operations
// ============================================================================

impl SubmissionBuilder {
    /// Fork the session at a specific point.
    ///
    /// Creates a new branch in the conversation history.
    ///
    /// # Arguments
    ///
    /// * `message_id` - Optional ID of the message to fork from
    /// * `message_index` - Optional index in the conversation
    ///
    /// If both are `None`, forks from the current position.
    pub fn fork_session(message_id: Option<String>, message_index: Option<usize>) -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::ForkSession {
            fork_point_message_id: message_id,
            message_index,
        });
        builder
    }

    /// Fork the session from a specific message ID.
    pub fn fork_from_message(message_id: impl Into<String>) -> Self {
        Self::fork_session(Some(message_id.into()), None)
    }

    /// Fork the session from a specific message index.
    pub fn fork_from_index(index: usize) -> Self {
        Self::fork_session(None, Some(index))
    }

    /// Fork the session from the current position.
    pub fn fork_here() -> Self {
        Self::fork_session(None, None)
    }

    /// Switch to a different agent profile.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let switch = SubmissionBuilder::switch_agent("coder").build_expect();
    /// ```
    pub fn switch_agent(name: impl Into<String>) -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::SwitchAgent { name: name.into() });
        builder
    }

    /// Get the session timeline information.
    pub fn get_session_timeline() -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::GetSessionTimeline);
        builder
    }

    /// Share the current session.
    ///
    /// Makes the session available for sharing/export.
    pub fn share() -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::Share);
        builder
    }

    /// Unshare the current session.
    ///
    /// Removes sharing access for the session.
    pub fn unshare() -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::Unshare);
        builder
    }
}

// ============================================================================
// MCP Operations
// ============================================================================

impl SubmissionBuilder {
    /// Reload all MCP servers.
    ///
    /// Triggers a reconnection/reload of all configured MCP servers.
    pub fn reload_mcp_servers() -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::ReloadMcpServers);
        builder
    }

    /// Enable a specific MCP server.
    ///
    /// # Arguments
    ///
    /// * `name` - The name/identifier of the MCP server to enable
    pub fn enable_mcp_server(name: impl Into<String>) -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::EnableMcpServer { name: name.into() });
        builder
    }

    /// Disable a specific MCP server.
    ///
    /// # Arguments
    ///
    /// * `name` - The name/identifier of the MCP server to disable
    pub fn disable_mcp_server(name: impl Into<String>) -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::DisableMcpServer { name: name.into() });
        builder
    }

    /// List available MCP tools.
    pub fn list_mcp_tools() -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::ListMcpTools);
        builder
    }
}

// ============================================================================
// History Operations
// ============================================================================

impl SubmissionBuilder {
    /// Add an entry to persistent history.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to add to history
    pub fn add_to_history(text: impl Into<String>) -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::AddToHistory { text: text.into() });
        builder
    }

    /// Request a history entry.
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset in history
    /// * `log_id` - The log ID
    pub fn get_history_entry(offset: usize, log_id: u64) -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::GetHistoryEntryRequest { offset, log_id });
        builder
    }

    /// List available custom prompts.
    pub fn list_custom_prompts() -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::ListCustomPrompts);
        builder
    }
}

// ============================================================================
// Shell Command Operations
// ============================================================================

impl SubmissionBuilder {
    /// Execute a user shell command (!cmd).
    ///
    /// This runs a command in the user's shell, not through the agent.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// // User typed "!ls -la"
    /// let cmd = SubmissionBuilder::run_shell_command("ls -la").build_expect();
    /// ```
    pub fn run_shell_command(command: impl Into<String>) -> Self {
        let mut builder = Self::new();
        builder.op = Some(Op::RunUserShellCommand {
            command: command.into(),
        });
        builder
    }
}

// ============================================================================
// Sender Extension Trait
// ============================================================================

use async_channel::Sender;
use tokio::sync::mpsc::Sender as TokioSender;

/// Extension trait for sending submissions through channels.
///
/// This trait provides a convenient way to send submissions without
/// having to manually build and unwrap them.
///
/// # Example
///
/// ```rust,ignore
/// use cortex_tui::bridge::SubmissionSender;
///
/// async fn send_message(sender: &Sender<Submission>) -> anyhow::Result<()> {
///     sender.send_submission(SubmissionBuilder::user_message("Hello")).await
/// }
/// ```
#[async_trait::async_trait]
pub trait SubmissionSender {
    /// Send a submission built from the given builder.
    ///
    /// Returns an error if the builder has no operation set or if
    /// sending fails.
    async fn send_submission(&self, builder: SubmissionBuilder) -> anyhow::Result<()>;
}

#[async_trait::async_trait]
impl SubmissionSender for Sender<Submission> {
    async fn send_submission(&self, builder: SubmissionBuilder) -> anyhow::Result<()> {
        if let Some(submission) = builder.build() {
            self.send(submission)
                .await
                .map_err(|e| anyhow::anyhow!("Failed to send submission: {}", e))?;
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl SubmissionSender for TokioSender<Submission> {
    async fn send_submission(&self, builder: SubmissionBuilder) -> anyhow::Result<()> {
        if let Some(submission) = builder.build() {
            self.send(submission)
                .await
                .map_err(|e| anyhow::anyhow!("Failed to send submission: {}", e))?;
        }
        Ok(())
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builder_new_generates_uuid() {
        let builder1 = SubmissionBuilder::new();
        let builder2 = SubmissionBuilder::new();
        assert_ne!(builder1.id(), builder2.id());
        assert!(Uuid::parse_str(builder1.id()).is_ok());
    }

    #[test]
    fn test_builder_with_id() {
        let builder = SubmissionBuilder::with_id("custom-123");
        assert_eq!(builder.id(), "custom-123");
    }

    #[test]
    fn test_user_message() {
        let submission = SubmissionBuilder::user_message("Hello, world!")
            .build()
            .expect("should build");

        match submission.op {
            Op::UserInput { items } => {
                assert_eq!(items.len(), 1);
                match &items[0] {
                    UserInput::Text { text } => assert_eq!(text, "Hello, world!"),
                    _ => panic!("Expected Text input"),
                }
            }
            _ => panic!("Expected UserInput op"),
        }
    }

    #[test]
    fn test_user_input_multiple_items() {
        let items = vec![
            SubmissionBuilder::text_input("Analyze this:"),
            SubmissionBuilder::file_input("/path/to/file.rs"),
        ];
        let submission = SubmissionBuilder::user_input(items)
            .build()
            .expect("should build");

        match submission.op {
            Op::UserInput { items } => {
                assert_eq!(items.len(), 2);
            }
            _ => panic!("Expected UserInput op"),
        }
    }

    #[test]
    fn test_text_input() {
        let input = SubmissionBuilder::text_input("test");
        match input {
            UserInput::Text { text } => assert_eq!(text, "test"),
            _ => panic!("Expected Text input"),
        }
    }

    #[test]
    fn test_file_input() {
        let input = SubmissionBuilder::file_input("/path/to/file");
        match input {
            UserInput::File { path, content } => {
                assert_eq!(path, "/path/to/file");
                assert!(content.is_none());
            }
            _ => panic!("Expected File input"),
        }
    }

    #[test]
    fn test_file_input_with_content() {
        let input = SubmissionBuilder::file_input_with_content("/path", "content");
        match input {
            UserInput::File { path, content } => {
                assert_eq!(path, "/path");
                assert_eq!(content, Some("content".to_string()));
            }
            _ => panic!("Expected File input"),
        }
    }

    #[test]
    fn test_image_input() {
        let input = SubmissionBuilder::image_input("base64data", "image/png");
        match input {
            UserInput::Image { data, media_type } => {
                assert_eq!(data, "base64data");
                assert_eq!(media_type, "image/png");
            }
            _ => panic!("Expected Image input"),
        }
    }

    #[test]
    fn test_image_url_input() {
        let input = SubmissionBuilder::image_url_input("https://example.com/image.png");
        match input {
            UserInput::ImageUrl { url, detail } => {
                assert_eq!(url, "https://example.com/image.png");
                assert!(detail.is_none());
            }
            _ => panic!("Expected ImageUrl input"),
        }
    }

    #[test]
    fn test_interrupt() {
        let submission = SubmissionBuilder::interrupt()
            .build()
            .expect("should build");
        assert!(matches!(submission.op, Op::Interrupt));
    }

    #[test]
    fn test_shutdown() {
        let submission = SubmissionBuilder::shutdown().build().expect("should build");
        assert!(matches!(submission.op, Op::Shutdown));
    }

    #[test]
    fn test_compact() {
        let submission = SubmissionBuilder::compact().build().expect("should build");
        assert!(matches!(submission.op, Op::Compact));
    }

    #[test]
    fn test_undo() {
        let submission = SubmissionBuilder::undo().build().expect("should build");
        assert!(matches!(submission.op, Op::Undo));
    }

    #[test]
    fn test_redo() {
        let submission = SubmissionBuilder::redo().build().expect("should build");
        assert!(matches!(submission.op, Op::Redo));
    }

    #[test]
    fn test_approve() {
        let submission = SubmissionBuilder::approve("call-123")
            .build()
            .expect("should build");
        match submission.op {
            Op::ExecApproval { id, decision } => {
                assert_eq!(id, "call-123");
                assert_eq!(decision, ReviewDecision::Approved);
            }
            _ => panic!("Expected ExecApproval op"),
        }
    }

    #[test]
    fn test_approve_session() {
        let submission = SubmissionBuilder::approve_session("call-123")
            .build()
            .expect("should build");
        match submission.op {
            Op::ExecApproval { id, decision } => {
                assert_eq!(id, "call-123");
                assert_eq!(decision, ReviewDecision::ApprovedForSession);
            }
            _ => panic!("Expected ExecApproval op"),
        }
    }

    #[test]
    fn test_deny() {
        let submission = SubmissionBuilder::deny("call-123")
            .build()
            .expect("should build");
        match submission.op {
            Op::ExecApproval { id, decision } => {
                assert_eq!(id, "call-123");
                assert_eq!(decision, ReviewDecision::Denied);
            }
            _ => panic!("Expected ExecApproval op"),
        }
    }

    #[test]
    fn test_abort() {
        let submission = SubmissionBuilder::abort("call-123")
            .build()
            .expect("should build");
        match submission.op {
            Op::ExecApproval { id, decision } => {
                assert_eq!(id, "call-123");
                assert_eq!(decision, ReviewDecision::Abort);
            }
            _ => panic!("Expected ExecApproval op"),
        }
    }

    #[test]
    fn test_patch_approval() {
        let submission = SubmissionBuilder::approve_patch("call-123")
            .build()
            .expect("should build");
        match submission.op {
            Op::PatchApproval { id, decision } => {
                assert_eq!(id, "call-123");
                assert_eq!(decision, ReviewDecision::Approved);
            }
            _ => panic!("Expected PatchApproval op"),
        }
    }

    #[test]
    fn test_fork_session() {
        let submission = SubmissionBuilder::fork_session(Some("msg-123".to_string()), Some(5))
            .build()
            .expect("should build");
        match submission.op {
            Op::ForkSession {
                fork_point_message_id,
                message_index,
            } => {
                assert_eq!(fork_point_message_id, Some("msg-123".to_string()));
                assert_eq!(message_index, Some(5));
            }
            _ => panic!("Expected ForkSession op"),
        }
    }

    #[test]
    fn test_fork_from_message() {
        let submission = SubmissionBuilder::fork_from_message("msg-456")
            .build()
            .expect("should build");
        match submission.op {
            Op::ForkSession {
                fork_point_message_id,
                message_index,
            } => {
                assert_eq!(fork_point_message_id, Some("msg-456".to_string()));
                assert!(message_index.is_none());
            }
            _ => panic!("Expected ForkSession op"),
        }
    }

    #[test]
    fn test_fork_here() {
        let submission = SubmissionBuilder::fork_here()
            .build()
            .expect("should build");
        match submission.op {
            Op::ForkSession {
                fork_point_message_id,
                message_index,
            } => {
                assert!(fork_point_message_id.is_none());
                assert!(message_index.is_none());
            }
            _ => panic!("Expected ForkSession op"),
        }
    }

    #[test]
    fn test_switch_agent() {
        let submission = SubmissionBuilder::switch_agent("coder")
            .build()
            .expect("should build");
        match submission.op {
            Op::SwitchAgent { name } => assert_eq!(name, "coder"),
            _ => panic!("Expected SwitchAgent op"),
        }
    }

    #[test]
    fn test_share() {
        let submission = SubmissionBuilder::share().build().expect("should build");
        assert!(matches!(submission.op, Op::Share));
    }

    #[test]
    fn test_unshare() {
        let submission = SubmissionBuilder::unshare().build().expect("should build");
        assert!(matches!(submission.op, Op::Unshare));
    }

    #[test]
    fn test_reload_mcp_servers() {
        let submission = SubmissionBuilder::reload_mcp_servers()
            .build()
            .expect("should build");
        assert!(matches!(submission.op, Op::ReloadMcpServers));
    }

    #[test]
    fn test_enable_mcp_server() {
        let submission = SubmissionBuilder::enable_mcp_server("test-server")
            .build()
            .expect("should build");
        match submission.op {
            Op::EnableMcpServer { name } => assert_eq!(name, "test-server"),
            _ => panic!("Expected EnableMcpServer op"),
        }
    }

    #[test]
    fn test_disable_mcp_server() {
        let submission = SubmissionBuilder::disable_mcp_server("test-server")
            .build()
            .expect("should build");
        match submission.op {
            Op::DisableMcpServer { name } => assert_eq!(name, "test-server"),
            _ => panic!("Expected DisableMcpServer op"),
        }
    }

    #[test]
    fn test_list_mcp_tools() {
        let submission = SubmissionBuilder::list_mcp_tools()
            .build()
            .expect("should build");
        assert!(matches!(submission.op, Op::ListMcpTools));
    }

    #[test]
    fn test_add_to_history() {
        let submission = SubmissionBuilder::add_to_history("test entry")
            .build()
            .expect("should build");
        match submission.op {
            Op::AddToHistory { text } => assert_eq!(text, "test entry"),
            _ => panic!("Expected AddToHistory op"),
        }
    }

    #[test]
    fn test_get_history_entry() {
        let submission = SubmissionBuilder::get_history_entry(5, 123)
            .build()
            .expect("should build");
        match submission.op {
            Op::GetHistoryEntryRequest { offset, log_id } => {
                assert_eq!(offset, 5);
                assert_eq!(log_id, 123);
            }
            _ => panic!("Expected GetHistoryEntryRequest op"),
        }
    }

    #[test]
    fn test_list_custom_prompts() {
        let submission = SubmissionBuilder::list_custom_prompts()
            .build()
            .expect("should build");
        assert!(matches!(submission.op, Op::ListCustomPrompts));
    }

    #[test]
    fn test_run_shell_command() {
        let submission = SubmissionBuilder::run_shell_command("ls -la")
            .build()
            .expect("should build");
        match submission.op {
            Op::RunUserShellCommand { command } => assert_eq!(command, "ls -la"),
            _ => panic!("Expected RunUserShellCommand op"),
        }
    }

    #[test]
    fn test_get_session_timeline() {
        let submission = SubmissionBuilder::get_session_timeline()
            .build()
            .expect("should build");
        assert!(matches!(submission.op, Op::GetSessionTimeline));
    }

    #[test]
    fn test_build_returns_none_for_empty_builder() {
        let builder = SubmissionBuilder::new();
        assert!(builder.build().is_none());
    }

    #[test]
    #[should_panic(expected = "no operation set")]
    fn test_build_expect_panics_for_empty_builder() {
        let builder = SubmissionBuilder::new();
        builder.build_expect();
    }

    #[test]
    fn test_default() {
        let builder = SubmissionBuilder::default();
        assert!(Uuid::parse_str(builder.id()).is_ok());
    }
}
