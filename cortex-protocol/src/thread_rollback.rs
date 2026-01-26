//! Thread Rollback Types for Backtrack System.
//!
//! These types define the protocol messages for rolling back conversation
//! history to a previous point (backtracking).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

// ============================================================
// Thread Rollback Operation (User -> Agent)
// ============================================================

/// Thread rollback request - rolls back to a specific number of turns ago.
///
/// This is submitted as part of `Op::ThreadRollback` in the main protocol.
///
/// # Example
///
/// To roll back 2 turns (remove the last 2 user messages and their responses):
/// ```ignore
/// Op::ThreadRollback { num_turns: 2 }
/// ```
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ThreadRollbackRequest {
    /// Number of turns to roll back (1 = most recent turn).
    pub num_turns: u32,
    /// Optional: specific turn ID to roll back to (alternative to num_turns).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_turn_id: Option<String>,
}

// ============================================================
// Thread Rollback Events (Agent -> User)
// ============================================================

/// Event sent when a thread rollback operation starts.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ThreadRollbackStartedEvent {
    /// The number of turns being rolled back.
    pub num_turns: u32,
    /// Optional message to display.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Event sent when a thread rollback operation completes successfully.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ThreadRollbackCompletedEvent {
    /// Whether the rollback was successful.
    pub success: bool,
    /// The number of turns that were rolled back.
    pub turns_removed: u32,
    /// The new turn count after rollback.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new_turn_count: Option<u32>,
    /// Optional message to display.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Event sent when a thread rollback operation fails.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct ThreadRollbackFailedEvent {
    /// Error message describing why the rollback failed.
    pub error: String,
    /// Whether the failure is recoverable (can retry).
    #[serde(default)]
    pub recoverable: bool,
}

// ============================================================
// Helper Types
// ============================================================

/// Information about a rollback point in the conversation.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct RollbackPoint {
    /// Unique identifier for this turn.
    pub turn_id: String,
    /// Index of this turn (0 = oldest).
    pub turn_index: usize,
    /// Preview of the user message at this turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_preview: Option<String>,
    /// ISO 8601 timestamp when this turn occurred.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
}

/// Response to a request for available rollback points.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
pub struct RollbackPointsResponse {
    /// Available rollback points, ordered from most recent to oldest.
    pub points: Vec<RollbackPoint>,
    /// Current turn index.
    pub current_turn: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rollback_request_serialization() {
        let request = ThreadRollbackRequest {
            num_turns: 2,
            target_turn_id: None,
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("\"num_turns\":2"));

        let parsed: ThreadRollbackRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.num_turns, 2);
    }

    #[test]
    fn test_rollback_completed_event() {
        let event = ThreadRollbackCompletedEvent {
            success: true,
            turns_removed: 2,
            new_turn_count: Some(5),
            message: Some("Rolled back 2 turns".to_string()),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("\"success\":true"));
        assert!(json.contains("\"turns_removed\":2"));
    }

    #[test]
    fn test_rollback_point() {
        let point = RollbackPoint {
            turn_id: "turn_123".to_string(),
            turn_index: 3,
            message_preview: Some("What is...".to_string()),
            timestamp: None,
        };
        let json = serde_json::to_string(&point).unwrap();
        assert!(json.contains("\"turn_id\":\"turn_123\""));
    }
}
