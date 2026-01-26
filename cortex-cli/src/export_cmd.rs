//! Session export command for Cortex CLI.
//!
//! Exports a session to a portable JSON format that can be shared or imported.

use anyhow::{Context, Result, bail};
use clap::Parser;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use cortex_engine::list_sessions;
use cortex_engine::rollout::get_rollout_path;
use cortex_engine::rollout::reader::{RolloutItem, get_session_meta, read_rollout};
use cortex_protocol::{ConversationId, EventMsg};

/// Export a session to JSON format.
#[derive(Debug, Parser)]
pub struct ExportCommand {
    /// Session ID to export (interactive picker if not provided)
    #[arg(value_name = "SESSION_ID")]
    pub session_id: Option<String>,

    /// Output file path (stdout if not specified)
    #[arg(short, long, value_name = "FILE")]
    pub output: Option<PathBuf>,

    /// Pretty-print the JSON output
    #[arg(long, default_value_t = true)]
    pub pretty: bool,
}

/// Portable session export format.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionExport {
    /// Export format version.
    pub version: u32,
    /// Session metadata.
    pub session: SessionMetadata,
    /// Conversation messages.
    pub messages: Vec<ExportMessage>,
}

/// Session metadata in export format.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMetadata {
    /// Session ID.
    pub id: String,
    /// Session title (derived from first user message or cwd).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Creation timestamp (ISO 8601).
    pub created_at: String,
    /// Working directory where session was created.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// Model used for the session.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// Message in export format.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportMessage {
    /// Message role (user, assistant, system, tool).
    pub role: String,
    /// Message content.
    pub content: String,
    /// Tool calls made by the assistant (if any).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ExportToolCall>>,
    /// Tool call ID this message is responding to (for tool results).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    /// Message timestamp (ISO 8601).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
}

/// Tool call in export format.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportToolCall {
    /// Tool call ID.
    pub id: String,
    /// Tool name.
    pub name: String,
    /// Tool arguments as JSON.
    pub arguments: serde_json::Value,
}

impl ExportCommand {
    /// Run the export command.
    pub async fn run(self) -> Result<()> {
        let cortex_home = dirs::home_dir()
            .map(|h| h.join(".cortex"))
            .ok_or_else(|| anyhow::anyhow!("Could not determine home directory"))?;

        // Get session ID - either from arg or interactive picker
        let session_id = match self.session_id {
            Some(id) => id,
            None => match select_session(&cortex_home).await? {
                Some(id) => id,
                None => return Ok(()),
            },
        };

        // Resolve session ID (supports prefix matching for short IDs like "cc7c7198")
        let full_session_id = resolve_session_id(&cortex_home, &session_id)?;

        // Parse conversation ID
        let conversation_id: ConversationId = full_session_id.parse().map_err(|_| {
            anyhow::anyhow!(
                "Invalid session ID: {full_session_id}. Session IDs should be a valid UUID \
                 (e.g., f876129e-1234-5678-9abc-def012345678)."
            )
        })?;

        // Read rollout file
        let rollout_path = get_rollout_path(&cortex_home, &conversation_id);
        if !rollout_path.exists() {
            bail!("Session not found: {session_id}");
        }

        let entries = read_rollout(&rollout_path)
            .with_context(|| format!("Failed to read session: {}", rollout_path.display()))?;

        // Extract metadata
        let meta = get_session_meta(&entries);
        let session_meta = SessionMetadata {
            id: conversation_id.to_string(),
            title: derive_title(&entries),
            created_at: meta
                .map(|m| m.timestamp.clone())
                .unwrap_or_else(|| chrono::Utc::now().to_rfc3339()),
            cwd: meta.map(|m| m.cwd.clone()),
            model: meta.and_then(|m| m.model.clone()),
        };

        // Extract messages from events
        let messages = extract_messages(&entries);

        // Build export
        let export = SessionExport {
            version: 1,
            session: session_meta,
            messages,
        };

        // Serialize to JSON
        let json = if self.pretty {
            serde_json::to_string_pretty(&export)?
        } else {
            serde_json::to_string(&export)?
        };

        // Write to output
        match self.output {
            Some(path) => {
                std::fs::write(&path, &json)
                    .with_context(|| format!("Failed to write to: {}", path.display()))?;
                eprintln!("Exported session to: {}", path.display());
            }
            None => {
                println!("{json}");
            }
        }

        Ok(())
    }
}

/// Resolve a session ID prefix to a full session ID.
///
/// This function allows users to specify truncated session IDs (e.g., the 8-character
/// prefixes shown by `cortex sessions`) and resolves them to full UUIDs.
///
/// Returns an error if:
/// - No sessions match the prefix
/// - Multiple sessions match the prefix (ambiguous)
fn resolve_session_id(cortex_home: &PathBuf, prefix: &str) -> Result<String> {
    // First, try parsing as a full UUID
    if prefix.parse::<ConversationId>().is_ok() {
        return Ok(prefix.to_string());
    }

    // Otherwise, search for sessions matching this prefix
    let sessions = list_sessions(cortex_home)?;
    let matches: Vec<_> = sessions
        .iter()
        .filter(|s| s.id.starts_with(prefix))
        .collect();

    match matches.len() {
        0 => bail!("No session found with ID prefix: {prefix}"),
        1 => Ok(matches[0].id.clone()),
        _ => {
            eprintln!("Multiple sessions match prefix '{prefix}':");
            for session in &matches {
                let date = if session.timestamp.len() >= 19 {
                    session.timestamp[..19].replace('T', " ")
                } else {
                    session.timestamp.clone()
                };
                eprintln!("  {} | {}", &session.id[..16.min(session.id.len())], date);
            }
            bail!(
                "Ambiguous session ID prefix: {prefix}. Please provide a longer prefix to uniquely identify the session."
            )
        }
    }
}

/// Select a session interactively.
async fn select_session(cortex_home: &PathBuf) -> Result<Option<String>> {
    let sessions = list_sessions(cortex_home)?;

    if sessions.is_empty() {
        println!("No sessions found. Create a session first.");
        return Ok(None);
    }

    // For non-interactive mode, just pick the most recent
    // In a full TUI implementation, this would show an interactive picker
    println!("Available sessions:");
    println!("{:-<80}", "");

    for (i, session) in sessions.iter().take(10).enumerate() {
        let date = if session.timestamp.len() >= 19 {
            session.timestamp[..19].replace('T', " ")
        } else {
            session.timestamp.clone()
        };
        let model = session.model.as_deref().unwrap_or("unknown");
        println!(
            "{:>2}. {} | {} | {} msgs | {}",
            i + 1,
            &session.id[..8.min(session.id.len())],
            date,
            session.message_count,
            model,
        );
    }

    if sessions.len() > 10 {
        println!("\n... and {} more sessions", sessions.len() - 10);
    }

    println!("\nUsing most recent session: {}", sessions[0].id);
    Ok(Some(sessions[0].id.clone()))
}

/// Derive a title from the session content.
fn derive_title(entries: &[cortex_engine::rollout::reader::RolloutEntry]) -> Option<String> {
    // Try to get the first user message as the title
    for entry in entries {
        if let RolloutItem::EventMsg(EventMsg::UserMessage(msg)) = &entry.item {
            let title = msg.message.chars().take(60).collect::<String>();
            return Some(if msg.message.len() > 60 {
                format!("{}...", title)
            } else {
                title
            });
        }
    }
    None
}

/// Extract messages from rollout entries.
fn extract_messages(
    entries: &[cortex_engine::rollout::reader::RolloutEntry],
) -> Vec<ExportMessage> {
    let mut messages = Vec::new();

    for entry in entries {
        match &entry.item {
            RolloutItem::EventMsg(EventMsg::UserMessage(msg)) => {
                messages.push(ExportMessage {
                    role: "user".to_string(),
                    content: msg.message.clone(),
                    tool_calls: None,
                    tool_call_id: None,
                    timestamp: Some(entry.timestamp.clone()),
                });
            }
            RolloutItem::EventMsg(EventMsg::AgentMessage(msg)) => {
                messages.push(ExportMessage {
                    role: "assistant".to_string(),
                    content: msg.message.clone(),
                    tool_calls: None,
                    tool_call_id: None,
                    timestamp: Some(entry.timestamp.clone()),
                });
            }
            RolloutItem::EventMsg(EventMsg::ExecCommandEnd(exec)) => {
                // Include tool outputs as separate messages
                let _tool_name = exec
                    .command
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "unknown".to_string());
                messages.push(ExportMessage {
                    role: "tool".to_string(),
                    content: exec.formatted_output.clone(),
                    tool_calls: None,
                    tool_call_id: Some(exec.call_id.clone()),
                    timestamp: Some(entry.timestamp.clone()),
                });
            }
            _ => {}
        }
    }

    messages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_export_serialization() {
        let export = SessionExport {
            version: 1,
            session: SessionMetadata {
                id: "test-id".to_string(),
                title: Some("Test Session".to_string()),
                created_at: "2024-01-01T00:00:00Z".to_string(),
                cwd: Some("/home/user".to_string()),
                model: Some("claude-3".to_string()),
            },
            messages: vec![
                ExportMessage {
                    role: "user".to_string(),
                    content: "Hello".to_string(),
                    tool_calls: None,
                    tool_call_id: None,
                    timestamp: Some("2024-01-01T00:00:01Z".to_string()),
                },
                ExportMessage {
                    role: "assistant".to_string(),
                    content: "Hi there!".to_string(),
                    tool_calls: None,
                    tool_call_id: None,
                    timestamp: Some("2024-01-01T00:00:02Z".to_string()),
                },
            ],
        };

        let json = serde_json::to_string_pretty(&export).unwrap();
        assert!(json.contains("\"version\": 1"));
        assert!(json.contains("\"role\": \"user\""));
        assert!(json.contains("\"content\": \"Hello\""));
    }
}
