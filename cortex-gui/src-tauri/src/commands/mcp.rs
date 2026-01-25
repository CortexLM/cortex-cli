//! MCP (Model Context Protocol) server management commands.
//!
//! Provides commands for listing, reloading, and managing MCP servers
//! that extend the agent's capabilities with external tools.

use cortex_protocol::{Op, Submission};
use serde::{Deserialize, Serialize};
use tauri::State;
use tracing::info;
use uuid::Uuid;

use crate::error::CommandError;
use crate::state::AppState;

/// Information about an MCP server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerInfo {
    /// Unique name identifier for the server
    pub name: String,
    /// Whether the server is currently enabled
    pub enabled: bool,
    /// Connection status
    pub status: McpServerStatus,
    /// List of tools provided by this server (when connected)
    pub tools: Vec<McpToolInfo>,
    /// Error message if connection failed
    pub error: Option<String>,
}

/// Status of an MCP server connection.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum McpServerStatus {
    /// Server is not connected
    Disconnected,
    /// Server is in the process of connecting
    Connecting,
    /// Server is connected and ready
    Connected,
    /// Server connection failed
    Error,
}

/// Information about a tool provided by an MCP server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolInfo {
    /// Name of the tool
    pub name: String,
    /// Description of what the tool does
    pub description: Option<String>,
}

/// List all MCP servers configured for a session.
///
/// Returns information about each server including their connection
/// status and available tools.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session to query
///
/// # Returns
///
/// A list of MCP server information. Currently returns an empty list
/// as MCP server state retrieval requires engine integration that
/// will be provided via event-based updates (McpStartupComplete,
/// McpListToolsResponse events).
#[tauri::command]
pub async fn list_mcp_servers(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<McpServerInfo>, CommandError> {
    info!(session_id = %session_id, "Listing MCP servers");

    // Validate that the session exists
    let sessions = state.sessions.read();
    let _managed = sessions
        .get(&session_id)
        .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;

    // MCP server state is managed by the engine and communicated via events
    // (McpStartupComplete, McpListToolsResponse). The frontend maintains
    // server state by listening to these events. This endpoint validates
    // the session exists and returns an empty baseline list.
    Ok(vec![])
}

/// Reload all MCP servers for a session.
///
/// This disconnects and reconnects all servers, refreshing their
/// tool lists and status.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session to reload servers for
#[tauri::command]
pub async fn reload_mcp_servers(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), CommandError> {
    info!(session_id = %session_id, "Reloading MCP servers");

    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::ReloadMcpServers,
    };

    submission_tx.send(submission).await.map_err(|e| {
        tracing::warn!(session_id = %session_id, error = %e, "Failed to reload MCP servers");
        CommandError::CommunicationError(format!("Failed to reload MCP servers: {}", e))
    })?;

    info!(session_id = %session_id, "MCP reload request sent");
    Ok(())
}

/// Enable a specific MCP server.
///
/// This activates a server that was previously disabled, allowing
/// the agent to use its tools.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session
/// * `server_name` - Name of the server to enable
#[tauri::command]
pub async fn enable_mcp_server(
    state: State<'_, AppState>,
    session_id: String,
    server_name: String,
) -> Result<(), CommandError> {
    info!(session_id = %session_id, server_name = %server_name, "Enabling MCP server");

    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::EnableMcpServer {
            name: server_name.clone(),
        },
    };

    submission_tx.send(submission).await.map_err(|e| {
        tracing::warn!(
            session_id = %session_id,
            server_name = %server_name,
            error = %e,
            "Failed to enable MCP server"
        );
        CommandError::CommunicationError(format!("Failed to enable MCP server: {}", e))
    })?;

    info!(session_id = %session_id, server_name = %server_name, "MCP server enable request sent");
    Ok(())
}

/// Disable a specific MCP server.
///
/// This deactivates a server, preventing the agent from using
/// its tools until re-enabled.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session
/// * `server_name` - Name of the server to disable
#[tauri::command]
pub async fn disable_mcp_server(
    state: State<'_, AppState>,
    session_id: String,
    server_name: String,
) -> Result<(), CommandError> {
    info!(session_id = %session_id, server_name = %server_name, "Disabling MCP server");

    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::DisableMcpServer {
            name: server_name.clone(),
        },
    };

    submission_tx.send(submission).await.map_err(|e| {
        tracing::warn!(
            session_id = %session_id,
            server_name = %server_name,
            error = %e,
            "Failed to disable MCP server"
        );
        CommandError::CommunicationError(format!("Failed to disable MCP server: {}", e))
    })?;

    info!(session_id = %session_id, server_name = %server_name, "MCP server disable request sent");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_serialize_server_status_connected() {
        let status = McpServerStatus::Connected;
        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(json, "\"connected\"");
    }

    #[test]
    fn should_serialize_server_status_disconnected() {
        let status = McpServerStatus::Disconnected;
        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(json, "\"disconnected\"");
    }

    #[test]
    fn should_serialize_server_status_connecting() {
        let status = McpServerStatus::Connecting;
        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(json, "\"connecting\"");
    }

    #[test]
    fn should_serialize_server_status_error() {
        let status = McpServerStatus::Error;
        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(json, "\"error\"");
    }

    #[test]
    fn should_deserialize_server_status() {
        let json = "\"connected\"";
        let status: McpServerStatus = serde_json::from_str(json).unwrap();
        assert_eq!(status, McpServerStatus::Connected);
    }

    #[test]
    fn should_serialize_mcp_server_info() {
        let info = McpServerInfo {
            name: "test-server".to_string(),
            enabled: true,
            status: McpServerStatus::Connected,
            tools: vec![McpToolInfo {
                name: "test-tool".to_string(),
                description: Some("A test tool".to_string()),
            }],
            error: None,
        };
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("\"name\":\"test-server\""));
        assert!(json.contains("\"enabled\":true"));
        assert!(json.contains("\"status\":\"connected\""));
    }

    #[test]
    fn should_serialize_mcp_server_info_with_error() {
        let info = McpServerInfo {
            name: "failed-server".to_string(),
            enabled: true,
            status: McpServerStatus::Error,
            tools: vec![],
            error: Some("Connection refused".to_string()),
        };
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("\"error\":\"Connection refused\""));
    }

    #[test]
    fn should_create_reload_submission() {
        let submission = Submission {
            id: Uuid::new_v4().to_string(),
            op: Op::ReloadMcpServers,
        };
        assert!(matches!(submission.op, Op::ReloadMcpServers));
    }

    #[test]
    fn should_create_enable_submission() {
        let submission = Submission {
            id: Uuid::new_v4().to_string(),
            op: Op::EnableMcpServer {
                name: "test".to_string(),
            },
        };
        assert!(matches!(submission.op, Op::EnableMcpServer { name } if name == "test"));
    }

    #[test]
    fn should_create_disable_submission() {
        let submission = Submission {
            id: Uuid::new_v4().to_string(),
            op: Op::DisableMcpServer {
                name: "test".to_string(),
            },
        };
        assert!(matches!(submission.op, Op::DisableMcpServer { name } if name == "test"));
    }
}
