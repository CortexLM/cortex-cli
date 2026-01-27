//! Event Adapter - Converts cortex_protocol events to cortex-tui AppEvents.
//!
//! This module provides the translation layer between cortex-core's event system
//! and cortex-tui's event system. It handles the conversion of low-level protocol
//! events into high-level application events that the TUI can process.
//!
//! ## Architecture
//!
//! ```text
//! cortex_protocol::Event -> adapt_event() -> cortex_tui::AppEvent
//! ```
//!
//! ## Event Categories
//!
//! Events are organized into several categories:
//!
//! - **Session lifecycle**: Session configuration, task start/complete
//! - **Message events**: User messages, agent messages, streaming deltas
//! - **Tool execution**: Command begin/output/end events
//! - **Approval requests**: Tool approval, patch approval
//! - **Token usage**: Token counts and rate limits
//! - **MCP events**: Server connections and tool calls
//! - **Errors and warnings**: Error and warning messages
//!
//! ## Example
//!
//! ```rust,ignore
//! use cortex_tui::bridge::event_adapter::{adapt_event, adapt_events};
//! use cortex_protocol::Event;
//!
//! // Convert a single event
//! if let Some(app_event) = adapt_event(protocol_event) {
//!     event_bus.send(app_event).await?;
//! }
//!
//! // Convert multiple events
//! let app_events = adapt_events(protocol_events);
//! for event in app_events {
//!     event_bus.send(event).await?;
//! }
//! ```

use std::path::PathBuf;

use uuid::Uuid;

use crate::app::{ApprovalMode, ApprovalState};
use crate::events::AppEvent;
use cortex_core::widgets::{Message, MessageRole};
use cortex_protocol::{
    AgentMessageDeltaEvent, AgentMessageEvent, AgentReasoningDeltaEvent,
    ApplyPatchApprovalRequestEvent, ErrorEvent, Event, EventMsg, ExecApprovalRequestEvent,
    ExecCommandBeginEvent, ExecCommandEndEvent, ExecCommandOutputDeltaEvent, McpStartupStatus,
    McpToolCallBeginEvent, McpToolCallEndEvent, SessionConfiguredEvent, TaskCompleteEvent,
    TaskStartedEvent, TokenCountEvent, TurnAbortedEvent, TurnDiffEvent, UserMessageEvent,
    WarningEvent,
};

// ============================================================================
// MAIN CONVERSION FUNCTION
// ============================================================================

/// Convert a cortex_protocol Event to a cortex-tui AppEvent.
///
/// Returns `None` for events that should be ignored (e.g., ping/pong, debug).
/// This function handles all known event types and provides sensible defaults
/// for unknown events.
///
/// # Arguments
///
/// * `event` - The cortex_protocol event to convert
///
/// # Returns
///
/// * `Some(AppEvent)` - The converted application event
/// * `None` - If the event should be ignored
///
/// # Example
///
/// ```rust,ignore
/// let protocol_event = Event { id: "1".into(), msg: EventMsg::TaskStarted(...) };
/// if let Some(app_event) = adapt_event(protocol_event) {
///     // Handle the app event
/// }
/// ```
pub fn adapt_event(event: Event) -> Option<AppEvent> {
    match event.msg {
        // === Session lifecycle ===
        EventMsg::SessionConfigured(e) => adapt_session_configured(&e),
        EventMsg::TaskStarted(_) => Some(AppEvent::StreamingStarted),
        EventMsg::TaskComplete(e) => adapt_task_complete(&e),
        EventMsg::TurnAborted(e) => adapt_turn_aborted(&e),
        EventMsg::ShutdownComplete => Some(AppEvent::Quit),

        // === Message events ===
        EventMsg::UserMessage(e) => adapt_user_message(&e),
        EventMsg::AgentMessageDelta(e) => adapt_agent_message_delta(&e),
        EventMsg::AgentMessage(e) => adapt_agent_message(&e),

        // === Reasoning events ===
        EventMsg::AgentReasoning(e) => Some(AppEvent::StreamingChunk(e.text)),
        EventMsg::AgentReasoningDelta(e) => adapt_agent_reasoning_delta(&e),
        EventMsg::AgentReasoningRawContent(e) => Some(AppEvent::StreamingChunk(e.text)),
        EventMsg::AgentReasoningRawContentDelta(e) => Some(AppEvent::StreamingChunk(e.delta)),
        EventMsg::AgentReasoningSectionBreak(_) => None, // Internal event, ignore

        // === Tool execution ===
        EventMsg::ExecCommandBegin(e) => adapt_exec_command_begin(&e),
        EventMsg::ExecCommandOutputDelta(e) => adapt_exec_command_output_delta(&e),
        EventMsg::ExecCommandEnd(e) => adapt_exec_command_end(&e),

        // === Approval requests ===
        EventMsg::ExecApprovalRequest(e) => adapt_exec_approval_request(&e),
        EventMsg::ApplyPatchApprovalRequest(e) => adapt_apply_patch_approval_request(&e),
        EventMsg::ElicitationRequest(e) => Some(AppEvent::Info(format!(
            "MCP server '{}' requests input: {}",
            e.server_name, e.message
        ))),

        // === MCP events ===
        EventMsg::McpToolCallBegin(e) => adapt_mcp_tool_call_begin(&e),
        EventMsg::McpToolCallEnd(e) => adapt_mcp_tool_call_end(&e),
        EventMsg::McpStartupUpdate(e) => {
            let status_msg = match e.status {
                McpStartupStatus::Starting => format!("MCP server '{}' starting...", e.server),
                McpStartupStatus::Ready => format!("MCP server '{}' ready", e.server),
                McpStartupStatus::Failed { error } => {
                    format!("MCP server '{}' failed: {}", e.server, error)
                }
                McpStartupStatus::Cancelled => format!("MCP server '{}' cancelled", e.server),
            };
            Some(AppEvent::Info(status_msg))
        }
        EventMsg::McpStartupComplete(e) => {
            let msg = format!(
                "MCP startup complete: {} ready, {} failed, {} cancelled",
                e.ready.len(),
                e.failed.len(),
                e.cancelled.len()
            );
            Some(AppEvent::Info(msg))
        }
        EventMsg::McpListToolsResponse(_) => None, // Response event, handled separately

        // === Patch events ===
        EventMsg::PatchApplyBegin(e) => {
            let file_count = e.changes.len();
            Some(AppEvent::ToolStarted {
                name: "apply_patch".to_string(),
                args: serde_json::json!({
                    "call_id": e.call_id,
                    "file_count": file_count,
                    "auto_approved": e.auto_approved,
                }),
            })
        }
        EventMsg::PatchApplyEnd(e) => {
            let result = if e.success {
                "Patch applied successfully".to_string()
            } else {
                format!("Patch failed: {}", e.stderr)
            };
            Some(AppEvent::ToolCompleted {
                name: e.call_id,
                result,
            })
        }

        // === Token events ===
        EventMsg::TokenCount(e) => adapt_token_count(&e),

        // === Error events ===
        EventMsg::Error(e) => adapt_error(&e),
        EventMsg::Warning(e) => adapt_warning(&e),
        EventMsg::StreamError(e) => Some(AppEvent::StreamingError(e.message)),

        // === History & Context events ===
        EventMsg::TurnDiff(e) => adapt_turn_diff(&e),
        EventMsg::GetHistoryEntryResponse(_) => None, // Response event, handled separately
        EventMsg::ListCustomPromptsResponse(_) => None, // Response event, handled separately
        EventMsg::BackgroundEvent(e) => Some(AppEvent::Info(e.message)),

        // === Undo/Redo events ===
        EventMsg::UndoStarted(e) => Some(AppEvent::Info(
            e.message.unwrap_or_else(|| "Undo started...".to_string()),
        )),
        EventMsg::UndoCompleted(e) => {
            if e.success {
                Some(AppEvent::Info(
                    e.message.unwrap_or_else(|| "Undo completed".to_string()),
                ))
            } else {
                Some(AppEvent::Error(
                    e.message.unwrap_or_else(|| "Undo failed".to_string()),
                ))
            }
        }
        EventMsg::RedoStarted(e) => Some(AppEvent::Info(
            e.message.unwrap_or_else(|| "Redo started...".to_string()),
        )),
        EventMsg::RedoCompleted(e) => {
            if e.success {
                Some(AppEvent::Info(
                    e.message.unwrap_or_else(|| "Redo completed".to_string()),
                ))
            } else {
                Some(AppEvent::Error(
                    e.message.unwrap_or_else(|| "Redo failed".to_string()),
                ))
            }
        }

        // === Review events ===
        EventMsg::EnteredReviewMode(r) => Some(AppEvent::Info(format!(
            "Entered review mode: {}",
            r.user_facing_hint
        ))),
        EventMsg::ExitedReviewMode(_) => Some(AppEvent::Info("Exited review mode".to_string())),

        // === Timeline & Forking ===
        EventMsg::SessionForked(e) => Some(AppEvent::SessionCreated(
            parse_uuid(&e.new_session_id.to_string()).unwrap_or_else(Uuid::new_v4),
        )),
        EventMsg::TimelineUpdated(_) => None, // Internal event

        // === Deprecation ===
        EventMsg::DeprecationNotice(e) => Some(AppEvent::Warning(format!(
            "Deprecation: {}{}",
            e.summary,
            e.details.map(|d| format!(" - {}", d)).unwrap_or_default()
        ))),

        // === Web Search ===
        EventMsg::WebSearchBegin(e) => Some(AppEvent::ToolStarted {
            name: "web_search".to_string(),
            args: serde_json::json!({ "call_id": e.call_id }),
        }),
        EventMsg::WebSearchEnd(e) => Some(AppEvent::ToolCompleted {
            name: e.call_id,
            result: format!("Search completed: {}", e.query),
        }),

        // === Image ===
        EventMsg::ViewImageToolCall(e) => Some(AppEvent::ToolStarted {
            name: "view_image".to_string(),
            args: serde_json::json!({
                "call_id": e.call_id,
                "path": e.path.display().to_string(),
            }),
        }),

        // === Plan ===
        EventMsg::PlanUpdate(e) => {
            let summary = e
                .plan
                .iter()
                .map(|item| format!("[{:?}] {}", item.status, item.title))
                .collect::<Vec<_>>()
                .join("\n");
            Some(AppEvent::Info(format!("Plan updated:\n{}", summary)))
        }

        // === Share events ===
        EventMsg::SessionShared(e) => Some(AppEvent::Info(format!("Session shared: {}", e.url))),
        EventMsg::SessionUnshared(e) => {
            if e.success {
                Some(AppEvent::Info("Session unshared".to_string()))
            } else {
                Some(AppEvent::Error("Failed to unshare session".to_string()))
            }
        }

        // === Unified item events ===
        EventMsg::ItemStarted(e) => {
            // Convert TurnItem to appropriate event
            Some(AppEvent::Info(format!(
                "Item started in turn {}",
                e.turn_id
            )))
        }
        EventMsg::ItemCompleted(e) => Some(AppEvent::Info(format!(
            "Item completed in turn {}",
            e.turn_id
        ))),
        EventMsg::AgentMessageContentDelta(e) => Some(AppEvent::StreamingChunk(e.delta)),
        EventMsg::ReasoningContentDelta(e) => Some(AppEvent::StreamingChunk(e.delta)),
        EventMsg::ReasoningRawContentDelta(e) => Some(AppEvent::StreamingChunk(e.delta)),
        EventMsg::RawResponseItem(_) => None, // Internal event

        // === Message Parts events ===
        EventMsg::MessageWithPartsCreated(e) => {
            let role = match e.message.role {
                cortex_protocol::MessageRole::User => MessageRole::User,
                cortex_protocol::MessageRole::Assistant => MessageRole::Assistant,
                cortex_protocol::MessageRole::System => MessageRole::System,
            };
            let content = e.message.get_text_content();
            let message = match role {
                MessageRole::User => Message::user(content),
                MessageRole::Assistant => Message::assistant(content).streaming(),
                MessageRole::System => Message::system(content),
                MessageRole::Tool => Message::tool("unknown", content),
            };
            Some(AppEvent::MessageReceived(message))
        }
        EventMsg::MessageWithPartsCompleted(e) => Some(AppEvent::Info(format!(
            "Message {} completed",
            e.message_id
        ))),
        EventMsg::PartUpdated(_) => None, // Fine-grained update, handled by parts system
        EventMsg::PartRemoved(_) => None, // Fine-grained update, handled by parts system
        EventMsg::PartDelta(e) => {
            // Extract delta content based on type
            let content = match e.delta {
                cortex_protocol::PartDelta::Text { content } => content,
                cortex_protocol::PartDelta::Reasoning { content } => content,
                cortex_protocol::PartDelta::ToolOutput { output } => output,
            };
            Some(AppEvent::StreamingChunk(content))
        }

        // === Events to ignore ===
        EventMsg::Unknown => {
            tracing::debug!("Received unknown event type");
            None
        }

        // Catch-all for any future event types added to the non-exhaustive enum
        #[allow(unreachable_patterns)]
        _ => {
            tracing::debug!("Unhandled event type in adapt_event");
            None
        }
    }
}

// ============================================================================
// HELPER CONVERSION FUNCTIONS
// ============================================================================

/// Adapt a SessionConfigured event.
fn adapt_session_configured(e: &SessionConfiguredEvent) -> Option<AppEvent> {
    let session_uuid = parse_uuid(&e.session_id.to_string())?;
    Some(AppEvent::SessionCreated(session_uuid))
}

/// Adapt a TaskComplete event.
fn adapt_task_complete(e: &TaskCompleteEvent) -> Option<AppEvent> {
    if let Some(ref msg) = e.last_agent_message {
        let message = Message::assistant(msg);
        Some(AppEvent::MessageReceived(message))
    } else {
        Some(AppEvent::StreamingCompleted)
    }
}

/// Adapt a TurnAborted event.
fn adapt_turn_aborted(e: &TurnAbortedEvent) -> Option<AppEvent> {
    let reason = match e.reason {
        cortex_protocol::TurnAbortReason::Interrupted => "Turn interrupted by user",
        cortex_protocol::TurnAbortReason::Replaced => "Turn replaced by new request",
        cortex_protocol::TurnAbortReason::ReviewEnded => "Review mode ended",
    };
    Some(AppEvent::StreamingError(reason.to_string()))
}

/// Adapt a UserMessage event.
fn adapt_user_message(e: &UserMessageEvent) -> Option<AppEvent> {
    let message = Message::user(&e.message);
    Some(AppEvent::MessageReceived(message))
}

/// Adapt an AgentMessageDelta event.
fn adapt_agent_message_delta(e: &AgentMessageDeltaEvent) -> Option<AppEvent> {
    Some(AppEvent::StreamingChunk(e.delta.clone()))
}

/// Adapt an AgentMessage event.
fn adapt_agent_message(e: &AgentMessageEvent) -> Option<AppEvent> {
    let message = Message::assistant(&e.message);
    Some(AppEvent::MessageReceived(message))
}

/// Adapt an AgentReasoningDelta event.
fn adapt_agent_reasoning_delta(e: &AgentReasoningDeltaEvent) -> Option<AppEvent> {
    // Reasoning deltas can be treated as streaming chunks
    // Could create a separate ReasoningChunk event type if needed
    Some(AppEvent::StreamingChunk(e.delta.clone()))
}

/// Adapt an ExecCommandBegin event.
fn adapt_exec_command_begin(e: &ExecCommandBeginEvent) -> Option<AppEvent> {
    let name = e.tool_name.clone().unwrap_or_else(|| "shell".to_string());
    let args = e.tool_arguments.clone().unwrap_or_else(|| {
        serde_json::json!({
            "command": e.command.join(" "),
            "cwd": e.cwd.display().to_string(),
        })
    });
    Some(AppEvent::ToolStarted { name, args })
}

/// Adapt an ExecCommandOutputDelta event.
fn adapt_exec_command_output_delta(e: &ExecCommandOutputDeltaEvent) -> Option<AppEvent> {
    let chunk = decode_output_chunk(&e.chunk);
    if chunk.is_empty() {
        return None;
    }
    Some(AppEvent::ToolProgress {
        name: e.call_id.clone(),
        status: chunk,
    })
}

/// Adapt an ExecCommandEnd event.
fn adapt_exec_command_end(e: &ExecCommandEndEvent) -> Option<AppEvent> {
    let result = if e.exit_code == 0 {
        format!("Completed in {}ms", e.duration_ms)
    } else {
        format!("Exit code: {} ({}ms)", e.exit_code, e.duration_ms)
    };
    Some(AppEvent::ToolCompleted {
        name: e.call_id.clone(),
        result,
    })
}

/// Adapt an ExecApprovalRequest event.
fn adapt_exec_approval_request(e: &ExecApprovalRequestEvent) -> Option<AppEvent> {
    let name = format_command(&e.command);
    let args = serde_json::json!({
        "command": e.command,
        "cwd": e.cwd.display().to_string(),
        "call_id": e.call_id,
        "turn_id": e.turn_id,
    });
    let diff = e
        .sandbox_assessment
        .as_ref()
        .map(|a| format!("Risk: {:?}\n{}", a.risk_level, a.explanation));

    Some(AppEvent::ToolApprovalRequired { name, args, diff })
}

/// Adapt an ApplyPatchApprovalRequest event.
fn adapt_apply_patch_approval_request(e: &ApplyPatchApprovalRequestEvent) -> Option<AppEvent> {
    let name = format!("apply_patch ({})", e.summary.total_files());
    let args = serde_json::json!({
        "call_id": e.call_id,
        "turn_id": e.turn_id,
        "files": e.files.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
        "summary": {
            "files_added": e.summary.files_added,
            "files_modified": e.summary.files_modified,
            "files_deleted": e.summary.files_deleted,
            "lines_added": e.summary.lines_added,
            "lines_removed": e.summary.lines_removed,
        },
    });
    let diff = Some(e.patch.clone());

    Some(AppEvent::ToolApprovalRequired { name, args, diff })
}

/// Adapt an MCP tool call begin event.
fn adapt_mcp_tool_call_begin(e: &McpToolCallBeginEvent) -> Option<AppEvent> {
    Some(AppEvent::ToolStarted {
        name: format!("{}:{}", e.invocation.server, e.invocation.tool),
        args: e
            .invocation
            .arguments
            .clone()
            .unwrap_or(serde_json::Value::Null),
    })
}

/// Adapt an MCP tool call end event.
fn adapt_mcp_tool_call_end(e: &McpToolCallEndEvent) -> Option<AppEvent> {
    let result = match &e.result {
        Ok(r) => {
            if r.is_error == Some(true) {
                format!("MCP tool error ({}ms)", e.duration_ms)
            } else {
                format!("Completed in {}ms", e.duration_ms)
            }
        }
        Err(err) => format!("Error: {}", err),
    };
    Some(AppEvent::ToolCompleted {
        name: e.call_id.clone(),
        result,
    })
}

/// Adapt a TokenCount event.
fn adapt_token_count(e: &TokenCountEvent) -> Option<AppEvent> {
    if let Some(ref info) = e.info {
        let msg = format!(
            "Tokens: {} in, {} out ({} total)",
            info.last_token_usage.input_tokens,
            info.last_token_usage.output_tokens,
            info.total_token_usage.total_tokens
        );
        Some(AppEvent::Info(msg))
    } else {
        None
    }
}

/// Adapt an Error event.
fn adapt_error(e: &ErrorEvent) -> Option<AppEvent> {
    Some(AppEvent::Error(e.message.clone()))
}

/// Adapt a Warning event.
fn adapt_warning(e: &WarningEvent) -> Option<AppEvent> {
    Some(AppEvent::Warning(e.message.clone()))
}

/// Adapt a TurnDiff event.
fn adapt_turn_diff(e: &TurnDiffEvent) -> Option<AppEvent> {
    // Extract file path from diff header if possible
    // Unified diffs typically start with "--- a/path" or "--- /path"
    let path = e
        .unified_diff
        .lines()
        .find(|line| line.starts_with("---"))
        .and_then(|line| {
            line.strip_prefix("--- ")
                .map(|p| p.trim_start_matches("a/").trim_start_matches("b/"))
        })
        .unwrap_or("unknown");

    Some(AppEvent::FileAdded(PathBuf::from(path)))
}

// ============================================================================
// UTILITY FUNCTIONS
// ============================================================================

/// Parse a string UUID, returning None on failure.
///
/// # Arguments
///
/// * `s` - The string to parse as a UUID
///
/// # Returns
///
/// * `Some(Uuid)` - If parsing succeeds
/// * `None` - If the string is not a valid UUID
fn parse_uuid(s: &str) -> Option<Uuid> {
    Uuid::parse_str(s).ok()
}

/// Decode a base64-encoded output chunk.
///
/// # Arguments
///
/// * `base64_chunk` - The base64-encoded string
///
/// # Returns
///
/// The decoded string, or an empty string on failure.
fn decode_output_chunk(base64_chunk: &str) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(base64_chunk)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_default()
}

/// Format a command array as a string for display.
///
/// # Arguments
///
/// * `command` - The command as a vector of strings
///
/// # Returns
///
/// A space-separated string representation of the command.
fn format_command(command: &[String]) -> String {
    if command.is_empty() {
        "unknown".to_string()
    } else {
        command.join(" ")
    }
}

// ============================================================================
// BATCH EVENT PROCESSING
// ============================================================================

/// Process multiple events, filtering out None results.
///
/// This is useful for processing a batch of protocol events and converting
/// them to application events in one call.
///
/// # Arguments
///
/// * `events` - A vector of cortex_protocol events
///
/// # Returns
///
/// A vector of converted AppEvents (events that returned None are excluded).
///
/// # Example
///
/// ```rust,ignore
/// let protocol_events = vec![event1, event2, event3];
/// let app_events = adapt_events(protocol_events);
/// // app_events contains only successfully converted events
/// ```
pub fn adapt_events(events: Vec<Event>) -> Vec<AppEvent> {
    events.into_iter().filter_map(adapt_event).collect()
}

// ============================================================================
// EVENT CATEGORIZATION HELPERS
// ============================================================================

/// Check if an event indicates streaming is active.
///
/// Returns true for events that represent ongoing streaming content,
/// such as message deltas or command output.
///
/// # Arguments
///
/// * `event` - Reference to the event to check
///
/// # Returns
///
/// `true` if the event is a streaming event.
pub fn is_streaming_event(event: &Event) -> bool {
    matches!(
        event.msg,
        EventMsg::AgentMessageDelta(_)
            | EventMsg::AgentReasoningDelta(_)
            | EventMsg::AgentReasoningRawContentDelta(_)
            | EventMsg::ExecCommandOutputDelta(_)
            | EventMsg::AgentMessageContentDelta(_)
            | EventMsg::ReasoningContentDelta(_)
            | EventMsg::ReasoningRawContentDelta(_)
            | EventMsg::PartDelta(_)
    )
}

/// Check if an event requires immediate UI update.
///
/// High-priority events typically require user attention or indicate
/// significant state changes (approval requests, errors, task completion).
///
/// # Arguments
///
/// * `event` - Reference to the event to check
///
/// # Returns
///
/// `true` if the event should be processed with high priority.
pub fn is_high_priority_event(event: &Event) -> bool {
    matches!(
        event.msg,
        EventMsg::ExecApprovalRequest(_)
            | EventMsg::ApplyPatchApprovalRequest(_)
            | EventMsg::ElicitationRequest(_)
            | EventMsg::Error(_)
            | EventMsg::StreamError(_)
            | EventMsg::TaskComplete(_)
            | EventMsg::TurnAborted(_)
            | EventMsg::ShutdownComplete
    )
}

/// Check if an event indicates a tool is executing.
///
/// Tool events include command execution, MCP tool calls, patch applications,
/// and web searches.
///
/// # Arguments
///
/// * `event` - Reference to the event to check
///
/// # Returns
///
/// `true` if the event is related to tool execution.
pub fn is_tool_event(event: &Event) -> bool {
    matches!(
        event.msg,
        EventMsg::ExecCommandBegin(_)
            | EventMsg::ExecCommandOutputDelta(_)
            | EventMsg::ExecCommandEnd(_)
            | EventMsg::ExecApprovalRequest(_)
            | EventMsg::McpToolCallBegin(_)
            | EventMsg::McpToolCallEnd(_)
            | EventMsg::PatchApplyBegin(_)
            | EventMsg::PatchApplyEnd(_)
            | EventMsg::ApplyPatchApprovalRequest(_)
            | EventMsg::WebSearchBegin(_)
            | EventMsg::WebSearchEnd(_)
            | EventMsg::ViewImageToolCall(_)
    )
}

/// Check if an event is a session lifecycle event.
///
/// # Arguments
///
/// * `event` - Reference to the event to check
///
/// # Returns
///
/// `true` if the event relates to session lifecycle.
pub fn is_session_event(event: &Event) -> bool {
    matches!(
        event.msg,
        EventMsg::SessionConfigured(_)
            | EventMsg::TaskStarted(_)
            | EventMsg::TaskComplete(_)
            | EventMsg::TurnAborted(_)
            | EventMsg::ShutdownComplete
            | EventMsg::SessionForked(_)
            | EventMsg::SessionShared(_)
            | EventMsg::SessionUnshared(_)
    )
}

/// Check if an event is a message event.
///
/// # Arguments
///
/// * `event` - Reference to the event to check
///
/// # Returns
///
/// `true` if the event relates to messages.
pub fn is_message_event(event: &Event) -> bool {
    matches!(
        event.msg,
        EventMsg::UserMessage(_)
            | EventMsg::AgentMessage(_)
            | EventMsg::AgentMessageDelta(_)
            | EventMsg::AgentReasoning(_)
            | EventMsg::AgentReasoningDelta(_)
            | EventMsg::MessageWithPartsCreated(_)
            | EventMsg::MessageWithPartsCompleted(_)
            | EventMsg::PartDelta(_)
    )
}

/// Check if an event is an MCP-related event.
///
/// # Arguments
///
/// * `event` - Reference to the event to check
///
/// # Returns
///
/// `true` if the event relates to MCP servers or tools.
pub fn is_mcp_event(event: &Event) -> bool {
    matches!(
        event.msg,
        EventMsg::McpToolCallBegin(_)
            | EventMsg::McpToolCallEnd(_)
            | EventMsg::McpStartupUpdate(_)
            | EventMsg::McpStartupComplete(_)
            | EventMsg::McpListToolsResponse(_)
            | EventMsg::ElicitationRequest(_)
    )
}

// ============================================================================
// APPROVAL STATE BUILDER
// ============================================================================

/// Create an ApprovalState from an ExecApprovalRequest event.
///
/// This creates a fully-populated ApprovalState that can be used to display
/// an approval dialog in the TUI.
///
/// # Arguments
///
/// * `request` - The exec approval request event
///
/// # Returns
///
/// An ApprovalState configured for the command approval.
///
/// # Example
///
/// ```rust,ignore
/// if let EventMsg::ExecApprovalRequest(ref e) = event.msg {
///     let approval_state = create_approval_state(e);
///     app_state.request_approval(approval_state);
/// }
/// ```
pub fn create_approval_state(request: &ExecApprovalRequestEvent) -> ApprovalState {
    let tool_name = format_command(&request.command);
    let tool_args = serde_json::json!({
        "command": request.command,
        "cwd": request.cwd.display().to_string(),
        "call_id": request.call_id,
        "turn_id": request.turn_id,
    });
    let diff_preview = request
        .sandbox_assessment
        .as_ref()
        .map(|a| format!("Risk Level: {:?}\n\n{}", a.risk_level, a.explanation));

    ApprovalState {
        tool_call_id: request.call_id.clone(),
        tool_name,
        tool_args: tool_args.to_string(),
        tool_args_json: Some(tool_args),
        diff_preview,
        approval_mode: ApprovalMode::Ask,
    }
}

/// Create an ApprovalState from an ApplyPatchApprovalRequest event.
///
/// # Arguments
///
/// * `request` - The patch approval request event
///
/// # Returns
///
/// An ApprovalState configured for the patch approval.
pub fn create_patch_approval_state(request: &ApplyPatchApprovalRequestEvent) -> ApprovalState {
    let tool_name = format!(
        "Apply Patch ({} files, +{} -{} lines)",
        request.summary.total_files(),
        request.summary.lines_added,
        request.summary.lines_removed
    );
    let tool_args = serde_json::json!({
        "call_id": request.call_id,
        "turn_id": request.turn_id,
        "files": request.files.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
    });

    ApprovalState {
        tool_call_id: request.call_id.clone(),
        tool_name,
        tool_args: tool_args.to_string(),
        tool_args_json: Some(tool_args),
        diff_preview: Some(request.patch.clone()),
        approval_mode: ApprovalMode::Ask,
    }
}

// ============================================================================
// TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_protocol::{AskForApproval, ConversationId, SandboxPolicy};
    use std::path::PathBuf;

    fn make_event(msg: EventMsg) -> Event {
        Event {
            id: "test-123".to_string(),
            msg,
        }
    }

    #[test]
    fn test_adapt_task_started() {
        let event = make_event(EventMsg::TaskStarted(TaskStartedEvent {
            model_context_window: Some(100000),
        }));
        let result = adapt_event(event);
        assert!(matches!(result, Some(AppEvent::StreamingStarted)));
    }

    #[test]
    fn test_adapt_task_complete() {
        let event = make_event(EventMsg::TaskComplete(TaskCompleteEvent {
            last_agent_message: Some("Done!".to_string()),
        }));
        let result = adapt_event(event);
        assert!(matches!(result, Some(AppEvent::MessageReceived(_))));
    }

    #[test]
    fn test_adapt_agent_message_delta() {
        let event = make_event(EventMsg::AgentMessageDelta(AgentMessageDeltaEvent {
            delta: "Hello ".to_string(),
        }));
        let result = adapt_event(event);
        assert!(matches!(result, Some(AppEvent::StreamingChunk(s)) if s == "Hello "));
    }

    #[test]
    fn test_adapt_user_message() {
        let event = make_event(EventMsg::UserMessage(UserMessageEvent {
            id: Some("msg-1".to_string()),
            parent_id: None,
            message: "Hi there".to_string(),
            images: None,
        }));
        let result = adapt_event(event);
        assert!(
            matches!(result, Some(AppEvent::MessageReceived(m)) if m.role == MessageRole::User)
        );
    }

    #[test]
    fn test_adapt_error() {
        let event = make_event(EventMsg::Error(ErrorEvent {
            message: "Something went wrong".to_string(),
            cortex_error_info: None,
        }));
        let result = adapt_event(event);
        assert!(matches!(result, Some(AppEvent::Error(s)) if s == "Something went wrong"));
    }

    #[test]
    fn test_adapt_warning() {
        let event = make_event(EventMsg::Warning(WarningEvent {
            message: "Be careful".to_string(),
        }));
        let result = adapt_event(event);
        assert!(matches!(result, Some(AppEvent::Warning(s)) if s == "Be careful"));
    }

    #[test]
    fn test_adapt_exec_command_begin() {
        let event = make_event(EventMsg::ExecCommandBegin(ExecCommandBeginEvent {
            call_id: "call-1".to_string(),
            turn_id: "turn-1".to_string(),
            command: vec!["ls".to_string(), "-la".to_string()],
            cwd: PathBuf::from("/home/user"),
            parsed_cmd: vec![],
            source: cortex_protocol::ExecCommandSource::Agent,
            interaction_input: None,
            tool_name: None,
            tool_arguments: None,
        }));
        let result = adapt_event(event);
        assert!(matches!(result, Some(AppEvent::ToolStarted { name, .. }) if name == "shell"));
    }

    #[test]
    fn test_adapt_exec_approval_request() {
        let event = make_event(EventMsg::ExecApprovalRequest(ExecApprovalRequestEvent {
            call_id: "call-1".to_string(),
            turn_id: "turn-1".to_string(),
            command: vec!["rm".to_string(), "-rf".to_string(), "/tmp/test".to_string()],
            cwd: PathBuf::from("/home/user"),
            sandbox_assessment: None,
        }));
        let result = adapt_event(event);
        assert!(matches!(
            result,
            Some(AppEvent::ToolApprovalRequired { .. })
        ));
    }

    #[test]
    fn test_adapt_session_configured() {
        let event = make_event(EventMsg::SessionConfigured(Box::new(
            SessionConfiguredEvent {
                session_id: ConversationId::new(),
                parent_session_id: None,
                model: "claude-3".to_string(),
                model_provider_id: "anthropic".to_string(),
                approval_policy: AskForApproval::OnRequest,
                sandbox_policy: SandboxPolicy::default(),
                cwd: PathBuf::from("/home/user"),
                reasoning_effort: None,
                history_log_id: 1,
                history_entry_count: 0,
                initial_messages: None,
                rollout_path: PathBuf::from("/tmp/rollout"),
            },
        )));
        let result = adapt_event(event);
        assert!(matches!(result, Some(AppEvent::SessionCreated(_))));
    }

    #[test]
    fn test_adapt_events_batch() {
        let events = vec![
            make_event(EventMsg::TaskStarted(TaskStartedEvent {
                model_context_window: Some(100000),
            })),
            make_event(EventMsg::AgentMessageDelta(AgentMessageDeltaEvent {
                delta: "Hello".to_string(),
            })),
            make_event(EventMsg::Unknown), // Should be filtered out
        ];
        let results = adapt_events(events);
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn test_is_streaming_event() {
        let streaming = make_event(EventMsg::AgentMessageDelta(AgentMessageDeltaEvent {
            delta: "test".to_string(),
        }));
        assert!(is_streaming_event(&streaming));

        let non_streaming = make_event(EventMsg::TaskStarted(TaskStartedEvent {
            model_context_window: None,
        }));
        assert!(!is_streaming_event(&non_streaming));
    }

    #[test]
    fn test_is_high_priority_event() {
        let high = make_event(EventMsg::Error(ErrorEvent {
            message: "error".to_string(),
            cortex_error_info: None,
        }));
        assert!(is_high_priority_event(&high));

        let low = make_event(EventMsg::AgentMessageDelta(AgentMessageDeltaEvent {
            delta: "test".to_string(),
        }));
        assert!(!is_high_priority_event(&low));
    }

    #[test]
    fn test_is_tool_event() {
        let tool = make_event(EventMsg::ExecCommandBegin(ExecCommandBeginEvent {
            call_id: "1".to_string(),
            turn_id: "1".to_string(),
            command: vec!["ls".to_string()],
            cwd: PathBuf::from("/"),
            parsed_cmd: vec![],
            source: cortex_protocol::ExecCommandSource::Agent,
            interaction_input: None,
            tool_name: None,
            tool_arguments: None,
        }));
        assert!(is_tool_event(&tool));
    }

    #[test]
    fn test_parse_uuid_valid() {
        let valid = "550e8400-e29b-41d4-a716-446655440000";
        assert!(parse_uuid(valid).is_some());
    }

    #[test]
    fn test_parse_uuid_invalid() {
        let invalid = "not-a-uuid";
        assert!(parse_uuid(invalid).is_none());
    }

    #[test]
    fn test_format_command() {
        let cmd = vec!["ls".to_string(), "-la".to_string(), "/home".to_string()];
        assert_eq!(format_command(&cmd), "ls -la /home");
        assert_eq!(format_command(&[]), "unknown");
    }

    #[test]
    fn test_decode_output_chunk() {
        // Base64 for "Hello"
        let encoded = "SGVsbG8=";
        assert_eq!(decode_output_chunk(encoded), "Hello");

        // Invalid base64
        assert_eq!(decode_output_chunk("!!!invalid!!!"), "");
    }

    #[test]
    fn test_create_approval_state() {
        let request = ExecApprovalRequestEvent {
            call_id: "call-1".to_string(),
            turn_id: "turn-1".to_string(),
            command: vec!["rm".to_string(), "-rf".to_string()],
            cwd: PathBuf::from("/tmp"),
            sandbox_assessment: None,
        };
        let state = create_approval_state(&request);
        assert_eq!(state.tool_name, "rm -rf");
        assert_eq!(state.approval_mode, ApprovalMode::Ask);
    }

    #[test]
    fn test_is_session_event() {
        let session_event = make_event(EventMsg::TaskStarted(TaskStartedEvent {
            model_context_window: None,
        }));
        assert!(is_session_event(&session_event));

        let non_session = make_event(EventMsg::AgentMessageDelta(AgentMessageDeltaEvent {
            delta: "test".to_string(),
        }));
        assert!(!is_session_event(&non_session));
    }

    #[test]
    fn test_is_message_event() {
        let msg_event = make_event(EventMsg::UserMessage(UserMessageEvent {
            id: None,
            parent_id: None,
            message: "test".to_string(),
            images: None,
        }));
        assert!(is_message_event(&msg_event));
    }

    #[test]
    fn test_is_mcp_event() {
        let mcp_event = make_event(EventMsg::McpStartupComplete(
            cortex_protocol::McpStartupCompleteEvent::default(),
        ));
        assert!(is_mcp_event(&mcp_event));
    }
}
