//! Workspace scripts commands - DISABLED
//!
//! This module is disabled because cortex_engine::workspace_scripts is not available in cortex-cli.
//! The workspace_scripts module exists in cortex-app but was not migrated to cortex-cli.
//!
//! To re-enable this feature, the workspace_scripts module would need to be copied from cortex-app
//! and all its dependencies resolved in cortex-cli's cortex-engine.

use serde::{Deserialize, Serialize};

use crate::error::CommandError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptOutput {
    pub success: bool,
    pub exit_code: Option<i32>,
    pub output: String,
    pub error: Option<String>,
}

/// Placeholder for run_setup_script - feature disabled
#[tauri::command]
pub async fn run_setup_script(_session_id: String) -> Result<ScriptOutput, CommandError> {
    Err(CommandError::EngineError(
        "Workspace scripts are not available in this build".to_string(),
    ))
}

/// Placeholder for run_dev_script - feature disabled
#[tauri::command]
pub async fn run_dev_script(_session_id: String) -> Result<ScriptOutput, CommandError> {
    Err(CommandError::EngineError(
        "Workspace scripts are not available in this build".to_string(),
    ))
}

/// Placeholder for run_archive_script - feature disabled
#[tauri::command]
pub async fn run_archive_script(_session_id: String) -> Result<ScriptOutput, CommandError> {
    Err(CommandError::EngineError(
        "Workspace scripts are not available in this build".to_string(),
    ))
}

/// Placeholder for check_scripts_exist - feature disabled
#[tauri::command]
pub async fn check_scripts_exist(_session_id: String) -> Result<bool, CommandError> {
    Err(CommandError::EngineError(
        "Workspace scripts are not available in this build".to_string(),
    ))
}
