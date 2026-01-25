//! Plan mode commands for interactive planning before implementation.

use cortex_protocol::{Op, Submission};
use serde::{Deserialize, Serialize};
use tauri::State;
use tracing::info;
use uuid::Uuid;

use crate::error::CommandError;
use crate::state::AppState;

/// State of plan mode for a session.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum PlanModeState {
    /// Plan mode is inactive
    Inactive,
    /// Claude is creating a plan
    Planning,
    /// Waiting for user to answer a question
    AwaitingAnswer,
    /// Plan is complete, ready for execution
    PlanReady,
}

/// A question from Claude during planning.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanQuestion {
    /// Unique question ID
    pub id: String,
    /// The question text
    pub question: String,
    /// Suggested answers (if any)
    pub suggestions: Vec<String>,
    /// Whether this question is required
    pub required: bool,
}

/// The current plan state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanState {
    /// Current state of plan mode
    pub state: PlanModeState,
    /// Current plan summary (if any)
    pub summary: Option<String>,
    /// Pending questions
    pub questions: Vec<PlanQuestion>,
    /// Answered questions count
    pub answered_count: usize,
}

/// Toggle plan mode on/off for a session.
#[tauri::command]
pub async fn toggle_plan_mode(
    state: State<'_, AppState>,
    session_id: String,
    enabled: bool,
) -> Result<PlanModeState, CommandError> {
    info!(session_id = %session_id, enabled = enabled, "Toggling plan mode");

    // Verify session exists
    {
        let sessions = state.sessions.read();
        sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
    }

    // The actual plan mode toggle would be sent to the engine
    // For now, return the new state
    let new_state = if enabled {
        PlanModeState::Planning
    } else {
        PlanModeState::Inactive
    };

    info!(session_id = %session_id, new_state = ?new_state, "Plan mode toggled");
    Ok(new_state)
}

/// Get the current plan state for a session.
#[tauri::command]
pub async fn get_plan_state(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<PlanState, CommandError> {
    info!(session_id = %session_id, "Getting plan state");

    // Verify session exists
    {
        let sessions = state.sessions.read();
        sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
    }

    // Return current plan state (would be stored in session)
    Ok(PlanState {
        state: PlanModeState::Inactive,
        summary: None,
        questions: vec![],
        answered_count: 0,
    })
}

/// Answer a plan question.
#[tauri::command]
pub async fn answer_plan_question(
    state: State<'_, AppState>,
    session_id: String,
    question_id: String,
    answer: String,
) -> Result<(), CommandError> {
    info!(
        session_id = %session_id,
        question_id = %question_id,
        "Answering plan question"
    );

    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    // Send the answer as a user message with plan context
    // The engine would handle this specially in plan mode
    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::UserInput {
            items: vec![cortex_protocol::UserInput::Text { text: answer }],
        },
    };

    submission_tx.send(submission).await.map_err(|e| {
        tracing::warn!(session_id = %session_id, error = %e, "Failed to send answer");
        CommandError::CommunicationError(format!("Failed to send answer: {}", e))
    })?;

    info!(session_id = %session_id, "Plan answer sent");
    Ok(())
}

/// Execute the current plan.
#[tauri::command]
pub async fn execute_plan(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), CommandError> {
    info!(session_id = %session_id, "Executing plan");

    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    // Send a message to execute the plan
    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::UserInput {
            items: vec![cortex_protocol::UserInput::Text {
                text: "Please execute the plan now.".to_string(),
            }],
        },
    };

    submission_tx.send(submission).await.map_err(|e| {
        tracing::warn!(session_id = %session_id, error = %e, "Failed to execute plan");
        CommandError::CommunicationError(format!("Failed to execute plan: {}", e))
    })?;

    info!(session_id = %session_id, "Plan execution started");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_serialize_plan_mode_state() {
        let state = PlanModeState::AwaitingAnswer;
        let json = serde_json::to_string(&state).unwrap();
        assert_eq!(json, "\"awaiting_answer\"");
    }

    #[test]
    fn should_serialize_plan_question() {
        let question = PlanQuestion {
            id: "q1".to_string(),
            question: "What framework?".to_string(),
            suggestions: vec!["React".to_string(), "Vue".to_string()],
            required: true,
        };
        let json = serde_json::to_string(&question).unwrap();
        assert!(json.contains("What framework"));
        assert!(json.contains("React"));
    }
}
