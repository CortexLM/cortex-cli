//! Model client implementations.
//!
//! Provides unified interface for LLM providers:
//! - **Backend** - Cortex Backend (centralized routing)
//! - **Cortex** - Cortex Backend with OAuth, credits, Responses API
//! - **OpenAI** - OpenAI API (GPT-4, GPT-4o, o1, etc.)
//! - **OpenAI-compatible** - Any OpenAI-compatible API

mod backend;
mod cortex;
mod openai;
mod openai_compatible;
pub mod types;

pub use backend::BackendClient;
pub use cortex::CortexClient;
pub use openai::OpenAiClient;
pub use openai_compatible::{OpenAICompatibleClient, RateLimitInfo};
pub use types::*;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::pin::Pin;
use tokio_stream::Stream;

use crate::error::Result;

/// Stream type for response events.
pub type ResponseStream = Pin<Box<dyn Stream<Item = Result<ResponseEvent>> + Send>>;

/// Simple tool call reference for MessageContent::ToolCalls.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallRef {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

/// Trait for model clients.
#[async_trait]
pub trait ModelClient: Send + Sync {
    /// Get the model name.
    fn model(&self) -> &str;

    /// Get the provider name.
    fn provider(&self) -> &str;

    /// Get model capabilities.
    fn capabilities(&self) -> &ModelCapabilities;

    /// Validate authentication credentials before making requests.
    /// This allows checking auth early to avoid side effects on auth failure.
    /// Returns Ok(()) if auth is valid, or an error if authentication fails.
    async fn validate_auth(&self) -> Result<()>;

    /// Send a completion request and get a stream of responses.
    async fn complete(&self, request: CompletionRequest) -> Result<ResponseStream>;

    /// Send a completion request and get the full response (non-streaming).
    async fn complete_sync(&self, request: CompletionRequest) -> Result<CompletionResponse>;
}

/// Create a model client for the given provider and model.
///
/// By default, uses the Cortex Backend if available (cortex_BACKEND_URL).
/// Falls back to direct provider access if backend is unavailable.
pub fn create_client(
    provider_id: &str,
    model: &str,
    api_key: &str,
    base_url: Option<&str>,
) -> Result<Box<dyn ModelClient>> {
    // Check if we should use the backend
    let use_backend = std::env::var("cortex_USE_BACKEND")
        .map(|v| v == "true" || v == "1")
        .unwrap_or(false);

    if use_backend {
        let backend_url = std::env::var("cortex_BACKEND_URL").ok();
        if backend_url.is_some() || std::env::var("cortex_BACKEND_URL").is_err() {
            return Ok(Box::new(BackendClient::new(model.to_string(), backend_url)));
        }
    }

    // Route to appropriate provider
    match provider_id {
        "openai" | "lmstudio" => Ok(Box::new(OpenAiClient::new(
            model.to_string(),
            api_key.to_string(),
            base_url.map(std::string::ToString::to_string),
        ))),
        "openai-compatible" | "custom" => Ok(Box::new(OpenAiClient::new(
            model.to_string(),
            api_key.to_string(),
            base_url.map(std::string::ToString::to_string),
        ))),
        "cortex" => {
            let mut client = CortexClient::new(
                model.to_string(),
                base_url.map(std::string::ToString::to_string),
            );
            // CortexClient::new() already loads auth from keyring,
            // but if an explicit api_key is provided, use that instead
            if !api_key.is_empty() {
                client = client.with_api_key(api_key.to_string());
            }
            Ok(Box::new(client))
        }
        "Cortex-backend" | "backend" => Ok(Box::new(BackendClient::new(
            model.to_string(),
            base_url.map(std::string::ToString::to_string),
        ))),
        // For any other provider, try OpenAI-compatible API
        _ => {
            if api_key.is_empty() {
                Err(crate::error::CortexError::ApiKeyNotFound {
                    provider: provider_id.to_string(),
                })
            } else {
                Ok(Box::new(OpenAiClient::new(
                    model.to_string(),
                    api_key.to_string(),
                    base_url.map(std::string::ToString::to_string),
                )))
            }
        }
    }
}

/// Create a backend client directly.
pub fn create_backend_client(model: &str, base_url: Option<&str>) -> Box<dyn ModelClient> {
    Box::new(BackendClient::new(
        model.to_string(),
        base_url.map(std::string::ToString::to_string),
    ))
}

/// Create a Cortex backend client directly.
pub fn create_cortex_client(model: &str, base_url: Option<&str>) -> Box<dyn ModelClient> {
    Box::new(CortexClient::new(
        model.to_string(),
        base_url.map(std::string::ToString::to_string),
    ))
}

// =============================================================================
// PROVIDER CONFIG TYPES (for BYOP support)
// =============================================================================

/// Provider type enumeration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderType {
    /// Cortex Backend (OAuth + credits + Responses API)
    Cortex,
    /// OpenAI-compatible (Chat Completions API)
    OpenAI,
    /// Custom provider with configurable format
    Custom,
    /// Cortex Backend
    Backend,
}

/// API format for custom providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ApiFormat {
    /// OpenAI Chat Completions format (/v1/chat/completions)
    #[default]
    Completions,
    /// Responses API format (/v1/responses)
    Responses,
}

/// Provider configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    /// Provider type
    #[serde(rename = "type")]
    pub provider_type: ProviderType,
    /// Base URL for the provider
    pub url: String,
    /// API key (can be env var reference like "$OPENAI_API_KEY")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    /// API format (for custom providers)
    #[serde(default)]
    pub format: ApiFormat,
    /// Whether this provider is enabled
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Whether this is the default provider
    #[serde(default)]
    pub default: bool,
    /// Default model for this provider
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
}

fn default_true() -> bool {
    true
}

impl ProviderConfig {
    /// Create a Cortex provider config.
    pub fn cortex(url: &str) -> Self {
        Self {
            provider_type: ProviderType::Cortex,
            url: url.to_string(),
            api_key: None,
            format: ApiFormat::Responses,
            enabled: true,
            default: true,
            default_model: Some("cortex-opus".to_string()),
        }
    }

    /// Create an OpenAI-compatible provider config.
    pub fn openai(url: &str, api_key: &str) -> Self {
        Self {
            provider_type: ProviderType::OpenAI,
            url: url.to_string(),
            api_key: Some(api_key.to_string()),
            format: ApiFormat::Completions,
            enabled: true,
            default: false,
            default_model: None,
        }
    }

    /// Resolve API key from value or environment variable.
    pub fn resolve_api_key(&self) -> Option<String> {
        self.api_key.as_ref().and_then(|key| {
            if key.starts_with('$') {
                std::env::var(&key[1..]).ok()
            } else if key.starts_with("env:") {
                std::env::var(&key[4..]).ok()
            } else {
                Some(key.clone())
            }
        })
    }
}
