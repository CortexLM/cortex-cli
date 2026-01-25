//! Linear integration commands - DISABLED
//!
//! This module is disabled because cortex_engine::linear is not available in cortex-cli.
//! The linear module exists in cortex-app but was not migrated to cortex-cli.
//! 
//! To re-enable this feature, the linear module would need to be copied from cortex-app
//! and all its dependencies resolved in cortex-cli's cortex-engine.

use crate::error::CommandError;

/// Placeholder for linear_set_token - feature disabled
#[tauri::command]
pub async fn linear_set_token(_token: String) -> Result<(), CommandError> {
    Err(CommandError::EngineError(
        "Linear integration is not available in this build".to_string(),
    ))
}

/// Placeholder for linear_logout - feature disabled
#[tauri::command]
pub async fn linear_logout() -> Result<(), CommandError> {
    Err(CommandError::EngineError(
        "Linear integration is not available in this build".to_string(),
    ))
}

/// Placeholder for linear_check_auth - feature disabled
#[tauri::command]
pub async fn linear_check_auth() -> Result<bool, CommandError> {
    Err(CommandError::EngineError(
        "Linear integration is not available in this build".to_string(),
    ))
}

/// Placeholder for linear_auth_url - feature disabled
#[tauri::command]
pub async fn linear_auth_url(
    _client_id: String,
    _redirect_uri: String,
    _state: String,
) -> Result<String, CommandError> {
    Err(CommandError::EngineError(
        "Linear integration is not available in this build".to_string(),
    ))
}

/// Placeholder for linear_exchange_token - feature disabled
#[tauri::command]
pub async fn linear_exchange_token(
    _code: String,
    _client_id: String,
    _client_secret: String,
    _redirect_uri: String,
) -> Result<String, CommandError> {
    Err(CommandError::EngineError(
        "Linear integration is not available in this build".to_string(),
    ))
}

/// Placeholder for linear_get_teams - feature disabled
#[tauri::command]
pub async fn linear_get_teams() -> Result<Vec<String>, CommandError> {
    Err(CommandError::EngineError(
        "Linear integration is not available in this build".to_string(),
    ))
}

/// Placeholder for linear_get_issues - feature disabled
#[tauri::command]
pub async fn linear_get_issues(_team_id: String) -> Result<Vec<String>, CommandError> {
    Err(CommandError::EngineError(
        "Linear integration is not available in this build".to_string(),
    ))
}

/// Placeholder for linear_get_issue_details - feature disabled
#[tauri::command]
pub async fn linear_get_issue_details(_issue_id: String) -> Result<String, CommandError> {
    Err(CommandError::EngineError(
        "Linear integration is not available in this build".to_string(),
    ))
}

/// Placeholder for linear_create_session_from_issue - feature disabled
#[tauri::command]
pub async fn linear_create_session_from_issue(_issue_id: String) -> Result<String, CommandError> {
    Err(CommandError::EngineError(
        "Linear integration is not available in this build".to_string(),
    ))
}
