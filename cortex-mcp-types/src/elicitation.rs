//! MCP Elicitation support for Cortex
//!
//! Elicitation allows MCP servers to request additional information from clients
//! during tool execution. This enables interactive flows where the server needs
//! user input to proceed.
//!
//! See: <https://modelcontextprotocol.io/specification/2025-06-18/client/elicitation>

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Parameters for an elicitation request from server to client.
///
/// Servers send this to request additional information from the user.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElicitationRequestParams {
    /// The message to display to the user explaining what information is needed.
    pub message: String,
    /// Optional JSON Schema describing the expected response format.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requested_schema: Option<Value>,
}

impl ElicitationRequestParams {
    /// Create a new elicitation request with just a message.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            requested_schema: None,
        }
    }

    /// Add a requested schema to the elicitation request.
    pub fn with_schema(mut self, schema: Value) -> Self {
        self.requested_schema = Some(schema);
        self
    }
}

/// Result of an elicitation request from the client.
///
/// The client responds with the user's action and any provided content.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElicitationResult {
    /// The action the user took in response to the elicitation.
    pub action: ElicitationAction,
    /// The content provided by the user, if any.
    /// Present when action is `Accept` and the user provided data.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<Value>,
}

impl ElicitationResult {
    /// Create an accept result with content.
    pub fn accept(content: Value) -> Self {
        Self {
            action: ElicitationAction::Accept,
            content: Some(content),
        }
    }

    /// Create an accept result without content.
    pub fn accept_empty() -> Self {
        Self {
            action: ElicitationAction::Accept,
            content: None,
        }
    }

    /// Create a decline result.
    pub fn decline() -> Self {
        Self {
            action: ElicitationAction::Decline,
            content: None,
        }
    }

    /// Create a cancel result.
    pub fn cancel() -> Self {
        Self {
            action: ElicitationAction::Cancel,
            content: None,
        }
    }
}

/// The action taken by the user in response to an elicitation request.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ElicitationAction {
    /// User accepted and provided the requested information.
    Accept,
    /// User declined to provide information but wants to continue.
    Decline,
    /// User cancelled the operation entirely.
    Cancel,
}

impl std::fmt::Display for ElicitationAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Accept => write!(f, "accept"),
            Self::Decline => write!(f, "decline"),
            Self::Cancel => write!(f, "cancel"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_elicitation_request_params() {
        let params = ElicitationRequestParams::new("Please provide your API key");
        assert_eq!(params.message, "Please provide your API key");
        assert!(params.requested_schema.is_none());

        let params_with_schema =
            ElicitationRequestParams::new("Select an option").with_schema(serde_json::json!({
                "type": "object",
                "properties": {
                    "selection": {"type": "string"}
                }
            }));
        assert!(params_with_schema.requested_schema.is_some());
    }

    #[test]
    fn test_elicitation_result() {
        let accept = ElicitationResult::accept(serde_json::json!({"key": "value"}));
        assert_eq!(accept.action, ElicitationAction::Accept);
        assert!(accept.content.is_some());

        let decline = ElicitationResult::decline();
        assert_eq!(decline.action, ElicitationAction::Decline);
        assert!(decline.content.is_none());

        let cancel = ElicitationResult::cancel();
        assert_eq!(cancel.action, ElicitationAction::Cancel);
        assert!(cancel.content.is_none());
    }

    #[test]
    fn test_elicitation_action_serialization() {
        assert_eq!(
            serde_json::to_string(&ElicitationAction::Accept).unwrap(),
            "\"accept\""
        );
        assert_eq!(
            serde_json::to_string(&ElicitationAction::Decline).unwrap(),
            "\"decline\""
        );
        assert_eq!(
            serde_json::to_string(&ElicitationAction::Cancel).unwrap(),
            "\"cancel\""
        );
    }
}
