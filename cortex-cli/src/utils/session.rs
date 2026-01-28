//! Session ID resolution and validation utilities.
//!
//! Provides unified session ID handling across all CLI commands,
//! supporting both full UUIDs and 8-character short IDs.

use std::path::Path;

use cortex_engine::{list_sessions, rollout::get_rollout_path};
use cortex_protocol::ConversationId;
use thiserror::Error;

/// Errors that can occur during session ID resolution.
#[derive(Debug, Error)]
pub enum SessionIdError {
    /// Session ID is empty.
    #[error(
        "Session ID cannot be empty. Use 'cortex sessions' to list available sessions, or 'cortex run -c' to continue the last session."
    )]
    Empty,

    /// Session ID contains invalid characters.
    #[error(
        "Invalid session ID format. Session IDs must contain only alphanumeric characters, hyphens, and underscores. Example: 'my-session-123' or '550e8400-e29b-41d4-a716-446655440000'"
    )]
    InvalidCharacters,

    /// No session found with the given ID or prefix.
    #[error(
        "No session found with ID prefix '{0}'. Use 'cortex sessions' to list available sessions."
    )]
    NotFound(String),

    /// Multiple sessions match the given prefix.
    #[error(
        "Ambiguous session ID prefix '{0}' matches {1} sessions. Please provide more characters or use the full UUID."
    )]
    Ambiguous(String, usize),

    /// Invalid UUID format.
    #[error(
        "Invalid session ID: '{0}'. Expected a full UUID (e.g., '550e8400-e29b-41d4-a716-446655440000') or an 8-character prefix."
    )]
    InvalidFormat(String),

    /// Session file does not exist.
    #[error(
        "Session not found: '{0}'. The session may have been deleted. Use 'cortex sessions' to list available sessions."
    )]
    SessionNotFound(String),

    /// Error listing sessions.
    #[error("Failed to list sessions: {0}")]
    ListError(String),
}

/// Resolve and validate a session ID, supporting both full UUID and 8-char short IDs.
///
/// This function provides unified session ID resolution across all CLI commands.
/// It handles:
/// - Full UUID format (e.g., "550e8400-e29b-41d4-a716-446655440000")
/// - Short 8-character prefixes (e.g., "550e8400")
/// - Validation that the session exists
///
/// # Arguments
/// * `session_id` - The session ID to resolve (full UUID or 8-char prefix)
/// * `cortex_home` - Path to the cortex home directory
///
/// # Returns
/// The full `ConversationId` if the session exists, or an error.
///
/// # Examples
/// ```ignore
/// let id = resolve_session_id("550e8400", &cortex_home)?;
/// let id = resolve_session_id("550e8400-e29b-41d4-a716-446655440000", &cortex_home)?;
/// ```
pub fn resolve_session_id(
    session_id: &str,
    cortex_home: &Path,
) -> Result<ConversationId, SessionIdError> {
    let cortex_home = cortex_home.to_path_buf();
    // Check for empty session ID first
    if session_id.is_empty() {
        return Err(SessionIdError::Empty);
    }

    // Validate session ID format - must contain only alphanumeric, hyphens, and underscores
    if !session_id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(SessionIdError::InvalidCharacters);
    }

    // Try to parse as full UUID first
    let conversation_id: ConversationId = match session_id.parse() {
        Ok(id) => id,
        Err(_) => {
            // If parsing failed, check if it's a short ID (8 chars)
            if session_id.len() == 8 {
                // Try to find a session with matching prefix
                let sessions = list_sessions(&cortex_home)
                    .map_err(|e| SessionIdError::ListError(e.to_string()))?;

                let matching: Vec<_> = sessions
                    .iter()
                    .filter(|s| s.id.starts_with(session_id))
                    .collect();

                match matching.len() {
                    0 => return Err(SessionIdError::NotFound(session_id.to_string())),
                    1 => matching[0]
                        .id
                        .parse()
                        .map_err(|_| SessionIdError::InvalidFormat(session_id.to_string()))?,
                    n => return Err(SessionIdError::Ambiguous(session_id.to_string(), n)),
                }
            } else {
                return Err(SessionIdError::InvalidFormat(session_id.to_string()));
            }
        }
    };

    // Verify the session exists by checking if the rollout file exists
    let rollout_path = get_rollout_path(&cortex_home, &conversation_id);
    if !rollout_path.exists() {
        return Err(SessionIdError::SessionNotFound(session_id.to_string()));
    }

    Ok(conversation_id)
}

/// Get the most recent session from the cortex home directory.
///
/// # Arguments
/// * `cortex_home` - Path to the cortex home directory
///
/// # Returns
/// The most recent session ID, or None if no sessions exist.
pub fn get_most_recent_session(cortex_home: &Path) -> Option<String> {
    let path_buf = cortex_home.to_path_buf();
    list_sessions(&path_buf)
        .ok()
        .and_then(|sessions| sessions.first().map(|s| s.id.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_empty_session_id() {
        let home = PathBuf::from("/nonexistent");
        let result = resolve_session_id("", &home);
        assert!(matches!(result, Err(SessionIdError::Empty)));
    }

    #[test]
    fn test_invalid_characters() {
        let home = PathBuf::from("/nonexistent");
        let result = resolve_session_id("session id!", &home);
        assert!(matches!(result, Err(SessionIdError::InvalidCharacters)));
    }
}
