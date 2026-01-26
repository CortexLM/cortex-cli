//! Cortex Backend Client
//!
//! Client for the Cortex Backend API with:
//! - OAuth authentication (device code flow)
//! - Responses API (streaming SSE)
//! - Credit system with price verification

use async_trait::async_trait;
use eventsource_stream::Eventsource;
use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;

use super::{
    CompletionRequest, CompletionResponse, FinishReason, Message, MessageContent, MessageRole,
    ModelCapabilities, ModelClient, ResponseEvent, ResponseStream, TokenUsage,
};
use crate::error::{CortexError, Result};

const DEFAULT_CORTEX_URL: &str = "https://api.cortex.foundation";

/// Pricing information for a model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PricingInfo {
    pub credit_multiplier_input: f64,
    pub credit_multiplier_output: f64,
    pub price_version: i32,
}

/// Model information from Cortex API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CortexModel {
    pub id: String,
    pub display_name: String,
    pub context_length: i32,
    pub max_output_tokens: i32,
    pub credit_multiplier_input: String,
    pub credit_multiplier_output: String,
    pub price_version: i32,
}

/// Cortex Backend client.
pub struct CortexClient {
    client: Client,
    base_url: String,
    model: String,
    capabilities: ModelCapabilities,
    /// OAuth access token (for Cortex provider)
    auth_token: Option<String>,
    /// API key (for custom Responses API providers)
    api_key: Option<String>,
    /// Expected price version (for price verification)
    expected_price_version: Option<i32>,
}

impl CortexClient {
    /// Create a new Cortex client.
    pub fn new(model: String, base_url: Option<String>) -> Self {
        let client = Client::builder()
            .tcp_nodelay(true)
            .build()
            .unwrap_or_else(|_| Client::new());

        // Try to load OAuth token from keyring (device flow login)
        let auth_token = cortex_login::get_auth_token();

        Self {
            client,
            base_url: base_url.unwrap_or_else(|| {
                std::env::var("CORTEX_API_URL").unwrap_or_else(|_| DEFAULT_CORTEX_URL.to_string())
            }),
            model,
            capabilities: ModelCapabilities {
                vision: true,
                tools: true,
                reasoning: true,
                context_window: 200_000,
                max_output_tokens: Some(8192),
            },
            auth_token,
            api_key: None,
            expected_price_version: None,
        }
    }

    /// Set OAuth access token.
    pub fn with_auth_token(mut self, token: String) -> Self {
        self.auth_token = Some(token);
        self
    }

    /// Set API key (for custom providers using Responses API).
    pub fn with_api_key(mut self, key: String) -> Self {
        self.api_key = Some(key);
        self
    }

    /// Set expected price version for verification.
    pub fn with_expected_price_version(mut self, version: i32) -> Self {
        self.expected_price_version = Some(version);
        self
    }

    /// Get authorization header value.
    fn auth_header(&self) -> Option<String> {
        self.auth_token
            .as_ref()
            .or(self.api_key.as_ref())
            .map(|token| format!("Bearer {}", token))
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

    /// List available models with pricing.
    pub async fn list_models(&self) -> Result<Vec<CortexModel>> {
        let url = format!("{}/v1/models", self.base_url);

        let mut req = self.client.get(&url);
        if let Some(auth) = self.auth_header() {
            req = req.header("Authorization", auth);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| CortexError::BackendUnavailable(e.to_string()))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(CortexError::BackendError {
                message: format!("Failed to list models: {} - {}", status, body),
            });
        }

        #[derive(Deserialize)]
        struct ModelsResponse {
            data: Vec<CortexModel>,
        }

        let data: ModelsResponse = resp.json().await.map_err(|e| CortexError::BackendError {
            message: format!("Failed to parse models response: {}", e),
        })?;

        Ok(data.data)
    }

    /// Build the Responses API request body.
    fn build_request(&self, request: &CompletionRequest) -> ResponsesRequest {
        let input: Vec<InputMessage> = request
            .messages
            .iter()
            .map(|m| {
                let role = match m.role {
                    MessageRole::System => "system",
                    MessageRole::User => "user",
                    MessageRole::Assistant => "assistant",
                    MessageRole::Tool => "tool",
                };
                InputMessage {
                    role: role.to_string(),
                    content: m.content.as_text().unwrap_or("").to_string(),
                }
            })
            .collect();

        ResponsesRequest {
            model: request.model.clone(),
            input: ResponsesInput::Messages(input),
            instructions: None,
            max_output_tokens: request.max_tokens.map(|t| t as i32),
            temperature: request.temperature,
            expected_price_version: self.expected_price_version,
        }
    }
}

// =============================================================================
// RESPONSES API TYPES
// =============================================================================

#[derive(Debug, Serialize)]
struct ResponsesRequest {
    model: String,
    input: ResponsesInput,
    #[serde(skip_serializing_if = "Option::is_none")]
    instructions: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_output_tokens: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expected_price_version: Option<i32>,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum ResponsesInput {
    Text(String),
    Messages(Vec<InputMessage>),
}

#[derive(Debug, Serialize)]
struct InputMessage {
    role: String,
    content: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
enum CortexResponseEvent {
    #[serde(rename = "response.created")]
    ResponseCreated { response: ResponseObject },

    #[serde(rename = "response.output_text.delta")]
    OutputTextDelta {
        output_index: u32,
        content_index: u32,
        delta: String,
    },

    #[serde(rename = "response.output_text.done")]
    OutputTextDone {
        output_index: u32,
        content_index: u32,
        text: String,
    },

    #[serde(rename = "response.completed")]
    ResponseCompleted {
        response: ResponseObject,
        credits_used: i64,
        pricing: PricingInfo,
    },

    #[serde(rename = "response.failed")]
    ResponseFailed {
        response: ResponseObject,
        error: ResponseErrorInfo,
    },

    #[serde(rename = "response.price_changed")]
    PriceChanged {
        expected_version: i32,
        current_version: i32,
        current_pricing: PricingInfo,
    },

    #[serde(other)]
    Unknown,
}

#[derive(Debug, Deserialize)]
struct ResponseObject {
    id: String,
    status: String,
    #[serde(default)]
    usage: Option<UsageInfo>,
}

#[derive(Debug, Deserialize)]
struct UsageInfo {
    input_tokens: i32,
    output_tokens: i32,
    total_tokens: i32,
    #[serde(default)]
    credits_used: i64,
}

#[derive(Debug, Deserialize)]
struct ResponseErrorInfo {
    code: String,
    message: String,
}

// =============================================================================
// MODEL CLIENT IMPLEMENTATION
// =============================================================================

#[async_trait]
impl ModelClient for CortexClient {
    fn model(&self) -> &str {
        &self.model
    }

    fn provider(&self) -> &str {
        "cortex"
    }

    fn capabilities(&self) -> &ModelCapabilities {
        &self.capabilities
    }

    async fn validate_auth(&self) -> Result<()> {
        // Use existing health_check to validate connectivity and auth
        match self.health_check().await {
            Ok(true) => Ok(()),
            Ok(false) => Err(CortexError::BackendUnavailable(
                "Cortex backend health check failed".to_string(),
            )),
            Err(e) => Err(e),
        }
    }

    async fn complete(&self, request: CompletionRequest) -> Result<ResponseStream> {
        let url = format!("{}/v1/responses", self.base_url);
        let body = self.build_request(&request);

        let mut req = self
            .client
            .post(&url)
            .header("Content-Type", "application/json")
            .header("Accept", "text/event-stream");

        if let Some(auth) = self.auth_header() {
            req = req.header("Authorization", auth);
        }

        let resp = req.json(&body).send().await.map_err(|e| {
            CortexError::BackendUnavailable(format!("Failed to connect to Cortex: {}", e))
        })?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(CortexError::BackendError {
                message: format!("Cortex API error: {} - {}", status, body),
            });
        }

        // Create channel for streaming events
        let (tx, rx) = mpsc::channel::<Result<ResponseEvent>>(100);

        // Spawn task to process SSE stream
        let stream = resp.bytes_stream().eventsource();
        tokio::spawn(async move {
            let mut stream = std::pin::pin!(stream);
            let mut accumulated_text = String::new();
            let mut usage = TokenUsage::default();

            while let Some(event_result) = stream.next().await {
                match event_result {
                    Ok(event) => {
                        if event.data.is_empty() || event.data == "[DONE]" {
                            continue;
                        }

                        match serde_json::from_str::<CortexResponseEvent>(&event.data) {
                            Ok(cortex_event) => {
                                let response_event = match cortex_event {
                                    CortexResponseEvent::OutputTextDelta { delta, .. } => {
                                        accumulated_text.push_str(&delta);
                                        Some(ResponseEvent::Delta(delta))
                                    }
                                    CortexResponseEvent::ResponseCompleted {
                                        response,
                                        credits_used,
                                        ..
                                    } => {
                                        if let Some(u) = response.usage {
                                            usage = TokenUsage {
                                                input_tokens: u.input_tokens as i64,
                                                output_tokens: u.output_tokens as i64,
                                                total_tokens: u.total_tokens as i64,
                                            };
                                        }

                                        let completion = CompletionResponse {
                                            message: Some(Message {
                                                role: MessageRole::Assistant,
                                                content: MessageContent::Text(
                                                    accumulated_text.clone(),
                                                ),
                                                tool_call_id: None,
                                                tool_calls: None,
                                            }),
                                            usage: usage.clone(),
                                            finish_reason: FinishReason::Stop,
                                            tool_calls: vec![],
                                        };

                                        tracing::debug!(
                                            "Cortex response completed: {} credits used",
                                            credits_used
                                        );
                                        Some(ResponseEvent::Done(completion))
                                    }
                                    CortexResponseEvent::ResponseFailed { error, .. } => {
                                        Some(ResponseEvent::Error(format!(
                                            "{}: {}",
                                            error.code, error.message
                                        )))
                                    }
                                    CortexResponseEvent::PriceChanged {
                                        expected_version,
                                        current_version,
                                        current_pricing,
                                    } => Some(ResponseEvent::Error(format!(
                                        "PRICE_CHANGED:{}:{}:{}:{}",
                                        expected_version,
                                        current_version,
                                        current_pricing.credit_multiplier_input,
                                        current_pricing.credit_multiplier_output
                                    ))),
                                    _ => None,
                                };

                                if let Some(event) = response_event
                                    && tx.send(Ok(event)).await.is_err()
                                {
                                    break;
                                }
                            }
                            Err(e) => {
                                tracing::debug!(
                                    "Failed to parse Cortex event: {} - {}",
                                    e,
                                    event.data
                                );
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx
                            .send(Err(CortexError::BackendError {
                                message: format!("Stream error: {}", e),
                            }))
                            .await;
                        break;
                    }
                }
            }
        });

        Ok(Box::pin(ReceiverStream::new(rx)))
    }

    async fn complete_sync(&self, request: CompletionRequest) -> Result<CompletionResponse> {
        let mut stream = self.complete(request).await?;
        let mut response = CompletionResponse::default();
        let mut text = String::new();

        while let Some(event_result) = stream.next().await {
            match event_result? {
                ResponseEvent::Delta(delta) => {
                    text.push_str(&delta);
                }
                ResponseEvent::Done(completion) => {
                    response = completion;
                }
                ResponseEvent::Error(err) => {
                    return Err(CortexError::BackendError { message: err });
                }
                _ => {}
            }
        }

        if response.message.is_none() && !text.is_empty() {
            response.message = Some(Message {
                role: MessageRole::Assistant,
                content: MessageContent::Text(text),
                tool_call_id: None,
                tool_calls: None,
            });
        }

        Ok(response)
    }
}
