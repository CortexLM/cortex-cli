//! Context management commands for Tauri.
//!
//! Provides commands for undo, redo, and context compaction.

use cortex_protocol::{Op, Submission};
use tauri::State;
use tracing::info;
use uuid::Uuid;

use crate::error::CommandError;
use crate::state::AppState;

/// Undo the last turn in a session.
///
/// This restores the session state to before the last agent turn,
/// including reverting any file changes made by tools.
///
/// # Arguments
///
/// * `state` - Application state containing session storage
/// * `session_id` - The ID of the session to undo
///
/// # Events Emitted
///
/// - `UndoStarted` - When undo begins
/// - `UndoCompleted` - When undo finishes successfully
#[tauri::command]
pub async fn undo_turn(state: State<'_, AppState>, session_id: String) -> Result<(), CommandError> {
    info!(session_id = %session_id, "Undoing last turn");

    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::Undo,
    };

    submission_tx.send(submission).await.map_err(|e| {
        tracing::warn!(session_id = %session_id, error = %e, "Failed to send undo");
        CommandError::CommunicationError(format!("Failed to send undo: {}", e))
    })?;

    info!(session_id = %session_id, "Undo request sent");
    Ok(())
}

/// Redo a previously undone turn.
///
/// This re-applies the last undone turn, restoring the session state
/// and any file changes that were reverted.
///
/// # Arguments
///
/// * `state` - Application state containing session storage
/// * `session_id` - The ID of the session to redo
///
/// # Events Emitted
///
/// - `RedoStarted` - When redo begins
/// - `RedoCompleted` - When redo finishes successfully
#[tauri::command]
pub async fn redo_turn(state: State<'_, AppState>, session_id: String) -> Result<(), CommandError> {
    info!(session_id = %session_id, "Redoing turn");

    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::Redo,
    };

    submission_tx.send(submission).await.map_err(|e| {
        tracing::warn!(session_id = %session_id, error = %e, "Failed to send redo");
        CommandError::CommunicationError(format!("Failed to send redo: {}", e))
    })?;

    info!(session_id = %session_id, "Redo request sent");
    Ok(())
}

/// Compact the context window of a session.
///
/// When the context window approaches its token limit, this command
/// summarizes older messages to free up space while preserving
/// important context.
///
/// # Arguments
///
/// * `state` - Application state containing session storage
/// * `session_id` - The ID of the session to compact
///
/// # Events Emitted
///
/// - Events related to compaction progress
#[tauri::command]
pub async fn compact_context(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), CommandError> {
    info!(session_id = %session_id, "Compacting context");

    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::Compact,
    };

    submission_tx.send(submission).await.map_err(|e| {
        tracing::warn!(session_id = %session_id, error = %e, "Failed to send compact");
        CommandError::CommunicationError(format!("Failed to send compact: {}", e))
    })?;

    info!(session_id = %session_id, "Compact request sent");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_create_undo_submission() {
        let submission = Submission {
            id: Uuid::new_v4().to_string(),
            op: Op::Undo,
        };
        matches!(submission.op, Op::Undo);
    }

    #[test]
    fn should_create_redo_submission() {
        let submission = Submission {
            id: Uuid::new_v4().to_string(),
            op: Op::Redo,
        };
        matches!(submission.op, Op::Redo);
    }

    #[test]
    fn should_create_compact_submission() {
        let submission = Submission {
            id: Uuid::new_v4().to_string(),
            op: Op::Compact,
        };
        matches!(submission.op, Op::Compact);
    }
}
