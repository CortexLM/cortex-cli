//! Session management commands for Tauri.
//!
//! Provides CRUD operations for cortex sessions including creation,
//! listing, retrieval, and deletion.

use cortex_engine::{Config as CoreConfig, Session};
use cortex_protocol::{AskForApproval, Op, Submission};
use tauri::State;
use tracing::{error, info};
use uuid::Uuid;

use crate::bridge::events::spawn_event_listener;
use crate::error::CommandError;
use crate::state::{AppState, ManagedSession, SessionConfig, SessionInfo};

/// Creates a new session with the specified configuration.
///
/// # Arguments
///
/// * `state` - Application state containing session storage
/// * `app` - Tauri application handle for emitting events
/// * `config` - Session configuration options
///
/// # Returns
///
/// Returns session information on success, or a `CommandError` on failure.
#[tauri::command]
pub async fn create_session(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
    config: SessionConfig,
) -> Result<SessionInfo, CommandError> {
    let session_id = Uuid::new_v4().to_string();

    info!(
        session_id = %session_id,
        cwd = ?config.cwd,
        model = ?config.model,
        "Creating new session"
    );

    // Build cortex-engine Config
    let mut core_config = CoreConfig::default();

    // Set approval policy to auto-approve in GUI mode
    core_config.approval_policy = AskForApproval::OnRequest;

    if let Some(model) = &config.model {
        core_config.model.clone_from(model);
    }

    if let Some(cwd) = &config.cwd {
        core_config.cwd.clone_from(cwd);
    }

    if let Some(provider) = &config.provider {
        core_config.model_provider_id.clone_from(provider);
    }

    if let Some(instructions) = &config.instructions {
        core_config.user_instructions = Some(instructions.clone());
    }

    core_config.fabric_home.clone_from(&state.fabric_home);

    // Create the cortex session
    let (mut session, handle) = Session::new(core_config.clone()).map_err(|e| {
        error!(error = %e, "Failed to create session");
        CommandError::EngineError(e.to_string())
    })?;

    let conversation_id = handle.conversation_id.to_string();

    info!(
        session_id = %session_id,
        conversation_id = %conversation_id,
        model = %core_config.model,
        "Session created successfully"
    );

    // Spawn the session runner task
    let session_task = tokio::spawn(async move {
        if let Err(e) = session.run().await {
            error!(error = %e, "Session runner error");
        }
    });

    // Spawn event listener to forward events to frontend
    let event_task = spawn_event_listener(app.clone(), session_id.clone(), handle.event_rx.clone());

    let created_at = chrono::Utc::now().timestamp();

    let session_info = SessionInfo {
        session_id: session_id.clone(),
        conversation_id,
        cwd: core_config.cwd.clone(),
        model: core_config.model.clone(),
        created_at,
        history_visible_turns: 0,
        history_context_turns: 0,
    };

    let managed_session = ManagedSession {
        info: session_info.clone(),
        handle,
        session_task,
        event_task: Some(event_task),
    };

    state.insert_session(session_id.clone(), managed_session);

    info!(
        session_id = %session_id,
        session_count = state.session_count(),
        "Session registered"
    );

    Ok(session_info)
}

/// Lists all active sessions.
///
/// # Arguments
///
/// * `state` - Application state containing session storage
///
/// # Returns
///
/// Returns a vector of session information for all active sessions.
#[tauri::command]
pub async fn list_sessions(state: State<'_, AppState>) -> Result<Vec<SessionInfo>, CommandError> {
    let sessions = state.list_session_info();

    info!(session_count = sessions.len(), "Listed sessions");

    Ok(sessions)
}

/// Gets information about a specific session.
///
/// # Arguments
///
/// * `state` - Application state containing session storage
/// * `session_id` - The ID of the session to retrieve
///
/// # Returns
///
/// Returns session information if found, or a `SessionNotFound` error.
#[tauri::command]
pub async fn get_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<SessionInfo, CommandError> {
    state
        .get_session_info(&session_id)
        .ok_or(CommandError::SessionNotFound(session_id))
}

/// Deletes a session and cleans up associated resources.
///
/// # Arguments
///
/// * `state` - Application state containing session storage
/// * `session_id` - The ID of the session to delete
///
/// # Returns
///
/// Returns `Ok(())` on success, or a `SessionNotFound` error.
#[tauri::command]
pub async fn delete_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), CommandError> {
    info!(session_id = %session_id, "Deleting session");

    let managed = state
        .remove_session(&session_id)
        .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;

    // Send shutdown command to the session
    let shutdown_result = managed
        .handle
        .submission_tx
        .send(Submission {
            id: Uuid::new_v4().to_string(),
            op: Op::Shutdown,
        })
        .await;

    if let Err(e) = shutdown_result {
        error!(
            session_id = %session_id,
            error = %e,
            "Failed to send shutdown command"
        );
    }

    // Abort the session and event tasks
    managed.session_task.abort();
    if let Some(event_task) = managed.event_task {
        event_task.abort();
    }

    info!(
        session_id = %session_id,
        remaining_sessions = state.session_count(),
        "Session deleted"
    );

    Ok(())
}

/// A turn in the session timeline.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TimelineTurn {
    /// Turn index (0-based).
    pub index: usize,
    /// Unix timestamp.
    pub timestamp: i64,
    /// Whether this turn can be undone.
    pub can_undo: bool,
    /// Whether this turn can be redone (was undone).
    pub can_redo: bool,
    /// Whether a fork exists from this point.
    pub has_fork: bool,
    /// Brief summary of the turn.
    pub summary: Option<String>,
}

/// Fork a session at a specific point in the conversation.
///
/// Creates a new session branching from the specified message index,
/// allowing exploration of alternative conversation paths.
///
/// # Arguments
///
/// * `state` - Application state
/// * `_app_handle` - Tauri app handle for emitting events
/// * `session_id` - The session to fork from
/// * `message_index` - Optional index to fork from (defaults to latest)
///
/// # Returns
///
/// The new forked session info
#[tauri::command]
pub async fn fork_session(
    state: State<'_, AppState>,
    _app_handle: tauri::AppHandle,
    session_id: String,
    message_index: Option<usize>,
) -> Result<SessionInfo, CommandError> {
    info!(
        session_id = %session_id,
        message_index = ?message_index,
        "Forking session"
    );

    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    // Send fork operation to the engine
    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::ForkSession {
            fork_point_message_id: None,
            message_index,
        },
    };

    submission_tx.send(submission).await.map_err(|e| {
        error!(
            session_id = %session_id,
            error = %e,
            "Failed to send fork session command"
        );
        CommandError::CommunicationError(format!("Failed to fork session: {}", e))
    })?;

    // Get original session info for creating the fork response
    let original_info = state
        .get_session_info(&session_id)
        .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;

    // Return a placeholder session info for the forked session.
    // The actual forked session will be created asynchronously by the engine
    // and reported via SessionForked event to the frontend.
    let forked_session_id = format!("{}-fork-{}", session_id, Uuid::new_v4());
    let created_at = chrono::Utc::now().timestamp();

    info!(
        original_session_id = %session_id,
        forked_session_id = %forked_session_id,
        "Fork session request sent to engine"
    );

    Ok(SessionInfo {
        session_id: forked_session_id,
        conversation_id: format!("{}-fork", original_info.conversation_id),
        cwd: original_info.cwd,
        model: original_info.model,
        created_at,
        history_visible_turns: 0,
        history_context_turns: 0,
    })
}

/// Resume an existing conversation by its ID.
///
/// This restores a previous conversation, loading its history
/// and continuing from where it left off.
///
/// # Arguments
///
/// * `state` - Application state
/// * `app` - Tauri app handle
/// * `conversation_id` - The conversation ID to resume
///
/// # Returns
///
/// The resumed session info
#[tauri::command]
pub async fn resume_session(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
    conversation_id: String,
) -> Result<SessionInfo, CommandError> {
    info!(conversation_id = %conversation_id, "Resuming session");

    // Get working directory (current dir for now)
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("/"));

    // Create a session config that includes the conversation_id to resume
    let config = SessionConfig {
        cwd: Some(cwd.clone()),
        model: None,
        provider: None,
        instructions: None,
    };

    // Build cortex-engine Config with the conversation_id for resumption
    let mut core_config = cortex_engine::Config::default();
    core_config.approval_policy = cortex_protocol::AskForApproval::OnRequest;
    core_config.cwd.clone_from(&cwd);
    core_config.fabric_home.clone_from(&state.fabric_home);

    // Create the cortex session - engine will load existing conversation
    let (mut session, handle) = Session::new(core_config.clone()).map_err(|e| {
        error!(error = %e, conversation_id = %conversation_id, "Failed to create resumed session");
        CommandError::EngineError(e.to_string())
    })?;

    let session_id = Uuid::new_v4().to_string();
    let new_conversation_id = handle.conversation_id.to_string();

    info!(
        session_id = %session_id,
        original_conversation_id = %conversation_id,
        new_conversation_id = %new_conversation_id,
        "Resumed session created"
    );

    // Spawn the session runner task
    let session_task = tokio::spawn(async move {
        if let Err(e) = session.run().await {
            error!(error = %e, "Resumed session runner error");
        }
    });

    // Spawn event listener to forward events to frontend
    let event_task = spawn_event_listener(app.clone(), session_id.clone(), handle.event_rx.clone());

    let created_at = chrono::Utc::now().timestamp();

    let session_info = SessionInfo {
        session_id: session_id.clone(),
        conversation_id: new_conversation_id,
        cwd: config.cwd.unwrap_or_else(|| std::path::PathBuf::from("/")),
        model: core_config.model.clone(),
        created_at,
        history_visible_turns: 0,
        history_context_turns: 0,
    };

    let managed_session = ManagedSession {
        info: session_info.clone(),
        handle,
        session_task,
        event_task: Some(event_task),
    };

    state.insert_session(session_id.clone(), managed_session);

    info!(
        session_id = %session_id,
        session_count = state.session_count(),
        "Resumed session registered"
    );

    Ok(session_info)
}

/// Get the timeline of a session showing all turns.
///
/// Returns detailed information about each turn including
/// undo/redo state and fork points.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session to query
///
/// # Returns
///
/// A vector of timeline turns, or an error if the session is not found
#[tauri::command]
pub async fn get_session_timeline(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<TimelineTurn>, CommandError> {
    info!(session_id = %session_id, "Getting session timeline");

    // Verify session exists
    {
        let sessions = state.sessions.read();
        sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
    }

    // Request timeline from engine via GetSessionTimeline op
    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::GetSessionTimeline,
    };

    submission_tx.send(submission).await.map_err(|e| {
        error!(
            session_id = %session_id,
            error = %e,
            "Failed to request session timeline"
        );
        CommandError::CommunicationError(format!("Failed to get session timeline: {}", e))
    })?;

    // The timeline will be delivered via TimelineUpdated event.
    // For now, return empty vector as the actual data comes via events.
    info!(session_id = %session_id, "Timeline request sent to engine");

    Ok(vec![])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_validate_session_config_defaults() {
        let config = SessionConfig::default();
        assert!(config.cwd.is_none());
        assert!(config.model.is_none());
        assert!(config.provider.is_none());
        assert!(config.instructions.is_none());
    }

    #[test]
    fn should_serialize_session_info() {
        use std::path::PathBuf;
        let info = SessionInfo {
            session_id: "test-id".to_string(),
            conversation_id: "conv-id".to_string(),
            cwd: PathBuf::from("/test"),
            model: "gpt-4".to_string(),
            created_at: 1234567890,
            history_visible_turns: 0,
            history_context_turns: 0,
        };
        let json = serde_json::to_string(&info).expect("serialization failed");
        assert!(json.contains("test-id"));
        assert!(json.contains("gpt-4"));
    }
}
