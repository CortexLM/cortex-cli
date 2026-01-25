use cortex_engine::workspace_scripts::{ScriptType, WorkspaceScriptsConfig};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Stdio;
use tauri::{AppHandle, Emitter, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::time::{Duration, timeout};
use tracing::{error, info};

use crate::error::CommandError;
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptOutput {
    pub success: bool,
    pub exit_code: Option<i32>,
    pub output: String,
    pub error: Option<String>,
}

#[tauri::command]
pub async fn run_setup_script(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
) -> Result<ScriptOutput, CommandError> {
    execute_workspace_script(app, state, session_id, ScriptType::Setup).await
}

#[tauri::command]
pub async fn run_dev_script(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
) -> Result<ScriptOutput, CommandError> {
    execute_workspace_script(app, state, session_id, ScriptType::Run).await
}

#[tauri::command]
pub async fn run_archive_script(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
) -> Result<ScriptOutput, CommandError> {
    execute_workspace_script(app, state, session_id, ScriptType::Archive).await
}

async fn execute_workspace_script(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    script_type: ScriptType,
) -> Result<ScriptOutput, CommandError> {
    info!(
        session_id = %session_id,
        script_type = ?script_type,
        "Executing workspace script"
    );

    let cwd = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.info.cwd.clone()
    };

    let scripts_path = PathBuf::from(&cwd).join(".cortex").join("scripts.json");
    let config = WorkspaceScriptsConfig::load_from_file(&scripts_path)
        .map_err(|e| CommandError::EngineError(format!("Failed to load scripts config: {e}")))?;

    let script = config.get_script(script_type.clone()).ok_or_else(|| {
        CommandError::EngineError(format!("No {:?} script configured", script_type))
    })?;

    let mut cmd = Command::new(&script.command);
    cmd.current_dir(&cwd);
    cmd.args(&script.args);

    for (key, value) in &script.env {
        cmd.env(key, value);
    }

    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    cmd.stdin(Stdio::null());

    let mut child = cmd
        .spawn()
        .map_err(|e| CommandError::EngineError(format!("Failed to spawn script process: {e}")))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| CommandError::EngineError("Failed to capture stdout".to_string()))?;

    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| CommandError::EngineError("Failed to capture stderr".to_string()))?;

    let session_id_clone = session_id.clone();
    let app_clone = app.clone();

    tokio::spawn(async move {
        let mut stdout_reader = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = stdout_reader.next_line().await {
            let _ = app_clone.emit(&format!("script-output-{}", session_id_clone), line);
        }
    });

    let session_id_clone = session_id.clone();
    let app_clone = app.clone();

    tokio::spawn(async move {
        let mut stderr_reader = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = stderr_reader.next_line().await {
            let _ = app_clone.emit(&format!("script-error-{}", session_id_clone), line);
        }
    });

    let timeout_duration = if script.timeout_secs > 0 {
        Duration::from_secs(script.timeout_secs)
    } else {
        Duration::from_secs(u64::MAX)
    };

    let status_result = timeout(timeout_duration, child.wait()).await;

    let output = match status_result {
        Ok(Ok(status)) => ScriptOutput {
            success: status.success(),
            exit_code: status.code(),
            output: format!("Script completed with exit code: {:?}", status.code()),
            error: None,
        },
        Ok(Err(e)) => {
            error!(error = %e, "Script execution failed");
            ScriptOutput {
                success: false,
                exit_code: None,
                output: String::new(),
                error: Some(format!("Execution error: {e}")),
            }
        }
        Err(_) => {
            let _ = child.kill().await;
            ScriptOutput {
                success: false,
                exit_code: None,
                output: String::new(),
                error: Some(format!("Script timeout after {}s", script.timeout_secs)),
            }
        }
    };

    Ok(output)
}

#[tauri::command]
pub async fn check_scripts_exist(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<bool, CommandError> {
    let cwd = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.info.cwd.clone()
    };

    let scripts_path = PathBuf::from(&cwd).join(".cortex").join("scripts.json");
    Ok(scripts_path.exists())
}
