//! Linear integration commands.

use cortex_engine::linear::client::{Issue, IssueDetails, LinearClient, Team};
use keyring::Entry;
use serde::Deserialize;
use std::env;
use tauri::State;

use crate::error::CommandError;
use crate::state::AppState;

const SERVICE_NAME: &str = "cortex-linear";
const USER_NAME: &str = "auth-token";

/// Get Linear token from keychain or environment.
fn get_linear_token() -> Result<String, CommandError> {
    if let Ok(token) = env::var("LINEAR_API_KEY") {
        return Ok(token);
    }

    let entry = Entry::new(SERVICE_NAME, USER_NAME)
        .map_err(|e| CommandError::EngineError(format!("Failed to access keychain: {}", e)))?;

    match entry.get_password() {
        Ok(token) => Ok(token),
        Err(keyring::Error::NoEntry) => Err(CommandError::ValidationError(
            "Linear token not found. Please sign in.".to_string(),
        )),
        Err(e) => Err(CommandError::EngineError(format!(
            "Failed to retrieve token: {}",
            e
        ))),
    }
}

/// Store Linear token in keychain.
#[tauri::command]
pub async fn linear_set_token(token: String) -> Result<(), CommandError> {
    let entry = Entry::new(SERVICE_NAME, USER_NAME)
        .map_err(|e| CommandError::EngineError(format!("Failed to access keychain: {}", e)))?;

    entry
        .set_password(&token)
        .map_err(|e| CommandError::EngineError(format!("Failed to store token: {}", e)))?;

    Ok(())
}

/// Remove Linear token from keychain.
#[tauri::command]
pub async fn linear_logout() -> Result<(), CommandError> {
    let entry = Entry::new(SERVICE_NAME, USER_NAME)
        .map_err(|e| CommandError::EngineError(format!("Failed to access keychain: {}", e)))?;

    match entry.delete_credential() {
        Ok(_) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(CommandError::EngineError(format!(
            "Failed to delete token: {}",
            e
        ))),
    }
}

/// Check if user is authenticated with Linear.
#[tauri::command]
pub async fn linear_check_auth() -> Result<bool, CommandError> {
    match get_linear_token() {
        Ok(_) => Ok(true),
        Err(_) => Ok(false),
    }
}

/// Get Linear OAuth URL.
#[tauri::command]
pub async fn linear_auth_url(
    client_id: String,
    redirect_uri: String,
    state: String,
) -> Result<String, CommandError> {
    Ok(format!(
        "{}?client_id={}&redirect_uri={}&response_type=code&state={}&scope=read,write",
        cortex_engine::linear::client::LINEAR_OAUTH_AUTHORIZE,
        client_id,
        redirect_uri,
        state
    ))
}

/// Exchange OAuth code for token.
#[tauri::command]
pub async fn linear_exchange_token(
    code: String,
    client_id: String,
    client_secret: String,
    redirect_uri: String,
) -> Result<String, CommandError> {
    let client = reqwest::Client::new();

    let params = [
        ("code", code),
        ("client_id", client_id),
        ("client_secret", client_secret),
        ("redirect_uri", redirect_uri),
        ("grant_type", "authorization_code".to_string()),
    ];

    let response = client
        .post(cortex_engine::linear::client::LINEAR_OAUTH_TOKEN)
        .form(&params)
        .send()
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to send token request: {}", e)))?;

    if !response.status().is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(CommandError::EngineError(format!(
            "Token exchange failed: {}",
            body
        )));
    }

    #[derive(Deserialize)]
    struct TokenResponse {
        access_token: String,
    }

    let token_res: TokenResponse = response
        .json()
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to parse token response: {}", e)))?;

    linear_set_token(token_res.access_token.clone()).await?;

    Ok(token_res.access_token)
}

/// Get all teams.
#[tauri::command]
pub async fn linear_get_teams(_state: State<'_, AppState>) -> Result<Vec<Team>, CommandError> {
    let token = get_linear_token()?;
    let client = LinearClient::new(&token)
        .map_err(|e| CommandError::EngineError(format!("Failed to create Linear client: {}", e)))?;

    client
        .get_teams()
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to get teams: {}", e)))
}

/// Get issues for a team.
#[tauri::command]
pub async fn linear_get_issues(
    _state: State<'_, AppState>,
    team_id: String,
) -> Result<Vec<Issue>, CommandError> {
    let token = get_linear_token()?;
    let client = LinearClient::new(&token)
        .map_err(|e| CommandError::EngineError(format!("Failed to create Linear client: {}", e)))?;

    client
        .get_issues(&team_id)
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to get issues: {}", e)))
}

/// Get issue details.
#[tauri::command]
pub async fn linear_get_issue_details(
    _state: State<'_, AppState>,
    issue_id: String,
) -> Result<IssueDetails, CommandError> {
    let token = get_linear_token()?;
    let client = LinearClient::new(&token)
        .map_err(|e| CommandError::EngineError(format!("Failed to create Linear client: {}", e)))?;

    client
        .get_issue_details(&issue_id)
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to get issue details: {}", e)))
}

/// Create a session from a Linear issue.
#[tauri::command]
pub async fn linear_create_session_from_issue(
    _state: State<'_, AppState>,
    issue_id: String,
) -> Result<String, CommandError> {
    let token = get_linear_token()?;
    let client = LinearClient::new(&token)
        .map_err(|e| CommandError::EngineError(format!("Failed to create Linear client: {}", e)))?;

    let issue = client
        .get_issue_details(&issue_id)
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to get issue details: {}", e)))?;

    let prompt = format!(
        "I'm working on Linear issue {}: {}\n\nDescription:\n{}\n\nPlease help me implement this.",
        issue.identifier,
        issue.title,
        issue.description.unwrap_or_default()
    );

    Ok(prompt)
}
