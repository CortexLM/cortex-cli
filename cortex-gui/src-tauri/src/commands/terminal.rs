//! Terminal commands for shell execution.
//!
//! Provides commands for executing shell commands and managing
//! terminal sessions within the GUI.

use serde::{Deserialize, Serialize};
use std::process::Stdio;
use tauri::{Emitter, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tracing::{debug, info};

use crate::error::CommandError;
use crate::state::AppState;

/// Result of a command execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandResult {
    /// Exit code (0 = success)
    pub exit_code: i32,
    /// Standard output
    pub stdout: String,
    /// Standard error
    pub stderr: String,
}

/// Execute a shell command.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session (for cwd)
/// * `command` - The command to execute
/// * `args` - Optional arguments
///
/// # Returns
///
/// Command result with stdout, stderr, and exit code
#[tauri::command]
pub async fn execute_command(
    state: State<'_, AppState>,
    session_id: String,
    command: String,
    args: Option<Vec<String>>,
) -> Result<CommandResult, CommandError> {
    info!(session_id = %session_id, command = %command, "Executing command");

    let cwd = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.info.cwd.clone()
    };

    let mut cmd = Command::new(&command);
    cmd.current_dir(&cwd);

    if let Some(arguments) = args {
        cmd.args(&arguments);
    }

    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let output = cmd
        .output()
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to execute command: {}", e)))?;

    let result = CommandResult {
        exit_code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    };

    debug!(
        session_id = %session_id,
        exit_code = result.exit_code,
        stdout_len = result.stdout.len(),
        stderr_len = result.stderr.len(),
        "Command completed"
    );

    Ok(result)
}

/// Execute a shell command with streaming output.
///
/// This is useful for long-running commands where you want
/// to see output as it's generated.
///
/// # Arguments
///
/// * `app_handle` - Tauri app handle for emitting events
/// * `state` - Application state
/// * `session_id` - The session (for cwd)
/// * `command` - The command to execute
/// * `args` - Optional arguments
#[tauri::command]
pub async fn execute_command_streaming(
    app_handle: tauri::AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    command: String,
    args: Option<Vec<String>>,
) -> Result<i32, CommandError> {
    info!(session_id = %session_id, command = %command, "Executing streaming command");

    let cwd = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.info.cwd.clone()
    };

    let mut cmd = Command::new(&command);
    cmd.current_dir(&cwd);

    if let Some(arguments) = args {
        cmd.args(&arguments);
    }

    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| CommandError::EngineError(format!("Failed to spawn command: {}", e)))?;

    // Stream stdout
    if let Some(stdout) = child.stdout.take() {
        let app = app_handle.clone();
        let sid = session_id.clone();
        tokio::spawn(async move {
            let reader = BufReader::new(stdout);
            let mut lines = reader.lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = app.emit(&format!("terminal-stdout-{}", sid), &line);
            }
        });
    }

    // Stream stderr
    if let Some(stderr) = child.stderr.take() {
        let app = app_handle.clone();
        let sid = session_id.clone();
        tokio::spawn(async move {
            let reader = BufReader::new(stderr);
            let mut lines = reader.lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = app.emit(&format!("terminal-stderr-{}", sid), &line);
            }
        });
    }

    // Wait for completion
    let status = child
        .wait()
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to wait for command: {}", e)))?;

    let exit_code = status.code().unwrap_or(-1);

    info!(session_id = %session_id, exit_code = exit_code, "Streaming command completed");

    Ok(exit_code)
}

/// Get the default shell for the current platform.
#[tauri::command]
pub fn get_default_shell() -> String {
    #[cfg(target_os = "windows")]
    {
        std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_serialize_command_result() {
        let result = CommandResult {
            exit_code: 0,
            stdout: "Hello".to_string(),
            stderr: "".to_string(),
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("Hello"));
        assert!(json.contains("0"));
    }

    #[test]
    fn should_get_default_shell() {
        let shell = get_default_shell();
        assert!(!shell.is_empty());
    }
}
