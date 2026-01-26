//! MCP Elicitation client support for Cortex
//!
//! This module provides types and interfaces for handling elicitation requests
//! from MCP servers. Elicitation allows servers to request additional information
//! from users during tool execution.
//!
//! See: <https://modelcontextprotocol.io/specification/2025-06-18/client/elicitation>

use anyhow::Result;
use cortex_mcp_types::elicitation::{ElicitationRequestParams, ElicitationResult};
use cortex_mcp_types::RequestId;
use futures::future::BoxFuture;

/// Type alias for elicitation request parameters.
pub type Elicitation = ElicitationRequestParams;

/// Type alias for elicitation response.
pub type ElicitationResponse = ElicitationResult;

/// Interface for sending elicitation requests to the UI and awaiting a response.
///
/// This type represents a callback function that the MCP client uses to forward
/// elicitation requests from servers to the user interface. The function receives
/// the request ID and parameters, and returns a future that resolves to the user's
/// response.
///
/// # Example
///
/// ```ignore
/// let send_elicitation: SendElicitation = Box::new(|request_id, params| {
///     Box::pin(async move {
///         // Show dialog to user and get response
///         let user_response = show_elicitation_dialog(params.message).await?;
///         Ok(ElicitationResult::accept(user_response))
///     })
/// });
/// ```
pub type SendElicitation = Box<
    dyn Fn(RequestId, ElicitationRequestParams) -> BoxFuture<'static, Result<ElicitationResult>>
        + Send
        + Sync,
>;

/// Create a default elicitation handler that always declines.
///
/// This is useful for non-interactive contexts where elicitation is not supported.
pub fn declining_elicitation_handler() -> SendElicitation {
    Box::new(|_request_id, _params| {
        Box::pin(async move { Ok(ElicitationResult::decline()) })
    })
}

/// Create a default elicitation handler that always cancels.
///
/// This is useful when the client wants to abort any operation that requires
/// user interaction.
pub fn cancelling_elicitation_handler() -> SendElicitation {
    Box::new(|_request_id, _params| {
        Box::pin(async move { Ok(ElicitationResult::cancel()) })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_mcp_types::elicitation::ElicitationAction;

    #[tokio::test]
    async fn test_declining_handler() {
        let handler = declining_elicitation_handler();
        let params = ElicitationRequestParams::new("Test message");
        let result = handler(RequestId::from(1), params).await.unwrap();
        assert_eq!(result.action, ElicitationAction::Decline);
    }

    #[tokio::test]
    async fn test_cancelling_handler() {
        let handler = cancelling_elicitation_handler();
        let params = ElicitationRequestParams::new("Test message");
        let result = handler(RequestId::from(1), params).await.unwrap();
        assert_eq!(result.action, ElicitationAction::Cancel);
    }
}
