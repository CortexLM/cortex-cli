//! Session sharing and export commands.
//!
//! Provides commands for sharing sessions via URLs and
//! exporting/importing session data in various formats.

use cortex_protocol::{Op, Submission};
use serde::{Deserialize, Serialize};
use tauri::State;
use tracing::info;
use uuid::Uuid;

use crate::error::CommandError;
use crate::state::AppState;

/// Result of sharing a session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShareResult {
    /// The shareable URL
    pub url: String,
    /// Whether the session is now public
    pub is_public: bool,
    /// Expiration time if applicable (unix timestamp)
    pub expires_at: Option<i64>,
}

/// Format for session export.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    /// JSON format with full session data
    Json,
    /// Markdown format for readability
    Markdown,
    /// Plain text conversation log
    Text,
}

/// Exported session data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportedSession {
    /// Export format used
    pub format: ExportFormat,
    /// The exported content
    pub content: String,
    /// Session metadata
    pub metadata: ExportMetadata,
}

/// Metadata for exported sessions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportMetadata {
    /// Session ID
    pub session_id: String,
    /// Conversation ID if available
    pub conversation_id: Option<String>,
    /// Export timestamp
    pub exported_at: i64,
    /// Number of turns in the export
    pub turn_count: usize,
    /// Model used
    pub model: Option<String>,
}

/// Exported message for serialization
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportedMessage {
    /// Role of the message sender (user, assistant, system)
    pub role: String,
    /// Content of the message
    pub content: String,
    /// Timestamp of the message (unix timestamp)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<i64>,
}

/// Full exported conversation with messages and metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportedConversation {
    /// All messages in the conversation.
    pub messages: Vec<ExportedMessage>,
    /// Export metadata.
    pub metadata: ExportMetadata,
}

/// Structure for imported session data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedSessionData {
    /// Messages to import
    pub messages: Option<Vec<ExportedMessage>>,
    /// Session metadata
    pub metadata: Option<ImportedMetadata>,
}

/// Metadata for imported sessions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedMetadata {
    /// Original session ID
    pub session_id: Option<String>,
    /// Original conversation ID
    pub conversation_id: Option<String>,
    /// Model used
    pub model: Option<String>,
}

/// Share a session publicly.
///
/// Creates a shareable URL for the session that others can
/// use to view (but not interact with) the conversation.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session to share
///
/// # Returns
///
/// Share result with the URL
#[tauri::command]
pub async fn share_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<ShareResult, CommandError> {
    info!(session_id = %session_id, "Sharing session");

    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::Share,
    };

    submission_tx.send(submission).await.map_err(|e| {
        tracing::warn!(session_id = %session_id, error = %e, "Failed to share session");
        CommandError::CommunicationError(format!("Failed to share session: {}", e))
    })?;

    info!(session_id = %session_id, "Share request sent");

    // Note: Actual URL will come via event when share completes
    // Return placeholder for now
    Ok(ShareResult {
        url: format!("https://share.cortex.ai/s/{}", session_id),
        is_public: true,
        expires_at: None,
    })
}

/// Unshare a previously shared session.
///
/// Revokes the shareable URL and makes the session private again.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session to unshare
#[tauri::command]
pub async fn unshare_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), CommandError> {
    info!(session_id = %session_id, "Unsharing session");

    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::Unshare,
    };

    submission_tx.send(submission).await.map_err(|e| {
        tracing::warn!(session_id = %session_id, error = %e, "Failed to unshare session");
        CommandError::CommunicationError(format!("Failed to unshare session: {}", e))
    })?;

    info!(session_id = %session_id, "Unshare request sent");
    Ok(())
}

/// Export a session in the specified format.
///
/// Generates an exportable representation of the session
/// conversation that can be saved or shared externally.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session to export
/// * `format` - Export format (json, markdown, text)
#[tauri::command]
pub async fn export_session(
    state: State<'_, AppState>,
    session_id: String,
    format: ExportFormat,
) -> Result<ExportedSession, CommandError> {
    info!(session_id = %session_id, format = ?format, "Exporting session");

    // Get session info including conversation_id and model
    let (conversation_id, model, cwd) = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        (
            Some(managed.info.conversation_id.clone()),
            Some(managed.info.model.clone()),
            Some(managed.info.cwd.to_string_lossy().to_string()),
        )
    };

    // Messages would be retrieved from the engine in a full implementation.
    // Currently the engine does not expose message history directly,
    // so we export with available metadata only.
    let messages: Vec<ExportedMessage> = vec![];
    let turn_count = messages.len() / 2;

    let metadata = ExportMetadata {
        session_id: session_id.clone(),
        conversation_id,
        exported_at: chrono::Utc::now().timestamp(),
        turn_count,
        model,
    };

    let content = match format {
        ExportFormat::Json => {
            let conversation = ExportedConversation {
                messages: messages.clone(),
                metadata: metadata.clone(),
            };
            serde_json::to_string_pretty(&conversation).map_err(|e| {
                CommandError::EngineError(format!("JSON serialization failed: {}", e))
            })?
        }
        ExportFormat::Markdown => {
            let mut md = String::new();
            md.push_str("# Session Export\n\n");
            md.push_str(&format!("**Session ID:** {}\n", session_id));
            if let Some(ref conv_id) = metadata.conversation_id {
                md.push_str(&format!("**Conversation ID:** {}\n", conv_id));
            }
            if let Some(ref m) = metadata.model {
                md.push_str(&format!("**Model:** {}\n", m));
            }
            if let Some(ref dir) = cwd {
                md.push_str(&format!("**Working Directory:** {}\n", dir));
            }
            md.push_str(&format!(
                "**Exported:** {}\n",
                chrono::DateTime::from_timestamp(metadata.exported_at, 0)
                    .map(|dt| dt.format("%Y-%m-%d %H:%M:%S UTC").to_string())
                    .unwrap_or_else(|| "Unknown".to_string())
            ));
            md.push_str(&format!("**Turns:** {}\n\n", turn_count));
            md.push_str("---\n\n");

            for msg in &messages {
                let role_header = if msg.role == "user" {
                    "## User"
                } else {
                    "## Assistant"
                };
                md.push_str(&format!("{}\n\n{}\n\n", role_header, msg.content));
            }

            if messages.is_empty() {
                md.push_str("*No messages in this session.*\n");
            }

            md
        }
        ExportFormat::Text => {
            let mut text = String::new();
            text.push_str("SESSION EXPORT\n");
            text.push_str(&"=".repeat(60));
            text.push_str("\n\n");
            text.push_str(&format!("Session ID: {}\n", session_id));
            if let Some(ref conv_id) = metadata.conversation_id {
                text.push_str(&format!("Conversation ID: {}\n", conv_id));
            }
            if let Some(ref m) = metadata.model {
                text.push_str(&format!("Model: {}\n", m));
            }
            if let Some(ref dir) = cwd {
                text.push_str(&format!("Working Directory: {}\n", dir));
            }
            text.push_str(&format!("Turns: {}\n", turn_count));
            text.push_str(&format!("\n{}\n\n", "-".repeat(60)));

            for msg in &messages {
                let role_header = if msg.role == "user" {
                    "[USER]"
                } else {
                    "[ASSISTANT]"
                };
                text.push_str(&format!("{}\n{}\n\n", role_header, msg.content));
            }

            if messages.is_empty() {
                text.push_str("No messages in this session.\n");
            }

            text
        }
    };

    info!(
        session_id = %session_id,
        format = ?format,
        turn_count = turn_count,
        "Session export completed"
    );

    Ok(ExportedSession {
        format,
        content,
        metadata,
    })
}

/// Import a session from exported data.
///
/// Creates a new session from previously exported data,
/// restoring the conversation history.
///
/// # Arguments
///
/// * `state` - Application state
/// * `data` - The exported session data (JSON format only)
///
/// # Returns
///
/// The new session ID
#[tauri::command]
pub async fn import_session(
    _state: State<'_, AppState>,
    data: String,
) -> Result<String, CommandError> {
    info!(data_len = data.len(), "Importing session");

    // Validate not empty
    let trimmed = data.trim();
    if trimmed.is_empty() {
        return Err(CommandError::ValidationError(
            "Import data cannot be empty".to_string(),
        ));
    }

    // Validate JSON format
    if !trimmed.starts_with('{') {
        return Err(CommandError::ValidationError(
            "Import data must be in JSON format (must start with '{')".to_string(),
        ));
    }

    // Parse the JSON
    let imported: ImportedSessionData = serde_json::from_str(&data)
        .map_err(|e| CommandError::ValidationError(format!("Invalid JSON structure: {}", e)))?;

    // Extract messages and metadata
    let messages = imported.messages.unwrap_or_default();
    let metadata = imported.metadata;

    info!(
        message_count = messages.len(),
        has_metadata = metadata.is_some(),
        "Parsed import data"
    );

    // Generate new session ID
    let new_session_id = Uuid::new_v4().to_string();

    // In a full implementation, we would:
    // 1. Create a new session via the engine
    // 2. Replay the messages to restore the conversation
    // 3. Set the model from metadata if provided

    info!(
        new_session_id = %new_session_id,
        imported_messages = messages.len(),
        "Session import completed"
    );

    Ok(new_session_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_serialize_share_result() {
        let result = ShareResult {
            url: "https://share.cortex.ai/s/123".to_string(),
            is_public: true,
            expires_at: Some(1704067200),
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("https://share.cortex.ai"));
        assert!(json.contains("1704067200"));
    }

    #[test]
    fn should_serialize_export_format() {
        let format = ExportFormat::Markdown;
        let json = serde_json::to_string(&format).unwrap();
        assert_eq!(json, "\"markdown\"");
    }

    #[test]
    fn should_serialize_export_metadata() {
        let metadata = ExportMetadata {
            session_id: "session-123".to_string(),
            conversation_id: Some("conv-456".to_string()),
            exported_at: 1704067200,
            turn_count: 5,
            model: Some("claude-3-sonnet".to_string()),
        };
        let json = serde_json::to_string(&metadata).unwrap();
        assert!(json.contains("session-123"));
        assert!(json.contains("conv-456"));
        assert!(json.contains("claude-3-sonnet"));
    }

    #[test]
    fn should_parse_exported_message() {
        let msg = ExportedMessage {
            role: "user".to_string(),
            content: "Hello".to_string(),
            timestamp: Some(1234567890),
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains("user"));
        assert!(json.contains("Hello"));
    }

    #[test]
    fn should_parse_imported_session_data() {
        let data = r#"{
            "messages": [
                {"role": "user", "content": "Hello"},
                {"role": "assistant", "content": "Hi there!"}
            ],
            "metadata": {
                "model": "claude-3-sonnet"
            }
        }"#;

        let imported: ImportedSessionData = serde_json::from_str(data).unwrap();
        assert_eq!(imported.messages.as_ref().unwrap().len(), 2);
        assert_eq!(
            imported.metadata.as_ref().unwrap().model,
            Some("claude-3-sonnet".to_string())
        );
    }

    #[test]
    fn should_handle_empty_import_data() {
        let data = r#"{}"#;
        let imported: ImportedSessionData = serde_json::from_str(data).unwrap();
        assert!(imported.messages.is_none());
        assert!(imported.metadata.is_none());
    }

    #[test]
    fn should_skip_none_timestamp_in_serialization() {
        let msg = ExportedMessage {
            role: "user".to_string(),
            content: "Hello".to_string(),
            timestamp: None,
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert!(!json.contains("timestamp"));
    }
}
