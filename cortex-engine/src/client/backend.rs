//! Backend client - connects to the Cortex Backend API.
//!
//! This client routes all LLM requests through our centralized backend
//! instead of calling OpenAI/Anthropic directly.

use async_trait::async_trait;
use eventsource_stream::Eventsource;
use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio_stream::wrappers::ReceiverStream;

use super::{
    CompletionRequest, CompletionResponse, FinishReason, Message, MessageContent, MessageRole,
    ModelCapabilities, ModelClient, ResponseEvent, ResponseStream, TokenUsage, ToolCall,
    ToolCallEvent,
};
use crate::error::{CortexError, Result};

const DEFAULT_BACKEND_URL: &str = "http://localhost:8888";

/// Client that connects to the Cortex Backend.
pub struct BackendClient {
    client: Client,
    base_url: String,
    model: String,
    capabilities: ModelCapabilities,
    auth_token: Option<String>,
}

impl BackendClient {
    /// Create a new backend client.
    pub fn new(model: String, base_url: Option<String>) -> Self {
        // Configure client for real-time streaming (no buffering)
        let client = Client::builder()
            .tcp_nodelay(true) // Disable Nagle's algorithm for instant delivery
            .build()
            .unwrap_or_else(|_| Client::new());

        // Get auth token with priority:
        // 1. Environment variables (cortex_AUTH_TOKEN, cortex_API_KEY)
        // 2. System keyring (OAuth tokens from device flow login)
        let auth_token = std::env::var("cortex_AUTH_TOKEN")
            .or_else(|_| std::env::var("cortex_API_KEY"))
            .ok()
            .or_else(|| {
                // Fall back to keyring for OAuth tokens
                cortex_login::get_auth_token()
            });

        Self {
            client,
            base_url: base_url.unwrap_or_else(|| {
                std::env::var("cortex_BACKEND_URL")
                    .unwrap_or_else(|_| DEFAULT_BACKEND_URL.to_string())
            }),
            model,
            capabilities: ModelCapabilities {
                vision: true,
                tools: true,
                reasoning: false,
                context_window: 128_000,
                max_output_tokens: Some(4096),
            },
            auth_token,
        }
    }

    /// Set auth token.
    pub fn with_auth_token(mut self, token: String) -> Self {
        self.auth_token = Some(token);
        self
    }

    /// Check if the backend is available.
    pub async fn health_check(&self) -> Result<bool> {
        let url = format!("{}/health", self.base_url);
        let resp = self
            .client
            .get(&url)
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await
            .map_err(|e| CortexError::BackendUnavailable(e.to_string()))?;
        Ok(resp.status().is_success())
    }
}

#[derive(Debug, Serialize)]
struct BackendRequest {
    model: String,
    messages: Vec<BackendMessage>,
    stream: bool,
    max_tokens: Option<u32>,
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Serialize, Deserialize)]
struct BackendMessage {
    role: String,
    /// Content is always serialized (null for tool_calls-only messages)
    content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_calls: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Deserialize)]
struct BackendResponse {
    id: String,
    model: String,
    choices: Vec<BackendChoice>,
    usage: BackendUsage,
}

#[derive(Debug, Deserialize)]
struct BackendChoice {
    index: u32,
    message: BackendMessage,
    finish_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BackendUsage {
    prompt_tokens: u32,
    completion_tokens: u32,
    total_tokens: u32,
}

#[derive(Debug, Deserialize)]
struct StreamChunk {
    id: String,
    model: String,
    choices: Vec<StreamChoice>,
    #[serde(default)]
    usage: Option<BackendUsage>,
}

#[derive(Debug, Deserialize)]
struct StreamChoice {
    index: u32,
    delta: StreamDelta,
    finish_reason: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct StreamDelta {
    role: Option<String>,
    content: Option<String>,
    tool_calls: Option<Vec<ToolCallDelta>>,
}

#[derive(Debug, Deserialize)]
struct ToolCallDelta {
    index: u32,
    id: Option<String>,
    #[serde(rename = "type")]
    call_type: Option<String>,
    function: Option<FunctionDelta>,
}

#[derive(Debug, Deserialize)]
struct FunctionDelta {
    name: Option<String>,
    arguments: Option<String>,
}

fn convert_messages(messages: &[Message]) -> Vec<BackendMessage> {
    messages
        .iter()
        .map(|m| {
            let role = match m.role {
                MessageRole::System => "system",
                MessageRole::User => "user",
                MessageRole::Assistant => "assistant",
                MessageRole::Tool => "tool",
            };

            // Extract content and tool_call_id (which may be in MessageContent::ToolResult)
            let (content, embedded_tool_call_id) = match &m.content {
                MessageContent::Text(s) if s.is_empty() && m.tool_calls.is_some() => (None, None),
                MessageContent::Text(s) => (Some(s.clone()), None),
                MessageContent::Parts(parts) => {
                    let text = parts
                        .iter()
                        .filter_map(|p| {
                            if let super::ContentPart::Text { text, .. } = p {
                                Some(text.clone())
                            } else {
                                None
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    (if text.is_empty() { None } else { Some(text) }, None)
                }
                MessageContent::ToolResult {
                    tool_call_id,
                    content,
                } => (Some(content.clone()), Some(tool_call_id.clone())),
                MessageContent::ToolCalls(_) => (None, None),
            };

            // Use embedded tool_call_id if present, otherwise use m.tool_call_id
            let tool_call_id = embedded_tool_call_id.or_else(|| m.tool_call_id.clone());

            // Convert tool_calls to JSON if present
            let tool_calls: Option<Vec<serde_json::Value>> = m.tool_calls.as_ref().map(|tcs| {
                tcs.iter()
                    .map(|tc| {
                        serde_json::json!({
                            "id": tc.id,
                            "type": tc.call_type,
                            "function": {
                                "name": tc.function.name,
                                "arguments": tc.function.arguments
                            }
                        })
                    })
                    .collect()
            });

            BackendMessage {
                role: role.to_string(),
                content,
                tool_call_id,
                tool_calls,
            }
        })
        .collect()
}

#[async_trait]
impl ModelClient for BackendClient {
    fn model(&self) -> &str {
        &self.model
    }

    fn provider(&self) -> &str {
        "Cortex-backend"
    }

    fn capabilities(&self) -> &ModelCapabilities {
        &self.capabilities
    }

    async fn validate_auth(&self) -> Result<()> {
        // Use existing health_check to validate connectivity and auth
        match self.health_check().await {
            Ok(true) => Ok(()),
            Ok(false) => Err(CortexError::BackendUnavailable(
                "Backend health check failed".to_string(),
            )),
            Err(e) => Err(e),
        }
    }

    async fn complete(&self, request: CompletionRequest) -> Result<ResponseStream> {
        let url = format!("{}/api/v1/completions/stream", self.base_url);

        let tools: Option<Vec<serde_json::Value>> = if request.tools.is_empty() {
            None
        } else {
            Some(
                request
                    .tools
                    .iter()
                    .map(|tool| {
                        serde_json::json!({
                            "type": "function",
                            "function": {
                                "name": tool.function.name,
                                "description": tool.function.description,
                                "parameters": tool.function.parameters
                            }
                        })
                    })
                    .collect(),
            )
        };

        let messages = convert_messages(&request.messages);

        // Debug: log messages being sent
        tracing::debug!("Sending {} messages to backend", messages.len());
        for (i, msg) in messages.iter().enumerate() {
            tracing::debug!(
                "  Message {}: role={}, content={:?}, tool_call_id={:?}, has_tool_calls={}",
                i,
                msg.role,
                msg.content.as_ref().map(|c| if c.len() > 50 {
                    format!("{}...", &c[..50])
                } else {
                    c.clone()
                }),
                msg.tool_call_id,
                msg.tool_calls.is_some()
            );
        }

        let backend_req = BackendRequest {
            model: request.model.clone(),
            messages,
            stream: true,
            max_tokens: request.max_tokens,
            temperature: request.temperature,
            tools,
        };

        // Build request with optional auth header
        let mut request_builder = self.client.post(&url).json(&backend_req);
        if let Some(ref token) = self.auth_token {
            request_builder = request_builder.header("Authorization", format!("Bearer {}", token));
        }

        // Add timeout for the initial connection to avoid hanging if backend is down
        let resp =
            match tokio::time::timeout(std::time::Duration::from_secs(30), request_builder.send())
                .await
            {
                Ok(result) => result.map_err(|e| CortexError::BackendUnavailable(e.to_string()))?,
                Err(_) => {
                    return Err(CortexError::BackendUnavailable(
                        "Connection timeout - backend not responding".to_string(),
                    ));
                }
            };

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(CortexError::ProviderError {
                message: format!("Backend error {status}: {body}"),
            });
        }

        let (tx, rx) = tokio::sync::mpsc::channel::<Result<ResponseEvent>>(256);

        let stream = resp.bytes_stream().eventsource();

        tokio::spawn(async move {
            tokio::pin!(stream);

            let mut tool_calls: Vec<ToolCall> = Vec::new();
            let mut current_tool_args: std::collections::HashMap<u32, String> =
                std::collections::HashMap::new();

            while let Some(event) = stream.next().await {
                match event {
                    Ok(ev) => {
                        if ev.data == "[DONE]" {
                            // Send any accumulated tool calls
                            for tc in tool_calls.drain(..) {
                                let _ = tx.try_send(Ok(ResponseEvent::ToolCall(ToolCallEvent {
                                    id: tc.id,
                                    name: tc.function.name,
                                    arguments: tc.function.arguments,
                                })));
                            }
                            break;
                        }

                        match serde_json::from_str::<StreamChunk>(&ev.data) {
                            Ok(chunk) => {
                                let chunk_usage = chunk.usage;
                                for choice in chunk.choices {
                                    // Handle content delta - non-blocking for real-time streaming
                                    if let Some(content) = choice.delta.content
                                        && !content.is_empty()
                                        && tx.try_send(Ok(ResponseEvent::Delta(content))).is_err()
                                    {
                                        return;
                                    }

                                    // Handle tool calls
                                    if let Some(tc_deltas) = choice.delta.tool_calls {
                                        tracing::info!(
                                            "Received {} tool call deltas",
                                            tc_deltas.len()
                                        );
                                        for tc_delta in tc_deltas {
                                            let idx = tc_delta.index as usize;

                                            // Extend tool_calls if needed
                                            while tool_calls.len() <= idx {
                                                tool_calls.push(ToolCall {
                                                    id: String::new(),
                                                    call_type: "function".to_string(),
                                                    function: super::FunctionCall {
                                                        name: String::new(),
                                                        arguments: String::new(),
                                                    },
                                                });
                                            }

                                            if let Some(id) = tc_delta.id {
                                                tool_calls[idx].id = id;
                                            }
                                            if let Some(func) = tc_delta.function {
                                                if let Some(name) = func.name {
                                                    tool_calls[idx].function.name = name;
                                                }
                                                if let Some(args) = func.arguments {
                                                    let entry = current_tool_args
                                                        .entry(tc_delta.index)
                                                        .or_default();
                                                    entry.push_str(&args);
                                                    tool_calls[idx].function.arguments =
                                                        entry.clone();
                                                }
                                            }
                                        }
                                    }

                                    // Handle finish
                                    if let Some(ref reason) = choice.finish_reason {
                                        tracing::info!(
                                            "Finish reason: {}, tool_calls count: {}",
                                            reason,
                                            tool_calls.len()
                                        );
                                        if reason == "tool_calls" {
                                            tracing::info!(
                                                "Sending {} tool calls to session",
                                                tool_calls.len()
                                            );
                                            for tc in tool_calls.drain(..) {
                                                tracing::info!(
                                                    "Sending tool call: {} with args: {}",
                                                    tc.function.name,
                                                    tc.function.arguments
                                                );
                                                if let Err(e) = tx.try_send(Ok(
                                                    ResponseEvent::ToolCall(ToolCallEvent {
                                                        id: tc.id.clone(),
                                                        name: tc.function.name.clone(),
                                                        arguments: tc.function.arguments.clone(),
                                                    }),
                                                )) {
                                                    tracing::error!(
                                                        "Failed to send tool call: {}",
                                                        e
                                                    );
                                                }
                                            }
                                        }

                                        let usage = chunk_usage
                                            .as_ref()
                                            .map(|u| TokenUsage {
                                                input_tokens: u.prompt_tokens as i64,
                                                output_tokens: u.completion_tokens as i64,
                                                total_tokens: u.total_tokens as i64,
                                            })
                                            .unwrap_or_default();

                                        let _ = tx.try_send(Ok(ResponseEvent::Done(
                                            CompletionResponse {
                                                message: None,
                                                usage,
                                                finish_reason: FinishReason::Stop,
                                                tool_calls: vec![],
                                            },
                                        )));
                                    }
                                }
                            }
                            Err(e) => {
                                tracing::warn!("Failed to parse stream chunk: {} - {}", e, ev.data);
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx.try_send(Err(CortexError::ProviderError {
                            message: e.to_string(),
                        }));
                        break;
                    }
                }
            }
        });

        Ok(Box::pin(ReceiverStream::new(rx)))
    }

    async fn complete_sync(&self, request: CompletionRequest) -> Result<CompletionResponse> {
        let url = format!("{}/api/v1/completions", self.base_url);

        let tools: Option<Vec<serde_json::Value>> = if request.tools.is_empty() {
            None
        } else {
            Some(
                request
                    .tools
                    .iter()
                    .map(|tool| {
                        serde_json::json!({
                            "type": "function",
                            "function": {
                                "name": tool.function.name,
                                "description": tool.function.description,
                                "parameters": tool.function.parameters
                            }
                        })
                    })
                    .collect(),
            )
        };

        let backend_req = BackendRequest {
            model: request.model.clone(),
            messages: convert_messages(&request.messages),
            stream: false,
            max_tokens: request.max_tokens,
            temperature: request.temperature,
            tools,
        };

        let mut request_builder = self.client.post(&url).json(&backend_req);
        if let Some(ref token) = self.auth_token {
            request_builder = request_builder.header("Authorization", format!("Bearer {}", token));
        }

        let resp = request_builder
            .send()
            .await
            .map_err(|e| CortexError::BackendUnavailable(e.to_string()))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(CortexError::ProviderError {
                message: format!("Backend error {status}: {body}"),
            });
        }

        let backend_resp: BackendResponse =
            resp.json().await.map_err(|e| CortexError::ProviderError {
                message: e.to_string(),
            })?;

        // Get the first choice's content
        let message = backend_resp.choices.first().map(|c| {
            let role = match c.message.role.as_str() {
                "system" => MessageRole::System,
                "user" => MessageRole::User,
                "assistant" => MessageRole::Assistant,
                "tool" => MessageRole::Tool,
                _ => MessageRole::Assistant,
            };
            Message {
                role,
                content: MessageContent::Text(c.message.content.clone().unwrap_or_default()),
                tool_call_id: None,
                tool_calls: None,
            }
        });

        let finish_reason = backend_resp
            .choices
            .first()
            .and_then(|c| c.finish_reason.as_ref())
            .map(|r| match r.as_str() {
                "stop" => FinishReason::Stop,
                "length" => FinishReason::Length,
                "tool_calls" => FinishReason::ToolCalls,
                "content_filter" => FinishReason::ContentFilter,
                _ => FinishReason::Stop,
            })
            .unwrap_or(FinishReason::Stop);

        Ok(CompletionResponse {
            message,
            usage: TokenUsage {
                input_tokens: backend_resp.usage.prompt_tokens as i64,
                output_tokens: backend_resp.usage.completion_tokens as i64,
                total_tokens: backend_resp.usage.total_tokens as i64,
            },
            finish_reason,
            tool_calls: vec![],
        })
    }
}
