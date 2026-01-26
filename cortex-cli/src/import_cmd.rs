//! Session import command for Cortex CLI.
//!
//! Imports a session from a portable JSON format (exported or shared).

use anyhow::{Context, Result, bail};
use clap::Parser;
use std::path::{Path, PathBuf};

use cortex_common::path_utils::expand_home_path;

use cortex_engine::rollout::recorder::{RolloutRecorder, SessionMeta};
use cortex_engine::rollout::{SESSIONS_SUBDIR, get_rollout_path};
use cortex_protocol::{
    AgentMessageEvent, ConversationId, Event, EventMsg, ExecCommandEndEvent, ExecCommandSource,
    ParsedCommand, UserMessageEvent,
};

use crate::export_cmd::{ExportMessage, SessionExport};

/// Import a session from JSON format.
#[derive(Debug, Parser)]
pub struct ImportCommand {
    /// Path to the JSON file to import, URL to fetch, or "-" to read from stdin
    #[arg(value_name = "FILE_OR_URL")]
    pub source: String,

    /// Force import even if session already exists
    #[arg(short, long, default_value_t = false)]
    pub force: bool,

    /// Resume the imported session after import
    #[arg(long, default_value_t = false)]
    pub resume: bool,
}

impl ImportCommand {
    /// Run the import command.
    pub async fn run(self) -> Result<()> {
        let cortex_home = dirs::home_dir()
            .map(|h| h.join(".cortex"))
            .ok_or_else(|| anyhow::anyhow!("Could not determine home directory"))?;

        // Read the export data
        let json_content = if self.source == "-" {
            // Read from stdin (standard Unix convention)
            use std::io::Read;
            let mut buffer = String::new();
            std::io::stdin()
                .read_to_string(&mut buffer)
                .with_context(|| "Failed to read from stdin")?;
            buffer
        } else if self.source.starts_with("http://") || self.source.starts_with("https://") {
            // Fetch from URL
            fetch_url(&self.source).await?
        } else {
            // Read from local file (expand tilde to home directory)
            let path = expand_home_path(Path::new(&self.source))
                .map_err(|e| anyhow::anyhow!("Failed to expand path: {}", e))?;

            // Check if the file exists and provide helpful error message
            if !path.exists() {
                eprintln!("Error: File not found: {}", path.display());
                eprintln!();
                eprintln!("Please check that:");
                eprintln!("  - The file path is spelled correctly");
                eprintln!("  - The file exists at the specified location");
                eprintln!("  - You have permission to read the file");
                eprintln!();
                eprintln!("Tip: Session export files are typically saved with a .json extension.");
                eprintln!("     Use 'cortex export <session-id>' to create an export file first.");
                std::process::exit(1);
            }

            std::fs::read_to_string(&path)
                .with_context(|| format!("Failed to read file: {}", path.display()))?
        };

        // Parse the export
        let export: SessionExport = match serde_json::from_str(&json_content) {
            Ok(export) => export,
            Err(e) => {
                eprintln!("Error: Failed to parse session export JSON: {e}");
                std::process::exit(1);
            }
        };

        // Validate version
        if export.version != 1 {
            bail!(
                "Unsupported export version: {}. This CLI supports version 1.",
                export.version
            );
        }

        // Generate a new session ID (we always create a new session on import)
        let new_conversation_id = ConversationId::new();

        // Check if a session with the original ID already exists
        let original_id: Result<ConversationId, _> = export.session.id.parse();
        if let Ok(orig_id) = original_id {
            let existing_path = get_rollout_path(&cortex_home, &orig_id);
            if existing_path.exists() && !self.force {
                eprintln!(
                    "Warning: Original session {} already exists locally.",
                    export.session.id
                );
                eprintln!("Creating new session with ID: {new_conversation_id}");
            }
        }

        // Create sessions directory if needed
        let sessions_dir = cortex_home.join(SESSIONS_SUBDIR);
        std::fs::create_dir_all(&sessions_dir)?;

        // Initialize rollout recorder for the new session
        let mut recorder = RolloutRecorder::new(&cortex_home, new_conversation_id)?;
        recorder.init()?;

        // Record session metadata
        let cwd = export
            .session
            .cwd
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());

        let meta = SessionMeta {
            id: new_conversation_id,
            parent_id: None,
            fork_point: None,
            timestamp: export.session.created_at.clone(),
            cwd: cwd.clone(),
            model: export
                .session
                .model
                .clone()
                .unwrap_or_else(|| "unknown".to_string()),
            cli_version: env!("CARGO_PKG_VERSION").to_string(),
            instructions: None,
        };
        recorder.record_meta(&meta)?;

        // Record messages as events
        let mut turn_id = 0u64;
        for message in &export.messages {
            let event = message_to_event(message, &mut turn_id, &cwd)?;
            recorder.record_event(&event)?;
        }

        recorder.flush()?;

        println!("Imported session as: {new_conversation_id}");
        println!("  Original ID: {}", export.session.id);
        if let Some(title) = &export.session.title {
            println!("  Title: {title}");
        }
        println!("  Messages: {}", export.messages.len());
        println!("\nTo resume: Cortex resume {new_conversation_id}");

        if self.resume {
            // Launch resume
            println!("\nResuming session...");
            let config = cortex_engine::Config::default();

            #[cfg(feature = "cortex-tui")]
            {
                cortex_tui::resume(config, new_conversation_id).await?;
            }

            #[cfg(not(feature = "cortex-tui"))]
            {
                compile_error!("The 'cortex-tui' feature must be enabled");
            }
        }

        Ok(())
    }
}

/// Fetch content from a URL.
async fn fetch_url(url: &str) -> Result<String> {
    // Use reqwest if available, otherwise fall back to curl
    #[cfg(feature = "reqwest")]
    {
        let response = reqwest::get(url).await?;
        if !response.status().is_success() {
            bail!("Failed to fetch URL: HTTP {}", response.status());
        }
        Ok(response.text().await?)
    }

    #[cfg(not(feature = "reqwest"))]
    {
        // Simple curl-based fallback
        use std::process::Command;

        let output = Command::new("curl")
            .args(["-sSL", url])
            .output()
            .with_context(|| "Failed to run curl. Install curl or use a local file.")?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            bail!("Failed to fetch URL: {stderr}");
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

/// Convert an export message to a protocol event.
fn message_to_event(message: &ExportMessage, turn_id: &mut u64, cwd: &PathBuf) -> Result<Event> {
    let event_msg = match message.role.as_str() {
        "user" => {
            *turn_id += 1;
            EventMsg::UserMessage(UserMessageEvent {
                id: None,
                parent_id: None,
                message: message.content.clone(),
                images: None,
            })
        }
        "assistant" => EventMsg::AgentMessage(AgentMessageEvent {
            id: None,
            parent_id: None,
            message: message.content.clone(),
        }),
        "tool" => {
            // Reconstruct tool result as ExecCommandEnd
            EventMsg::ExecCommandEnd(Box::new(ExecCommandEndEvent {
                call_id: message.tool_call_id.clone().unwrap_or_default(),
                turn_id: turn_id.to_string(),
                command: vec!["imported_tool".to_string()],
                cwd: cwd.clone(),
                parsed_cmd: vec![ParsedCommand {
                    program: "imported_tool".to_string(),
                    args: vec![],
                }],
                source: ExecCommandSource::Agent,
                interaction_input: None,
                stdout: message.content.clone(),
                stderr: String::new(),
                aggregated_output: message.content.clone(),
                exit_code: 0,
                duration_ms: 0,
                formatted_output: message.content.clone(),
                metadata: None,
            }))
        }
        "system" => {
            // System messages are typically not replayed, skip or handle specially
            EventMsg::AgentMessage(AgentMessageEvent {
                id: None,
                parent_id: None,
                message: format!("[System] {}", message.content),
            })
        }
        other => {
            // Unknown role, treat as assistant message
            EventMsg::AgentMessage(AgentMessageEvent {
                id: None,
                parent_id: None,
                message: format!("[{other}] {}", message.content),
            })
        }
    };

    Ok(Event {
        id: turn_id.to_string(),
        msg: event_msg,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_export_json() {
        let json = r#"{
            "version": 1,
            "session": {
                "id": "test-123",
                "title": "Test Session",
                "created_at": "2024-01-01T00:00:00Z"
            },
            "messages": [
                {"role": "user", "content": "Hello"},
                {"role": "assistant", "content": "Hi there!"}
            ]
        }"#;

        let export: SessionExport = serde_json::from_str(json).unwrap();
        assert_eq!(export.version, 1);
        assert_eq!(export.session.id, "test-123");
        assert_eq!(export.messages.len(), 2);
    }

    #[test]
    fn test_message_to_event() {
        let mut turn_id = 0u64;
        let cwd = PathBuf::from("/tmp");

        let user_msg = ExportMessage {
            role: "user".to_string(),
            content: "Hello".to_string(),
            tool_calls: None,
            tool_call_id: None,
            timestamp: None,
        };

        let event = message_to_event(&user_msg, &mut turn_id, &cwd).unwrap();
        assert_eq!(turn_id, 1);
        assert!(matches!(event.msg, EventMsg::UserMessage(_)));

        let assistant_msg = ExportMessage {
            role: "assistant".to_string(),
            content: "Hi".to_string(),
            tool_calls: None,
            tool_call_id: None,
            timestamp: None,
        };

        let event = message_to_event(&assistant_msg, &mut turn_id, &cwd).unwrap();
        assert!(matches!(event.msg, EventMsg::AgentMessage(_)));
    }
}
