//! JSON-RPC types and utilities for exec mode.

use cortex_protocol::{ConversationId, Event, EventMsg};
use serde::{Deserialize, Serialize};

/// JSON-RPC request.
#[derive(Debug, Deserialize)]
pub struct JsonRpcRequest {
    #[allow(dead_code)]
    pub jsonrpc: Option<String>,
    pub id: Option<serde_json::Value>,
    pub method: String,
    #[serde(default)]
    pub params: serde_json::Map<String, serde_json::Value>,
}

/// JSON-RPC response.
#[derive(Debug, Serialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

/// JSON-RPC error.
#[derive(Debug, Serialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

impl JsonRpcResponse {
    pub fn result(id: serde_json::Value, result: serde_json::Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn error(id: serde_json::Value, code: i32, message: String) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result: None,
            error: Some(JsonRpcError {
                code,
                message,
                data: None,
            }),
        }
    }

    pub fn notification(method: &str, params: serde_json::Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(null),
            result: Some(serde_json::json!({
                "method": method,
                "params": params,
            })),
            error: None,
        }
    }
}

/// Convert event to JSON-RPC notification.
pub fn event_to_jsonrpc(event: &Event, session_id: &ConversationId) -> JsonRpcResponse {
    let (method, params) = match &event.msg {
        EventMsg::AgentMessage(msg) => (
            "message",
            serde_json::json!({
                "role": "assistant",
                "id": msg.id,
                "content": msg.message,
                "session_id": session_id.to_string(),
            }),
        ),
        EventMsg::AgentMessageDelta(delta) => (
            "message_delta",
            serde_json::json!({
                "delta": delta.delta,
                "session_id": session_id.to_string(),
            }),
        ),
        EventMsg::ExecCommandBegin(cmd) => (
            "tool_call_start",
            serde_json::json!({
                "call_id": cmd.call_id,
                "tool": "Execute",
                "command": cmd.command,
                "cwd": cmd.cwd.display().to_string(),
            }),
        ),
        EventMsg::ExecCommandEnd(cmd) => (
            "tool_call_end",
            serde_json::json!({
                "call_id": cmd.call_id,
                "tool": "Execute",
                "exit_code": cmd.exit_code,
                "output": cmd.formatted_output,
                "duration_ms": cmd.duration_ms,
            }),
        ),
        EventMsg::McpToolCallBegin(mcp) => (
            "tool_call_start",
            serde_json::json!({
                "call_id": mcp.call_id,
                "tool": mcp.invocation.tool,
                "server": mcp.invocation.server,
                "arguments": mcp.invocation.arguments,
            }),
        ),
        EventMsg::McpToolCallEnd(mcp) => (
            "tool_call_end",
            serde_json::json!({
                "call_id": mcp.call_id,
                "tool": mcp.invocation.tool,
                "result": mcp.result,
                "duration_ms": mcp.duration_ms,
            }),
        ),
        EventMsg::TaskComplete(tc) => (
            "task_complete",
            serde_json::json!({
                "last_message": tc.last_agent_message,
                "session_id": session_id.to_string(),
            }),
        ),
        EventMsg::Error(e) => (
            "error",
            serde_json::json!({
                "message": e.message,
                "session_id": session_id.to_string(),
            }),
        ),
        _ => {
            return JsonRpcResponse::notification(
                "event",
                serde_json::json!({
                    "type": format!("{:?}", event.msg).split('(').next().unwrap_or("unknown"),
                    "session_id": session_id.to_string(),
                }),
            );
        }
    };

    JsonRpcResponse::notification(method, params)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_jsonrpc_response() {
        let result =
            JsonRpcResponse::result(serde_json::json!(1), serde_json::json!({"status": "ok"}));
        assert_eq!(result.jsonrpc, "2.0");
        assert!(result.result.is_some());
        assert!(result.error.is_none());

        let error =
            JsonRpcResponse::error(serde_json::json!(2), -32600, "Invalid request".to_string());
        assert!(error.result.is_none());
        assert!(error.error.is_some());
    }
}
