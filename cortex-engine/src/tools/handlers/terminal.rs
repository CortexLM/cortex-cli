//! Terminal tool handlers.
//!
//! Tools for managing background terminals.

use async_trait::async_trait;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::RwLock;

use super::ToolHandler;
use crate::error::Result;
use crate::terminal::TerminalManager;
use crate::tools::context::ToolContext;
use crate::tools::spec::ToolResult;

/// Global terminal manager (lazy initialized).
static TERMINAL_MANAGER: once_cell::sync::Lazy<Arc<RwLock<TerminalManager>>> =
    once_cell::sync::Lazy::new(|| Arc::new(RwLock::new(TerminalManager::new())));

/// Get the global terminal manager.
pub fn get_terminal_manager() -> Arc<RwLock<TerminalManager>> {
    TERMINAL_MANAGER.clone()
}

/// Handler for creating a background terminal.
pub struct CreateTerminalHandler;

impl CreateTerminalHandler {
    pub fn new() -> Self {
        Self
    }
}

impl Default for CreateTerminalHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ToolHandler for CreateTerminalHandler {
    fn name(&self) -> &str {
        "CreateTerminal"
    }

    async fn execute(&self, arguments: Value, context: &ToolContext) -> Result<ToolResult> {
        let name = arguments
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Background Terminal")
            .to_string();

        let cwd = arguments
            .get("cwd")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| context.cwd.to_string_lossy().to_string());

        let manager = get_terminal_manager();
        let manager = manager.read().await;

        match manager.create_terminal(name, cwd).await {
            Ok(info) => {
                let output = format!(
                    "Created background terminal '{}' (ID: {})\nWorking directory: {}",
                    info.name, info.id, info.cwd
                );
                Ok(
                    ToolResult::success(output).with_metadata(crate::tools::spec::ToolMetadata {
                        duration_ms: 0,
                        exit_code: None,
                        files_modified: vec![],
                        data: Some(json!({
                            "terminal_id": info.id,
                            "name": info.name,
                            "cwd": info.cwd,
                            "status": "running"
                        })),
                    }),
                )
            }
            Err(e) => Ok(ToolResult::error(format!(
                "Failed to create terminal: {}",
                e
            ))),
        }
    }
}

/// Handler for running a command in a terminal.
pub struct RunInTerminalHandler;

impl RunInTerminalHandler {
    pub fn new() -> Self {
        Self
    }
}

impl Default for RunInTerminalHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ToolHandler for RunInTerminalHandler {
    fn name(&self) -> &str {
        "RunInTerminal"
    }

    async fn execute(&self, arguments: Value, _context: &ToolContext) -> Result<ToolResult> {
        let terminal_id = arguments
            .get("terminal_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                crate::error::CortexError::InvalidInput("terminal_id required".into())
            })?;

        let command = arguments
            .get("command")
            .and_then(|v| v.as_str())
            .ok_or_else(|| crate::error::CortexError::InvalidInput("command required".into()))?;

        let manager = get_terminal_manager();
        let manager = manager.read().await;

        match manager.run_command(terminal_id, command).await {
            Ok(()) => Ok(ToolResult::success(format!(
                "Command sent to terminal: {}",
                command
            ))),
            Err(e) => Ok(ToolResult::error(format!("Failed to run command: {}", e))),
        }
    }
}

/// Handler for getting terminal logs.
pub struct GetTerminalLogsHandler;

impl GetTerminalLogsHandler {
    pub fn new() -> Self {
        Self
    }
}

impl Default for GetTerminalLogsHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ToolHandler for GetTerminalLogsHandler {
    fn name(&self) -> &str {
        "GetTerminalLogs"
    }

    async fn execute(&self, arguments: Value, _context: &ToolContext) -> Result<ToolResult> {
        let terminal_id = arguments
            .get("terminal_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                crate::error::CortexError::InvalidInput("terminal_id required".into())
            })?;

        let tail = arguments
            .get("tail")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize)
            .unwrap_or(100);

        let manager = get_terminal_manager();
        let manager = manager.read().await;

        match manager.get_logs(terminal_id, Some(tail)).await {
            Ok(logs) => {
                let output = logs
                    .iter()
                    .map(|l| format!("[{}] {}", l.stream, l.content))
                    .collect::<Vec<_>>()
                    .join("\n");

                Ok(ToolResult::success(if output.is_empty() {
                    "No logs available".to_string()
                } else {
                    output
                })
                .with_metadata(crate::tools::spec::ToolMetadata {
                    duration_ms: 0,
                    exit_code: None,
                    files_modified: vec![],
                    data: Some(json!({ "logs": logs, "count": logs.len() })),
                }))
            }
            Err(e) => Ok(ToolResult::error(format!("Failed to get logs: {}", e))),
        }
    }
}

/// Handler for listing terminals.
pub struct ListTerminalsHandler;

impl ListTerminalsHandler {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ListTerminalsHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ToolHandler for ListTerminalsHandler {
    fn name(&self) -> &str {
        "ListTerminals"
    }

    async fn execute(&self, _arguments: Value, _context: &ToolContext) -> Result<ToolResult> {
        let manager = get_terminal_manager();
        let manager = manager.read().await;

        let terminals = manager.list_terminals().await;

        if terminals.is_empty() {
            return Ok(ToolResult::success("No background terminals running."));
        }

        let output = terminals
            .iter()
            .map(|t| {
                format!(
                    "• {} ({})\n  Status: {:?} | CWD: {}",
                    t.name, t.id, t.status, t.cwd
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n");

        Ok(
            ToolResult::success(format!("Background Terminals:\n\n{}", output)).with_metadata(
                crate::tools::spec::ToolMetadata {
                    duration_ms: 0,
                    exit_code: None,
                    files_modified: vec![],
                    data: Some(json!({ "terminals": terminals })),
                },
            ),
        )
    }
}

/// Handler for killing a terminal.
pub struct KillTerminalHandler;

impl KillTerminalHandler {
    pub fn new() -> Self {
        Self
    }
}

impl Default for KillTerminalHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ToolHandler for KillTerminalHandler {
    fn name(&self) -> &str {
        "KillTerminal"
    }

    async fn execute(&self, arguments: Value, _context: &ToolContext) -> Result<ToolResult> {
        let terminal_id = arguments
            .get("terminal_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                crate::error::CortexError::InvalidInput("terminal_id required".into())
            })?;

        let manager = get_terminal_manager();
        let manager = manager.read().await;

        match manager.kill_terminal(terminal_id).await {
            Ok(()) => Ok(ToolResult::success(format!(
                "Terminal {} killed",
                terminal_id
            ))),
            Err(e) => Ok(ToolResult::error(format!("Failed to kill terminal: {}", e))),
        }
    }
}
