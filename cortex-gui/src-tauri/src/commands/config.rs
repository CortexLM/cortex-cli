//! Session configuration and context override commands.
//!
//! Provides commands for modifying session context mid-conversation,
//! switching agents, and listing available models.

use std::path::PathBuf;

use cortex_protocol::{Op, Submission};
use serde::{Deserialize, Serialize};
use tauri::State;
use tracing::info;
use uuid::Uuid;

use crate::error::CommandError;
use crate::state::AppState;

/// Options for overriding the turn context.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TurnContextOverride {
    /// New working directory (optional)
    pub cwd: Option<String>,
    /// New model to use (optional)
    pub model: Option<String>,
    /// New approval policy (optional)
    #[serde(rename = "approval_policy")]
    pub approval_policy: Option<String>,
    /// New sandbox policy (optional)
    #[serde(rename = "sandbox_policy")]
    pub sandbox_policy: Option<String>,
}

/// Information about an available model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    /// Model identifier (e.g., "claude-3-sonnet")
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Model provider (e.g., "anthropic", "openai")
    pub provider: String,
    /// Context window size in tokens
    pub context_window: usize,
    /// Whether this model is currently available
    pub available: bool,
}

/// Information about an available agent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentInfo {
    /// Agent name
    pub name: String,
    /// Agent description
    pub description: Option<String>,
    /// Whether this is the currently active agent
    pub active: bool,
}

/// Update the context for the current turn.
///
/// This allows changing the working directory, model, or policies
/// mid-conversation without creating a new session.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session to update
/// * `context` - The context overrides to apply
#[tauri::command]
pub async fn update_session_context(
    state: State<'_, AppState>,
    session_id: String,
    context: TurnContextOverride,
) -> Result<(), CommandError> {
    info!(
        session_id = %session_id,
        has_cwd = context.cwd.is_some(),
        has_model = context.model.is_some(),
        has_approval_policy = context.approval_policy.is_some(),
        has_sandbox_policy = context.sandbox_policy.is_some(),
        "Updating session context"
    );

    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    // Convert cwd string to PathBuf if provided
    let cwd_path = context.cwd.map(PathBuf::from);

    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::OverrideTurnContext {
            cwd: cwd_path,
            model: context.model,
            approval_policy: None,
            sandbox_policy: None,
            effort: None,
            summary: None,
        },
    };

    submission_tx.send(submission).await.map_err(|e| {
        tracing::warn!(
            session_id = %session_id,
            error = %e,
            "Failed to update session context"
        );
        CommandError::CommunicationError(format!("Failed to update context: {}", e))
    })?;

    info!(session_id = %session_id, "Context update request sent");
    Ok(())
}

/// Switch to a different agent within a session.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session
/// * `agent_name` - Name of the agent to switch to
#[tauri::command]
pub async fn switch_agent(
    state: State<'_, AppState>,
    session_id: String,
    agent_name: String,
) -> Result<(), CommandError> {
    info!(
        session_id = %session_id,
        agent_name = %agent_name,
        "Switching agent"
    );

    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::SwitchAgent {
            name: agent_name.clone(),
        },
    };

    submission_tx.send(submission).await.map_err(|e| {
        tracing::warn!(
            session_id = %session_id,
            agent_name = %agent_name,
            error = %e,
            "Failed to switch agent"
        );
        CommandError::CommunicationError(format!("Failed to switch agent: {}", e))
    })?;

    info!(session_id = %session_id, agent_name = %agent_name, "Agent switch request sent");
    Ok(())
}

/// List available models.
///
/// Returns a list of models that can be used with the current
/// configuration and API keys.
#[tauri::command]
pub async fn list_available_models(
    _state: State<'_, AppState>,
) -> Result<Vec<ModelInfo>, CommandError> {
    info!("Listing available models");

    // Baseline models - in a full implementation this would
    // query the actual model providers
    let models = vec![
        ModelInfo {
            id: "claude-sonnet-4-20250514".to_string(),
            name: "Claude Sonnet 4".to_string(),
            provider: "anthropic".to_string(),
            context_window: 200_000,
            available: true,
        },
        ModelInfo {
            id: "claude-3-5-sonnet-20241022".to_string(),
            name: "Claude 3.5 Sonnet".to_string(),
            provider: "anthropic".to_string(),
            context_window: 200_000,
            available: true,
        },
        ModelInfo {
            id: "claude-3-opus-20240229".to_string(),
            name: "Claude 3 Opus".to_string(),
            provider: "anthropic".to_string(),
            context_window: 200_000,
            available: true,
        },
        ModelInfo {
            id: "gpt-4o".to_string(),
            name: "GPT-4o".to_string(),
            provider: "openai".to_string(),
            context_window: 128_000,
            available: true,
        },
        ModelInfo {
            id: "gpt-4-turbo".to_string(),
            name: "GPT-4 Turbo".to_string(),
            provider: "openai".to_string(),
            context_window: 128_000,
            available: true,
        },
    ];

    Ok(models)
}

/// List available agents.
///
/// Returns a list of configured agents that can be switched to.
#[tauri::command]
pub async fn list_available_agents(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<AgentInfo>, CommandError> {
    info!(session_id = %session_id, "Listing available agents");

    // Verify session exists
    {
        let sessions = state.sessions.read();
        sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
    }

    // Baseline agents - actual implementation would get from config
    let agents = vec![AgentInfo {
        name: "default".to_string(),
        description: Some("Default coding assistant".to_string()),
        active: true,
    }];

    Ok(agents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_serialize_model_info() {
        let model = ModelInfo {
            id: "test-model".to_string(),
            name: "Test Model".to_string(),
            provider: "test".to_string(),
            context_window: 100_000,
            available: true,
        };
        let json = serde_json::to_string(&model).expect("serialization should succeed");
        assert!(json.contains("test-model"));
        assert!(json.contains("100000"));
    }

    #[test]
    fn should_serialize_agent_info() {
        let agent = AgentInfo {
            name: "coder".to_string(),
            description: Some("A coding agent".to_string()),
            active: false,
        };
        let json = serde_json::to_string(&agent).expect("serialization should succeed");
        assert!(json.contains("coder"));
        assert!(json.contains("coding agent"));
    }

    #[test]
    fn should_serialize_context_override() {
        let context = TurnContextOverride {
            cwd: Some("/home/user".to_string()),
            model: Some("claude-3-sonnet".to_string()),
            approval_policy: None,
            sandbox_policy: None,
        };
        let json = serde_json::to_string(&context).expect("serialization should succeed");
        assert!(json.contains("/home/user"));
        assert!(json.contains("claude-3-sonnet"));
    }

    #[test]
    fn should_deserialize_context_override_with_defaults() {
        let json = r#"{"cwd": "/test"}"#;
        let context: TurnContextOverride =
            serde_json::from_str(json).expect("deserialization should succeed");
        assert_eq!(context.cwd, Some("/test".to_string()));
        assert!(context.model.is_none());
    }

    #[test]
    fn should_create_default_context_override() {
        let context = TurnContextOverride::default();
        assert!(context.cwd.is_none());
        assert!(context.model.is_none());
        assert!(context.approval_policy.is_none());
        assert!(context.sandbox_policy.is_none());
    }
}
