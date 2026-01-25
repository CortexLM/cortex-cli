//! Event streaming from cortex engine to Tauri frontend.
//!
//! This module handles forwarding cortex protocol events to the Tauri
//! event system for consumption by the frontend.

use async_channel::Receiver;
use cortex_protocol::{Event, EventMsg};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tracing::{debug, error, warn};

/// Event payload sent to the frontend.
///
/// Wraps the cortex protocol event with session context for routing.
#[derive(Debug, Clone, Serialize)]
pub struct GuiEvent {
    /// The session ID this event belongs to.
    pub session_id: String,
    /// The event type as a string for filtering.
    pub event_type: String,
    /// The full event payload.
    pub payload: Event,
}

/// Spawns a background task that listens for events from a session
/// and emits them to the Tauri frontend.
///
/// Events are emitted on two channels:
/// - `agent-event-{session_id}`: Session-specific events
/// - `agent-event`: Global event channel for all sessions
///
/// # Arguments
///
/// * `app` - Tauri application handle for emitting events
/// * `session_id` - The session ID for event routing
/// * `event_rx` - Receiver for cortex protocol events
///
/// # Returns
///
/// Returns a `JoinHandle` for the spawned task.
pub fn spawn_event_listener(
    app: AppHandle,
    session_id: String,
    event_rx: Receiver<Event>,
) -> tokio::task::JoinHandle<()> {
    let sid = session_id.clone();

    tokio::spawn(async move {
        debug!(session_id = %sid, "Event listener started");

        while let Ok(event) = event_rx.recv().await {
            let event_type = get_event_type_name(&event.msg);

            // Create wrapped event
            let gui_event = GuiEvent {
                session_id: sid.clone(),
                event_type: event_type.clone(),
                payload: event.clone(),
            };

            // Emit to session-specific channel
            let session_channel = format!("agent-event-{}", sid);
            if let Err(e) = app.emit(&session_channel, &gui_event) {
                warn!(
                    session_id = %sid,
                    channel = %session_channel,
                    error = %e,
                    "Failed to emit session event"
                );
            }

            // Emit to global agent event channel
            if let Err(e) = app.emit("agent-event", &gui_event) {
                warn!(
                    session_id = %sid,
                    error = %e,
                    "Failed to emit global event"
                );
            }

            // Log specific events for debugging
            log_event(&sid, &event.msg);

            // Check for terminal events
            if matches!(event.msg, EventMsg::ShutdownComplete) {
                debug!(session_id = %sid, "Session shutdown, stopping event listener");
                break;
            }
        }

        debug!(session_id = %sid, "Event listener finished");
    })
}

/// Gets a string representation of the event type for filtering.
fn get_event_type_name(msg: &EventMsg) -> String {
    match msg {
        EventMsg::SessionConfigured(_) => "session_configured".to_string(),
        EventMsg::TaskStarted(_) => "task_started".to_string(),
        EventMsg::TaskComplete(_) => "task_complete".to_string(),
        EventMsg::TurnAborted(_) => "turn_aborted".to_string(),
        EventMsg::ShutdownComplete => "shutdown_complete".to_string(),
        EventMsg::AgentMessage(_) => "agent_message".to_string(),
        EventMsg::AgentMessageDelta(_) => "agent_message_delta".to_string(),
        EventMsg::UserMessage(_) => "user_message".to_string(),
        EventMsg::AgentReasoning(_) => "agent_reasoning".to_string(),
        EventMsg::AgentReasoningDelta(_) => "agent_reasoning_delta".to_string(),
        EventMsg::ExecCommandBegin(_) => "exec_command_begin".to_string(),
        EventMsg::ExecCommandOutputDelta(_) => "exec_command_output_delta".to_string(),
        EventMsg::ExecCommandEnd(_) => "exec_command_end".to_string(),
        EventMsg::ExecApprovalRequest(_) => "exec_approval_request".to_string(),
        EventMsg::TokenCount(_) => "token_count".to_string(),
        EventMsg::Error(_) => "error".to_string(),
        EventMsg::Warning(_) => "warning".to_string(),
        EventMsg::PatchApplyBegin(_) => "patch_apply_begin".to_string(),
        EventMsg::PatchApplyEnd(_) => "patch_apply_end".to_string(),
        EventMsg::UndoStarted(_) => "undo_started".to_string(),
        EventMsg::UndoCompleted(_) => "undo_completed".to_string(),
        EventMsg::RedoStarted(_) => "redo_started".to_string(),
        EventMsg::RedoCompleted(_) => "redo_completed".to_string(),
        EventMsg::SessionShared(_) => "session_shared".to_string(),
        EventMsg::SessionUnshared(_) => "session_unshared".to_string(),
        EventMsg::TurnDiff(_) => "turn_diff".to_string(),
        _ => "unknown".to_string(),
    }
}

/// Logs specific events for debugging purposes.
fn log_event(session_id: &str, msg: &EventMsg) {
    match msg {
        EventMsg::TaskStarted(_) => {
            debug!(session_id = %session_id, "Task started");
        }
        EventMsg::TaskComplete(e) => {
            debug!(
                session_id = %session_id,
                has_message = e.last_agent_message.is_some(),
                "Task completed"
            );
        }
        EventMsg::ExecCommandBegin(e) => {
            debug!(
                session_id = %session_id,
                command = ?e.command,
                "Command execution started"
            );
        }
        EventMsg::ExecCommandEnd(e) => {
            debug!(
                session_id = %session_id,
                exit_code = e.exit_code,
                duration_ms = e.duration_ms,
                "Command execution ended"
            );
        }
        EventMsg::ExecApprovalRequest(e) => {
            debug!(
                session_id = %session_id,
                call_id = %e.call_id,
                command = ?e.command,
                "Approval requested"
            );
        }
        EventMsg::Error(e) => {
            error!(
                session_id = %session_id,
                message = %e.message,
                "Error event"
            );
        }
        EventMsg::Warning(e) => {
            warn!(
                session_id = %session_id,
                message = %e.message,
                "Warning event"
            );
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_protocol::TaskStartedEvent;

    #[test]
    fn should_get_event_type_name_for_task_started() {
        let msg = EventMsg::TaskStarted(TaskStartedEvent {
            model_context_window: Some(128000),
        });
        assert_eq!(get_event_type_name(&msg), "task_started");
    }

    #[test]
    fn should_get_event_type_name_for_unknown() {
        let msg = EventMsg::Unknown;
        assert_eq!(get_event_type_name(&msg), "unknown");
    }

    #[test]
    fn should_serialize_gui_event() {
        let event = Event {
            id: "turn-1".to_string(),
            msg: EventMsg::TaskStarted(TaskStartedEvent {
                model_context_window: Some(128000),
            }),
        };
        let gui_event = GuiEvent {
            session_id: "test-session".to_string(),
            event_type: "task_started".to_string(),
            payload: event,
        };
        let json = serde_json::to_string(&gui_event).expect("serialization failed");
        assert!(json.contains("test-session"));
        assert!(json.contains("task_started"));
    }
}
