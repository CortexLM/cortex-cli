//! Trait for OpenAI-compatible API clients.
//!
//! This module provides a generic trait that can be implemented by any provider
//! that uses an OpenAI-compatible API (OpenAI, Groq, Together, etc.).

use async_trait::async_trait;
use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio_stream::Stream;

use super::types::*;
use super::{ModelClient, ResponseStream};
use crate::error::{CortexError, Result};

/// Trait for clients compatible with OpenAI's API format.
///
/// Implement this trait to get automatic `ModelClient` implementation
/// for any provider using the OpenAI API format.
pub trait OpenAICompatibleClient: Send + Sync {
    /// Get the base URL for the API (e.g., "https://api.groq.com/openai/v1").
    fn base_url(&self) -> &str;

    /// Get the API key for authentication.
    fn api_key(&self) -> &str;

    /// Get the model name.
    fn model(&self) -> &str;

    /// Get the HTTP client.
    fn http_client(&self) -> &Client;

    /// Get the provider name (e.g., "groq", "openai").
    fn provider_name(&self) -> &str;

    /// Get model capabilities.
    fn capabilities(&self) -> &ModelCapabilities;

    /// Get additional headers to include in requests.
    /// Override this to add provider-specific headers.
    fn additional_headers(&self) -> Vec<(String, String)> {
        vec![]
    }
}

/// OpenAI API request format.
#[derive(Debug, Serialize)]
pub struct OpenAIRequest {
    pub model: String,
    pub messages: Vec<OpenAIMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<ToolDefinition>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
}

/// OpenAI message format.
#[derive(Debug, Serialize, Deserialize)]
pub struct OpenAIMessage {
    pub role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
}

impl From<Message> for OpenAIMessage {
    fn from(msg: Message) -> Self {
        let role = match msg.role {
            MessageRole::System => "system",
            MessageRole::User => "user",
            MessageRole::Assistant => "assistant",
            MessageRole::Tool => "tool",
        };

        let has_tool_calls = msg
            .tool_calls
            .as_ref()
            .map(|tc| !tc.is_empty())
            .unwrap_or(false);

        // Extract content and potentially override tool_call_id from ToolResult variant
        // IMPORTANT: Anthropic/Bedrock/Google reject messages with empty content
        let (content, tool_call_id_override) = match msg.content {
            MessageContent::Text(s) => {
                if s.is_empty() {
                    // For assistant messages with tool_calls, use explicit null
                    // For other empty messages, use None (will be filtered later)
                    if has_tool_calls {
                        (Some(serde_json::Value::Null), None)
                    } else {
                        (None, None)
                    }
                } else {
                    (Some(serde_json::Value::String(s)), None)
                }
            }
            MessageContent::Parts(parts) => {
                // Filter out empty parts and skip if no content
                if parts.is_empty() {
                    if has_tool_calls {
                        (Some(serde_json::Value::Null), None)
                    } else {
                        (None, None)
                    }
                } else {
                    (Some(serde_json::to_value(parts).unwrap_or_default()), None)
                }
            }
            MessageContent::ToolResult {
                content,
                tool_call_id,
            } => {
                // ToolResult has its own tool_call_id - use it if msg.tool_call_id is None
                // Even empty tool results should be included (they convey the tool ran)
                (Some(serde_json::Value::String(content)), Some(tool_call_id))
            }
            MessageContent::ToolCalls(_) => {
                // ToolCalls content type - content should be null since calls are in tool_calls field
                if has_tool_calls {
                    (Some(serde_json::Value::Null), None)
                } else {
                    (None, None)
                }
            }
        };

        // Use message's tool_call_id, or fall back to the one from ToolResult content
        let final_tool_call_id = msg.tool_call_id.or(tool_call_id_override);

        Self {
            role: role.to_string(),
            content,
            tool_call_id: final_tool_call_id,
            tool_calls: msg.tool_calls,
        }
    }
}

/// OpenAI API response format.
#[derive(Debug, Deserialize)]
pub struct OpenAIResponse {
    pub choices: Vec<OpenAIChoice>,
    pub usage: Option<OpenAIUsage>,
}

/// OpenAI choice in response.
#[derive(Debug, Deserialize)]
pub struct OpenAIChoice {
    pub message: Option<OpenAIMessage>,
    pub delta: Option<OpenAIDelta>,
    pub finish_reason: Option<String>,
}

/// OpenAI delta for streaming.
#[derive(Debug, Deserialize)]
pub struct OpenAIDelta {
    pub content: Option<String>,
    pub tool_calls: Option<Vec<OpenAIToolCallDelta>>,
}

/// OpenAI tool call delta for streaming.
#[derive(Debug, Deserialize)]
pub struct OpenAIToolCallDelta {
    pub index: usize,
    pub id: Option<String>,
    pub function: Option<OpenAIFunctionDelta>,
}

/// OpenAI function delta for streaming.
#[derive(Debug, Deserialize)]
pub struct OpenAIFunctionDelta {
    pub name: Option<String>,
    pub arguments: Option<String>,
}

/// OpenAI usage statistics.
#[derive(Debug, Deserialize)]
pub struct OpenAIUsage {
    pub prompt_tokens: Option<u32>,
    pub completion_tokens: Option<u32>,
    pub total_tokens: Option<u32>,
    // Groq uses different field names
    #[serde(alias = "input_tokens")]
    pub input_tokens: Option<u32>,
    #[serde(alias = "output_tokens")]
    pub output_tokens: Option<u32>,
}

impl OpenAIUsage {
    /// Get input tokens (handles both OpenAI and Groq formats).
    pub fn get_input_tokens(&self) -> u32 {
        self.prompt_tokens.or(self.input_tokens).unwrap_or(0)
    }

    /// Get output tokens (handles both OpenAI and Groq formats).
    pub fn get_output_tokens(&self) -> u32 {
        self.completion_tokens.or(self.output_tokens).unwrap_or(0)
    }

    /// Get total tokens.
    pub fn get_total_tokens(&self) -> u32 {
        self.total_tokens
            .unwrap_or_else(|| self.get_input_tokens() + self.get_output_tokens())
    }
}

/// OpenAI streaming chunk.
#[derive(Debug, Deserialize)]
pub struct OpenAIStreamChunk {
    pub choices: Vec<OpenAIChoice>,
}

impl From<OpenAIResponse> for CompletionResponse {
    fn from(resp: OpenAIResponse) -> Self {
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
                input_tokens: u.get_input_tokens() as i64,
                output_tokens: u.get_output_tokens() as i64,
                total_tokens: u.get_total_tokens() as i64,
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

/// Build an OpenAI-compatible request from a completion request.
pub fn build_openai_request(request: &CompletionRequest) -> OpenAIRequest {
    OpenAIRequest {
        model: request.model.clone(),
        messages: request
            .messages
            .iter()
            .map(|m| OpenAIMessage::from(m.clone()))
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

/// Parse SSE stream into response events.
pub fn parse_sse_stream(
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

                        if let Ok(chunk) = serde_json::from_str::<OpenAIStreamChunk>(data)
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

/// Blanket implementation of ModelClient for all OpenAI-compatible clients.
#[async_trait]
impl<T: OpenAICompatibleClient> ModelClient for T {
    fn model(&self) -> &str {
        OpenAICompatibleClient::model(self)
    }

    fn provider(&self) -> &str {
        self.provider_name()
    }

    fn capabilities(&self) -> &ModelCapabilities {
        OpenAICompatibleClient::capabilities(self)
    }

    async fn validate_auth(&self) -> Result<()> {
        // Make a lightweight models list request to validate the API key
        let mut http_request = self
            .http_client()
            .get(format!("{}/models", self.base_url()))
            .header("Authorization", format!("Bearer {}", self.api_key()))
            .timeout(std::time::Duration::from_secs(10));

        // Add any provider-specific headers
        for (key, value) in self.additional_headers() {
            http_request = http_request.header(&key, &value);
        }

        let response = http_request.send().await?;

        if response.status().is_success() {
            Ok(())
        } else if response.status() == reqwest::StatusCode::UNAUTHORIZED {
            Err(CortexError::AuthenticationError {
                message: format!("{} API key is invalid", self.provider_name()),
            })
        } else {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            Err(CortexError::model(format!(
                "{} auth validation failed {status}: {body}",
                self.provider_name()
            )))
        }
    }

    async fn complete(&self, request: CompletionRequest) -> Result<ResponseStream> {
        let mut req = build_openai_request(&request);
        req.stream = Some(true);

        let mut http_request = self
            .http_client()
            .post(format!("{}/chat/completions", self.base_url()))
            .header("Authorization", format!("Bearer {}", self.api_key()))
            .header("Content-Type", "application/json");

        // Add any provider-specific headers
        for (key, value) in self.additional_headers() {
            http_request = http_request.header(&key, &value);
        }

        let response = http_request.json(&req).send().await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(CortexError::model(format!(
                "{} API error {status}: {body}",
                self.provider_name()
            )));
        }

        let stream = response.bytes_stream();
        let event_stream = parse_sse_stream(stream);

        Ok(Box::pin(event_stream))
    }

    async fn complete_sync(&self, request: CompletionRequest) -> Result<CompletionResponse> {
        let mut req = build_openai_request(&request);
        req.stream = Some(false);

        let mut http_request = self
            .http_client()
            .post(format!("{}/chat/completions", self.base_url()))
            .header("Authorization", format!("Bearer {}", self.api_key()))
            .header("Content-Type", "application/json");

        // Add any provider-specific headers
        for (key, value) in self.additional_headers() {
            http_request = http_request.header(&key, &value);
        }

        let response = http_request.json(&req).send().await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(CortexError::model(format!(
                "{} API error {status}: {body}",
                self.provider_name()
            )));
        }

        let api_response: OpenAIResponse = response.json().await?;
        Ok(api_response.into())
    }
}

/// Rate limit information from API response headers.
#[derive(Debug, Clone, Default)]
pub struct RateLimitInfo {
    /// Maximum requests allowed.
    pub limit_requests: Option<u32>,
    /// Remaining requests.
    pub remaining_requests: Option<u32>,
    /// Time until reset (in seconds).
    pub reset_requests_seconds: Option<f64>,
    /// Maximum tokens per minute.
    pub limit_tokens: Option<u32>,
    /// Remaining tokens.
    pub remaining_tokens: Option<u32>,
}

impl RateLimitInfo {
    /// Parse rate limit info from response headers.
    pub fn from_headers(headers: &reqwest::header::HeaderMap) -> Self {
        Self {
            limit_requests: headers
                .get("x-ratelimit-limit-requests")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse().ok()),
            remaining_requests: headers
                .get("x-ratelimit-remaining-requests")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse().ok()),
            reset_requests_seconds: headers
                .get("x-ratelimit-reset-requests")
                .and_then(|v| v.to_str().ok())
                .and_then(parse_duration_to_seconds),
            limit_tokens: headers
                .get("x-ratelimit-limit-tokens")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse().ok()),
            remaining_tokens: headers
                .get("x-ratelimit-remaining-tokens")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse().ok()),
        }
    }

    /// Check if we're close to the rate limit.
    pub fn is_near_limit(&self) -> bool {
        if let Some(remaining) = self.remaining_requests {
            return remaining < 5;
        }
        false
    }
}

/// Parse duration string like "1s", "500ms", "1m30s" to seconds.
fn parse_duration_to_seconds(s: &str) -> Option<f64> {
    // Simple parsing for common formats
    if let Some(ms) = s.strip_suffix("ms") {
        return ms.parse::<f64>().ok().map(|v| v / 1000.0);
    }
    if let Some(secs) = s.strip_suffix('s') {
        // Check if it contains minutes
        if let Some(idx) = secs.find('m') {
            let mins = secs[..idx].parse::<f64>().ok()?;
            let remaining_secs = secs[idx + 1..].parse::<f64>().unwrap_or(0.0);
            return Some(mins * 60.0 + remaining_secs);
        }
        return secs.parse::<f64>().ok();
    }
    if let Some(mins) = s.strip_suffix('m') {
        return mins.parse::<f64>().ok().map(|v| v * 60.0);
    }
    // Try parsing as plain number (seconds)
    s.parse::<f64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_duration() {
        assert_eq!(parse_duration_to_seconds("1s"), Some(1.0));
        assert_eq!(parse_duration_to_seconds("500ms"), Some(0.5));
        assert_eq!(parse_duration_to_seconds("1m"), Some(60.0));
        assert_eq!(parse_duration_to_seconds("1m30s"), Some(90.0));
        assert_eq!(parse_duration_to_seconds("2.5s"), Some(2.5));
    }
}
