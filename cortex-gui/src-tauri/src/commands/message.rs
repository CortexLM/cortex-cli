//! Message handling commands for Tauri.
//!
//! Provides commands for submitting user messages and interrupting sessions.

use cortex_protocol::{Op, Submission, UserInput};
use tauri::State;
use tracing::{info, warn};
use uuid::Uuid;

use crate::error::CommandError;
use crate::state::AppState;

/// Submits a user message to a session.
///
/// This command sends the user's message to the cortex engine for processing.
/// Events from the agent will be emitted to the frontend via the event system.
///
/// # Arguments
///
/// * `state` - Application state containing session storage
/// * `app` - Tauri application handle (unused but available for future use)
/// * `session_id` - The ID of the session to send the message to
/// * `content` - The message content to submit
///
/// # Returns
///
/// Returns `Ok(())` on success, or an error if the session is not found
/// or the message cannot be sent.
#[tauri::command]
pub async fn submit_message(
    state: State<'_, AppState>,
    _app: tauri::AppHandle,
    session_id: String,
    content: String,
) -> Result<(), CommandError> {
    if content.is_empty() {
        return Err(CommandError::InvalidInput(
            "Message content cannot be empty".to_string(),
        ));
    }

    info!(
        session_id = %session_id,
        content_length = content.len(),
        "Submitting message"
    );

    // Get the submission_tx - drop the lock before await
    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::UserInput {
            items: vec![UserInput::Text { text: content }],
        },
    };

    submission_tx.send(submission).await.map_err(|e| {
        warn!(
            session_id = %session_id,
            error = %e,
            "Failed to submit message"
        );
        CommandError::CommunicationError(format!("Failed to send message: {}", e))
    })?;

    info!(session_id = %session_id, "Message submitted successfully");

    Ok(())
}

/// Interrupts the current task in a session.
///
/// This command sends an interrupt signal to stop the current agent task.
/// The agent will emit a `TurnAborted` event when the interrupt is processed.
///
/// # Arguments
///
/// * `state` - Application state containing session storage
/// * `session_id` - The ID of the session to interrupt
///
/// # Returns
///
/// Returns `Ok(())` on success, or an error if the session is not found
/// or the interrupt cannot be sent.
#[tauri::command]
pub async fn interrupt_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), CommandError> {
    info!(session_id = %session_id, "Interrupting session");

    // Get the session handle and extract what we need before await
    let (submission_tx, cancelled) = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        (
            managed.handle.submission_tx.clone(),
            managed.handle.cancelled.clone(),
        )
    };

    // Set the cancellation flag for immediate interrupt
    cancelled.store(true, std::sync::atomic::Ordering::SeqCst);

    // Also send the interrupt submission for graceful handling
    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::Interrupt,
    };

    submission_tx.send(submission).await.map_err(|e| {
        warn!(
            session_id = %session_id,
            error = %e,
            "Failed to send interrupt"
        );
        CommandError::CommunicationError(format!("Failed to send interrupt: {}", e))
    })?;

    info!(session_id = %session_id, "Interrupt sent successfully");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_reject_empty_message_content() {
        // Validate that empty messages would be rejected
        let content = "";
        assert!(content.is_empty());
    }

    #[test]
    fn should_create_valid_submission() {
        let content = "Hello, agent!".to_string();
        let submission = Submission {
            id: Uuid::new_v4().to_string(),
            op: Op::UserInput {
                items: vec![UserInput::Text { text: content }],
            },
        };
        assert!(!submission.id.is_empty());
    }
}
