//! Tool approval commands for Tauri.
//!
//! Provides commands for approving or denying tool execution requests
//! from the cortex agent. Supports both simple boolean approvals and
//! extended decision types including session-wide approval and abort.

use cortex_protocol::{Op, ReviewDecision, Submission};
use serde::{Deserialize, Serialize};
use tauri::State;
use tracing::{info, warn};
use uuid::Uuid;

use crate::error::CommandError;
use crate::state::AppState;

/// Extended approval decision options for tool execution.
///
/// Maps directly to [`ReviewDecision`] from the protocol but provides
/// a clear frontend API with snake_case serialization for TypeScript.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExtendedApprovalDecision {
    /// Approve this single execution.
    Approved,
    /// Approve this tool for the rest of the session.
    ApprovedForSession,
    /// Deny this execution; agent should try something else.
    Denied,
    /// Abort the entire agent operation until next user input.
    Abort,
}

impl From<ExtendedApprovalDecision> for ReviewDecision {
    fn from(decision: ExtendedApprovalDecision) -> Self {
        match decision {
            ExtendedApprovalDecision::Approved => ReviewDecision::Approved,
            ExtendedApprovalDecision::ApprovedForSession => ReviewDecision::ApprovedForSession,
            ExtendedApprovalDecision::Denied => ReviewDecision::Denied,
            ExtendedApprovalDecision::Abort => ReviewDecision::Abort,
        }
    }
}

impl From<ReviewDecision> for ExtendedApprovalDecision {
    fn from(decision: ReviewDecision) -> Self {
        match decision {
            ReviewDecision::Approved => ExtendedApprovalDecision::Approved,
            ReviewDecision::ApprovedForSession => ExtendedApprovalDecision::ApprovedForSession,
            ReviewDecision::Denied => ExtendedApprovalDecision::Denied,
            ReviewDecision::Abort => ExtendedApprovalDecision::Abort,
        }
    }
}

/// Approves or denies a tool execution request (simple boolean API).
///
/// When the agent requests to execute a tool that requires user approval,
/// this command is used to respond to that request.
///
/// # Arguments
///
/// * `state` - Application state containing session storage
/// * `session_id` - The ID of the session containing the approval request
/// * `request_id` - The unique identifier of the approval request (call_id)
/// * `approved` - Whether to approve (true) or deny (false) the request
///
/// # Returns
///
/// Returns `Ok(())` on success, or an error if the session is not found
/// or the approval cannot be sent.
#[tauri::command]
pub async fn approve_tool(
    state: State<'_, AppState>,
    session_id: String,
    request_id: String,
    approved: bool,
) -> Result<(), CommandError> {
    info!(
        session_id = %session_id,
        request_id = %request_id,
        approved = approved,
        "Processing tool approval (simple)"
    );

    let decision = if approved {
        ExtendedApprovalDecision::Approved
    } else {
        ExtendedApprovalDecision::Denied
    };

    send_exec_approval(&state, &session_id, &request_id, decision).await
}

/// Approve or deny a tool execution with extended decision options.
///
/// Provides granular control over approval decisions including session-wide
/// approval and abort functionality.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session identifier
/// * `request_id` - The approval request ID (call_id)
/// * `decision` - The extended approval decision
///
/// # Decisions
///
/// - `approved` - Approve this single execution
/// - `approved_for_session` - Auto-approve this tool for the session
/// - `denied` - Deny and let agent try alternative
/// - `abort` - Abort the entire operation until next user input
#[tauri::command]
pub async fn approve_tool_extended(
    state: State<'_, AppState>,
    session_id: String,
    request_id: String,
    decision: ExtendedApprovalDecision,
) -> Result<(), CommandError> {
    info!(
        session_id = %session_id,
        request_id = %request_id,
        decision = ?decision,
        "Processing extended tool approval"
    );

    send_exec_approval(&state, &session_id, &request_id, decision).await
}

/// Approve or deny a file patch operation.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session identifier
/// * `request_id` - The approval request ID (call_id)
/// * `decision` - The approval decision
#[tauri::command]
pub async fn approve_patch(
    state: State<'_, AppState>,
    session_id: String,
    request_id: String,
    decision: ExtendedApprovalDecision,
) -> Result<(), CommandError> {
    info!(
        session_id = %session_id,
        request_id = %request_id,
        decision = ?decision,
        "Processing patch approval"
    );

    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.handle.submission_tx.clone()
    };

    let op = Op::PatchApproval {
        id: request_id.clone(),
        decision: decision.clone().into(),
    };

    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op,
    };

    submission_tx.send(submission).await.map_err(|e| {
        warn!(
            session_id = %session_id,
            request_id = %request_id,
            error = %e,
            "Failed to send patch approval"
        );
        CommandError::CommunicationError(format!("Failed to send patch approval: {}", e))
    })?;

    info!(
        session_id = %session_id,
        request_id = %request_id,
        "Patch approval sent successfully"
    );

    Ok(())
}

/// Internal helper to send an exec approval submission.
async fn send_exec_approval(
    state: &State<'_, AppState>,
    session_id: &str,
    request_id: &str,
    decision: ExtendedApprovalDecision,
) -> Result<(), CommandError> {
    let submission_tx = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.to_string()))?;
        managed.handle.submission_tx.clone()
    };

    let review_decision: ReviewDecision = decision.clone().into();

    let submission = Submission {
        id: Uuid::new_v4().to_string(),
        op: Op::ExecApproval {
            id: request_id.to_string(),
            decision: review_decision,
        },
    };

    submission_tx.send(submission).await.map_err(|e| {
        warn!(
            session_id = %session_id,
            request_id = %request_id,
            error = %e,
            "Failed to send exec approval"
        );
        CommandError::CommunicationError(format!("Failed to send approval: {}", e))
    })?;

    info!(
        session_id = %session_id,
        request_id = %request_id,
        decision = ?decision,
        "Exec approval sent successfully"
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_convert_decision_approved() {
        let extended = ExtendedApprovalDecision::Approved;
        let standard: ReviewDecision = extended.into();
        assert_eq!(standard, ReviewDecision::Approved);
    }

    #[test]
    fn should_convert_decision_approved_for_session() {
        let extended = ExtendedApprovalDecision::ApprovedForSession;
        let standard: ReviewDecision = extended.into();
        assert_eq!(standard, ReviewDecision::ApprovedForSession);
    }

    #[test]
    fn should_convert_decision_denied() {
        let extended = ExtendedApprovalDecision::Denied;
        let standard: ReviewDecision = extended.into();
        assert_eq!(standard, ReviewDecision::Denied);
    }

    #[test]
    fn should_convert_decision_abort() {
        let extended = ExtendedApprovalDecision::Abort;
        let standard: ReviewDecision = extended.into();
        assert_eq!(standard, ReviewDecision::Abort);
    }

    #[test]
    fn should_convert_review_decision_to_extended() {
        let review = ReviewDecision::ApprovedForSession;
        let extended: ExtendedApprovalDecision = review.into();
        assert_eq!(extended, ExtendedApprovalDecision::ApprovedForSession);
    }

    #[test]
    fn should_serialize_decision_approved() {
        let decision = ExtendedApprovalDecision::Approved;
        let json = serde_json::to_string(&decision).expect("serialize");
        assert_eq!(json, "\"approved\"");
    }

    #[test]
    fn should_serialize_decision_approved_for_session() {
        let decision = ExtendedApprovalDecision::ApprovedForSession;
        let json = serde_json::to_string(&decision).expect("serialize");
        assert_eq!(json, "\"approved_for_session\"");
    }

    #[test]
    fn should_serialize_decision_denied() {
        let decision = ExtendedApprovalDecision::Denied;
        let json = serde_json::to_string(&decision).expect("serialize");
        assert_eq!(json, "\"denied\"");
    }

    #[test]
    fn should_serialize_decision_abort() {
        let decision = ExtendedApprovalDecision::Abort;
        let json = serde_json::to_string(&decision).expect("serialize");
        assert_eq!(json, "\"abort\"");
    }

    #[test]
    fn should_deserialize_decision() {
        let json = "\"approved_for_session\"";
        let decision: ExtendedApprovalDecision = serde_json::from_str(json).expect("deserialize");
        assert_eq!(decision, ExtendedApprovalDecision::ApprovedForSession);
    }

    #[test]
    fn should_create_approved_decision_from_bool() {
        let decision = if true {
            ReviewDecision::Approved
        } else {
            ReviewDecision::Denied
        };
        assert_eq!(decision, ReviewDecision::Approved);
    }

    #[test]
    fn should_create_denied_decision_from_bool() {
        let decision = if false {
            ReviewDecision::Approved
        } else {
            ReviewDecision::Denied
        };
        assert_eq!(decision, ReviewDecision::Denied);
    }

    #[test]
    fn should_create_exec_approval_submission() {
        let request_id = "test-request-id".to_string();
        let submission = Submission {
            id: Uuid::new_v4().to_string(),
            op: Op::ExecApproval {
                id: request_id.clone(),
                decision: ReviewDecision::Approved,
            },
        };
        match submission.op {
            Op::ExecApproval { id, decision } => {
                assert_eq!(id, request_id);
                assert_eq!(decision, ReviewDecision::Approved);
            }
            _ => panic!("Expected ExecApproval op"),
        }
    }

    #[test]
    fn should_create_patch_approval_submission() {
        let request_id = "test-patch-id".to_string();
        let submission = Submission {
            id: Uuid::new_v4().to_string(),
            op: Op::PatchApproval {
                id: request_id.clone(),
                decision: ReviewDecision::ApprovedForSession,
            },
        };
        match submission.op {
            Op::PatchApproval { id, decision } => {
                assert_eq!(id, request_id);
                assert_eq!(decision, ReviewDecision::ApprovedForSession);
            }
            _ => panic!("Expected PatchApproval op"),
        }
    }
}
