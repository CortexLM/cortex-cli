//! OpenAI client implementation.

use async_trait::async_trait;
use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio_stream::Stream;

use super::types::*;
use super::{ModelClient, ResponseStream};
use crate::error::{CortexError, Result};

const DEFAULT_BASE_URL: &str = "https://api.openai.com/v1";

/// OpenAI API client.
pub struct OpenAiClient {
    model: String,
    api_key: String,
    base_url: String,
    client: Client,
    capabilities: ModelCapabilities,
}

impl OpenAiClient {
    /// Create a new OpenAI client.
    pub fn new(model: String, api_key: String, base_url: Option<String>) -> Self {
        let capabilities = Self::get_capabilities(&model);
        Self {
            model,
            api_key,
            base_url: base_url.unwrap_or_else(|| DEFAULT_BASE_URL.to_string()),
            client: Client::new(),
            capabilities,
        }
    }

    fn get_capabilities(model: &str) -> ModelCapabilities {
        match model {
            m if m.starts_with("gpt-4o") => ModelCapabilities {
                vision: true,
                tools: true,
                reasoning: false,
                context_window: 128_000,
                max_output_tokens: Some(16_384),
            },
            m if m.starts_with("gpt-4-turbo") => ModelCapabilities {
                vision: true,
                tools: true,
                reasoning: false,
                context_window: 128_000,
                max_output_tokens: Some(4_096),
            },
            m if m.starts_with("gpt-4") => ModelCapabilities {
                vision: false,
                tools: true,
                reasoning: false,
                context_window: 8_192,
                max_output_tokens: Some(4_096),
            },
            m if m.starts_with("o1") => ModelCapabilities {
                vision: true,
                tools: true,
                reasoning: true,
                context_window: 200_000,
                max_output_tokens: Some(100_000),
            },
            _ => ModelCapabilities {
                vision: false,
                tools: true,
                reasoning: false,
                context_window: 4_096,
                max_output_tokens: Some(4_096),
            },
        }
    }

    fn build_request(&self, request: &CompletionRequest) -> OpenAiRequest {
        OpenAiRequest {
            model: request.model.clone(),
            messages: request
                .messages
                .iter()
                .map(|m| OpenAiMessage::from(m.clone()))
                .collect(),
            max_tokens: request.max_tokens,
            temperature: request.temperature,
            tools: if request.tools.is_empty() {
                None
            } else {
                Some(request.tools.clone())
            },
            stream: Some(request.stream),
        }
    }
}

#[async_trait]
impl ModelClient for OpenAiClient {
    fn model(&self) -> &str {
        &self.model
    }

    fn provider(&self) -> &str {
        "openai"
    }

    fn capabilities(&self) -> &ModelCapabilities {
        &self.capabilities
    }

    async fn validate_auth(&self) -> Result<()> {
        // Make a lightweight models list request to validate the API key
        let response = self
            .client
            .get(format!("{}/models", self.base_url))
            .header("Authorization", format!("Bearer {}", self.api_key))
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await?;

        if response.status().is_success() {
            Ok(())
        } else if response.status() == reqwest::StatusCode::UNAUTHORIZED {
            Err(CortexError::AuthenticationError {
                message: "Invalid API key".to_string(),
            })
        } else {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            Err(CortexError::model(format!(
                "Auth validation failed {status}: {body}"
            )))
        }
    }

    async fn complete(&self, request: CompletionRequest) -> Result<ResponseStream> {
        let mut req = self.build_request(&request);
        req.stream = Some(true);

        let response = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&req)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(CortexError::model(format!(
                "OpenAI API error {status}: {body}"
            )));
        }

        let stream = response.bytes_stream();
        let event_stream = parse_sse_stream(stream);

        Ok(Box::pin(event_stream))
    }

    async fn complete_sync(&self, request: CompletionRequest) -> Result<CompletionResponse> {
        let mut req = self.build_request(&request);
        req.stream = Some(false);

        let response = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&req)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(CortexError::model(format!(
                "OpenAI API error {status}: {body}"
            )));
        }

        let api_response: OpenAiResponse = response.json().await?;
        Ok(api_response.into())
    }
}

// OpenAI API types

#[derive(Debug, Serialize)]
struct OpenAiRequest {
    model: String,
    messages: Vec<OpenAiMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<ToolDefinition>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize)]
struct OpenAiMessage {
    role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_calls: Option<Vec<ToolCall>>,
}

impl From<Message> for OpenAiMessage {
    fn from(msg: Message) -> Self {
        let role = match msg.role {
            MessageRole::System => "system",
            MessageRole::User => "user",
            MessageRole::Assistant => "assistant",
            MessageRole::Tool => "tool",
        };

        let content = match msg.content {
            MessageContent::Text(s) => Some(serde_json::Value::String(s)),
            MessageContent::Parts(parts) => Some(serde_json::to_value(parts).unwrap_or_default()),
            MessageContent::ToolResult { content, .. } => Some(serde_json::Value::String(content)),
            MessageContent::ToolCalls(_) => None,
        };

        Self {
            role: role.to_string(),
            content,
            tool_call_id: msg.tool_call_id,
            tool_calls: msg.tool_calls,
        }
    }
}

#[derive(Debug, Deserialize)]
struct OpenAiResponse {
    choices: Vec<OpenAiChoice>,
    usage: Option<OpenAiUsage>,
}

#[derive(Debug, Deserialize)]
struct OpenAiChoice {
    message: Option<OpenAiMessage>,
    delta: Option<OpenAiDelta>,
    finish_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OpenAiDelta {
    content: Option<String>,
    tool_calls: Option<Vec<OpenAiToolCallDelta>>,
}

#[derive(Debug, Deserialize)]
struct OpenAiToolCallDelta {
    index: usize,
    id: Option<String>,
    function: Option<OpenAiFunctionDelta>,
}

#[derive(Debug, Deserialize)]
struct OpenAiFunctionDelta {
    name: Option<String>,
    arguments: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OpenAiUsage {
    input_tokens: u32,
    output_tokens: u32,
    total_tokens: u32,
}

impl From<OpenAiResponse> for CompletionResponse {
    fn from(resp: OpenAiResponse) -> Self {
        let choice = resp.choices.into_iter().next();
        let finish_reason = choice
            .as_ref()
            .and_then(|c| c.finish_reason.as_ref())
            .map(|s| match s.as_str() {
                "stop" => FinishReason::Stop,
                "length" => FinishReason::Length,
                "tool_calls" => FinishReason::ToolCalls,
                "content_filter" => FinishReason::ContentFilter,
                _ => FinishReason::Stop,
            })
            .unwrap_or_default();

        let message = choice.and_then(|c| {
            c.message.map(|m| Message {
                role: match m.role.as_str() {
                    "assistant" => MessageRole::Assistant,
                    "user" => MessageRole::User,
                    "system" => MessageRole::System,
                    _ => MessageRole::Assistant,
                },
                content: m
                    .content
                    .map(|c| match c {
                        serde_json::Value::String(s) => MessageContent::Text(s),
                        _ => MessageContent::Text(c.to_string()),
                    })
                    .unwrap_or(MessageContent::Text(String::new())),
                tool_call_id: m.tool_call_id,
                tool_calls: m.tool_calls,
            })
        });

        let tool_calls = message
            .as_ref()
            .and_then(|m| m.tool_calls.clone())
            .unwrap_or_default();

        let usage = resp
            .usage
            .map(|u| TokenUsage {
                input_tokens: u.input_tokens as i64,
                output_tokens: u.output_tokens as i64,
                total_tokens: u.total_tokens as i64,
            })
            .unwrap_or_default();

        Self {
            message,
            usage,
            finish_reason,
            tool_calls,
        }
    }
}

/// Parse SSE stream into response events.
fn parse_sse_stream(
    stream: impl Stream<Item = std::result::Result<bytes::Bytes, reqwest::Error>> + Send + 'static,
) -> impl Stream<Item = Result<ResponseEvent>> + Send {
    async_stream::stream! {
        let mut stream = Box::pin(stream);
        let mut buffer = String::new();
        let mut tool_calls: Vec<(String, String, String)> = vec![]; // (id, name, args)

        while let Some(chunk) = stream.next().await {
            let chunk = match chunk {
                Ok(c) => c,
                Err(e) => {
                    yield Err(CortexError::Network(e));
                    continue;
                }
            };

            buffer.push_str(&String::from_utf8_lossy(&chunk));

            // Process complete SSE events
            while let Some(pos) = buffer.find("\n\n") {
                let event = buffer[..pos].to_string();
                buffer = buffer[pos + 2..].to_string();

                for line in event.lines() {
                    if let Some(data) = line.strip_prefix("data: ") {
                        if data == "[DONE]" {
                            // Emit any pending tool calls
                            for (id, name, args) in tool_calls.drain(..) {
                                yield Ok(ResponseEvent::ToolCall(ToolCallEvent {
                                    id,
                                    name,
                                    arguments: args,
                                }));
                            }
                            continue;
                        }

                        if let Ok(chunk) = serde_json::from_str::<OpenAiStreamChunk>(data)
                            && let Some(choice) = chunk.choices.first()
                                && let Some(delta) = &choice.delta {
                                    // Handle content delta
                                    if let Some(content) = &delta.content {
                                        yield Ok(ResponseEvent::Delta(content.clone()));
                                    }

                                    // Handle tool call deltas
                                    if let Some(tc_deltas) = &delta.tool_calls {
                                        for tc in tc_deltas {
                                            let idx = tc.index;
                                            while tool_calls.len() <= idx {
                                                tool_calls.push((String::new(), String::new(), String::new()));
                                            }

                                            if let Some(id) = &tc.id {
                                                tool_calls[idx].0 = id.clone();
                                            }
                                            if let Some(f) = &tc.function {
                                                if let Some(name) = &f.name {
                                                    tool_calls[idx].1 = name.clone();
                                                }
                                                if let Some(args) = &f.arguments {
                                                    tool_calls[idx].2.push_str(args);
                                                }
                                            }
                                        }
                                    }
                                }
                    }
                }
            }
        }
    }
}

#[derive(Debug, Deserialize)]
struct OpenAiStreamChunk {
    choices: Vec<OpenAiChoice>,
}
