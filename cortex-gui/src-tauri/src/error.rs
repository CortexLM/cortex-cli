//! Error types for Tauri commands.
//!
//! Provides structured error handling for all GUI commands with proper
//! serialization for IPC communication.

use serde::Serialize;
use thiserror::Error;

/// Errors that can occur during command execution.
#[derive(Debug, Error, Serialize, Clone)]
#[serde(tag = "type", content = "data")]
pub enum CommandError {
    /// The requested session was not found.
    #[error("Session not found: {0}")]
    SessionNotFound(String),

    /// An error occurred in the cortex engine.
    #[error("Engine error: {0}")]
    EngineError(String),

    /// The resource already exists.
    #[error("Already exists: {0}")]
    AlreadyExists(String),

    /// Invalid input was provided.
    #[error("Invalid input: {0}")]
    InvalidInput(String),

    /// Failed to send a message to the session.
    #[error("Communication error: {0}")]
    CommunicationError(String),

    /// The session is not in the expected state.
    #[error("Invalid session state: {0}")]
    InvalidState(String),

    /// Validation error for input data.
    #[error("Validation error: {0}")]
    ValidationError(String),
}

// Note: Tauri provides a blanket impl From<T: Serialize> for InvokeError,
// so CommandError automatically converts to InvokeError via Serialize.

impl From<cortex_engine::CortexError> for CommandError {
    fn from(error: cortex_engine::CortexError) -> Self {
        CommandError::EngineError(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_display_session_not_found_error() {
        let error = CommandError::SessionNotFound("test-id".to_string());
        assert!(error.to_string().contains("Session not found"));
        assert!(error.to_string().contains("test-id"));
    }

    #[test]
    fn should_serialize_command_error_to_json() {
        let error = CommandError::EngineError("test error".to_string());
        let json = serde_json::to_string(&error).expect("serialization failed");
        assert!(json.contains("engine_error") || json.contains("EngineError"));
    }

    #[test]
    fn should_display_error_message() {
        let error = CommandError::InvalidInput("bad input".to_string());
        assert_eq!(error.to_string(), "Invalid input: bad input");
    }
}
