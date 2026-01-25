//! Application state management for the Cortex GUI.
//!
//! Provides thread-safe state management for sessions and application lifecycle.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use cortex_engine::SessionHandle;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

/// Session configuration for creating new sessions.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SessionConfig {
    /// Working directory for the session.
    #[serde(default)]
    pub cwd: Option<PathBuf>,

    /// Model to use for the session.
    #[serde(default)]
    pub model: Option<String>,

    /// Model provider identifier.
    #[serde(default)]
    pub provider: Option<String>,

    /// User-provided instructions for the session.
    #[serde(default)]
    pub instructions: Option<String>,
}

/// Information about an active session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionInfo {
    /// Unique session identifier.
    pub session_id: String,

    /// Conversation ID from the cortex engine.
    pub conversation_id: String,

    /// Working directory for the session.
    pub cwd: PathBuf,

    /// Model being used.
    pub model: String,

    /// Creation timestamp (Unix epoch seconds).
    pub created_at: i64,

    /// Number of visible turns in history.
    #[serde(default)]
    pub history_visible_turns: usize,

    /// Number of context turns in history.
    #[serde(default)]
    pub history_context_turns: usize,
}

/// Internal representation of a managed session.
pub struct ManagedSession {
    /// Session information for external display.
    pub info: SessionInfo,

    /// Handle for interacting with the session.
    pub handle: SessionHandle,

    /// Task handle for the session runner.
    pub session_task: tokio::task::JoinHandle<()>,

    /// Task handle for the event forwarder.
    pub event_task: Option<tokio::task::JoinHandle<()>>,
}

impl std::fmt::Debug for ManagedSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ManagedSession")
            .field("info", &self.info)
            .finish()
    }
}

/// Application state shared across all commands.
pub struct AppState {
    /// Active sessions mapped by session ID.
    pub sessions: Arc<RwLock<HashMap<String, ManagedSession>>>,

    /// Flag indicating if the application has completed initialization.
    pub initialized: Arc<RwLock<bool>>,

    /// Default fabric home directory.
    pub fabric_home: PathBuf,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl AppState {
    /// Creates a new application state instance.
    #[must_use]
    pub fn new() -> Self {
        let fabric_home = dirs::home_dir()
            .map(|h| h.join(".fabric"))
            .unwrap_or_else(|| PathBuf::from(".fabric"));

        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            initialized: Arc::new(RwLock::new(false)),
            fabric_home,
        }
    }

    /// Creates a new application state with a custom fabric home directory.
    #[must_use]
    pub fn with_fabric_home(fabric_home: PathBuf) -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            initialized: Arc::new(RwLock::new(false)),
            fabric_home,
        }
    }

    /// Marks the application as initialized.
    pub fn set_initialized(&self) {
        let mut guard = self.initialized.write();
        *guard = true;
    }

    /// Returns whether the application has been initialized.
    #[must_use]
    pub fn is_initialized(&self) -> bool {
        *self.initialized.read()
    }

    /// Returns the number of active sessions.
    #[must_use]
    pub fn session_count(&self) -> usize {
        self.sessions.read().len()
    }

    /// Checks if a session exists.
    #[must_use]
    pub fn has_session(&self, session_id: &str) -> bool {
        self.sessions.read().contains_key(session_id)
    }

    /// Inserts a new managed session.
    pub fn insert_session(&self, session_id: String, session: ManagedSession) {
        self.sessions.write().insert(session_id, session);
    }

    /// Removes a session and returns it if it existed.
    pub fn remove_session(&self, session_id: &str) -> Option<ManagedSession> {
        self.sessions.write().remove(session_id)
    }

    /// Gets session info for a specific session.
    #[must_use]
    pub fn get_session_info(&self, session_id: &str) -> Option<SessionInfo> {
        self.sessions.read().get(session_id).map(|s| s.info.clone())
    }

    /// Lists all session info.
    #[must_use]
    pub fn list_session_info(&self) -> Vec<SessionInfo> {
        self.sessions
            .read()
            .values()
            .map(|s| s.info.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_create_app_state_uninitialized() {
        let state = AppState::new();
        assert!(!state.is_initialized());
    }

    #[test]
    fn should_mark_app_state_as_initialized() {
        let state = AppState::new();
        state.set_initialized();
        assert!(state.is_initialized());
    }

    #[test]
    fn should_track_session_count() {
        let state = AppState::new();
        assert_eq!(state.session_count(), 0);
    }

    #[test]
    fn should_check_session_existence() {
        let state = AppState::new();
        assert!(!state.has_session("test-id"));
    }

    #[test]
    fn should_serialize_session_config() {
        let config = SessionConfig {
            cwd: Some(PathBuf::from("/test")),
            model: Some("gpt-4".to_string()),
            provider: None,
            instructions: None,
        };
        let json = serde_json::to_string(&config).expect("serialization failed");
        assert!(json.contains("/test"));
    }

    #[test]
    fn should_deserialize_session_config() {
        let json = r#"{"cwd": "/test", "model": "gpt-4"}"#;
        let config: SessionConfig = serde_json::from_str(json).expect("deserialization failed");
        assert_eq!(config.cwd, Some(PathBuf::from("/test")));
        assert_eq!(config.model, Some("gpt-4".to_string()));
    }
}
