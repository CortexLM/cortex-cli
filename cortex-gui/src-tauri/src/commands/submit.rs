//! Generic submission command for Tauri.
//!
//! This single command allows sending ANY operation from the protocol
//! to the cortex engine, enabling full feature parity with the CLI.

use cortex_protocol::Submission;
use tauri::State;
use tracing::info;

use crate::error::CommandError;
use crate::state::AppState;

/// Submit any operation to a session.
///
/// This is the primary command for all agent interactions. It accepts
/// a `Submission` which contains an `Op` that can be any of the 25+
/// operation types defined in cortex-protocol.
///
/// # Arguments
///
/// * `state` - Application state containing session storage
/// * `session_id` - The ID of the session to send the operation to
/// * `submission` - The submission containing the operation to execute
///
/// # Returns
///
/// Returns `Ok(())` on success, or an error if the session is not found
/// or the submission cannot be sent.
///
/// # Supported Operations
///
/// - `UserInput` - Send user message
/// - `UserTurn` - Full turn with context
/// - `Interrupt` - Stop current task
/// - `Undo` / `Redo` - Undo/redo turns
/// - `Compact` - Compact context
/// - `ForkSession` - Fork conversation
/// - `ExecApproval` / `PatchApproval` - Tool approvals
/// - `ReloadMcpServers` / `EnableMcpServer` / `DisableMcpServer` - MCP management
/// - `SwitchAgent` - Change active agent
/// - `Share` / `Unshare` - Session sharing
/// - And more...
#[tauri::command]
pub async fn submit(
    state: State<'_, AppState>,
    session_id: String,
    submission: Submission,
) -> Result<(), CommandError> {
    info!(
        session_id = %session_id,
        op_type = ?std::mem::discriminant(&submission.op),
        submission_id = %submission.id,
        "Processing submission"
    );

    // Get the submission_tx - drop the lock before await
    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    submission_tx.send(submission).await.map_err(|e| {
        tracing::warn!(
            session_id = %session_id,
            error = %e,
            "Failed to send submission"
        );
        CommandError::CommunicationError(format!("Failed to send submission: {}", e))
    })?;

    info!(session_id = %session_id, "Submission sent successfully");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_protocol::Op;

    #[test]
    fn should_create_interrupt_submission() {
        let submission = Submission {
            id: "test-id".to_string(),
            op: Op::Interrupt,
        };
        assert_eq!(submission.id, "test-id");
    }
}
