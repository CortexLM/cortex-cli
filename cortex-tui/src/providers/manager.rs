//! Provider manager for creating and managing AI model clients.
//!
//! This module provides the `ProviderManager` which handles:
//! - Loading provider configuration
//! - Creating model clients via Cortex-core
//! - Switching providers and models
//! - Sending completion requests

use anyhow::{Context, Result, anyhow};

use cortex_engine::client::{
    CompletionRequest, CompletionResponse, Message, ModelCapabilities, ModelClient, ResponseStream,
    ToolDefinition, create_client,
};

use super::config::{CortexConfig, PROVIDERS};
use super::models::{ModelInfo, get_models_for_provider, get_popular_models};

// ============================================================
// PROVIDER MANAGER
// ============================================================

/// Manages AI model providers and handles completion requests.
///
/// The `ProviderManager` is the main interface for interacting with AI models.
/// It loads configuration, creates clients, and provides methods for sending
/// messages and receiving streamed responses.
pub struct ProviderManager {
    /// Configuration.
    config: CortexConfig,
    /// Current provider ID.
    current_provider: String,
    /// Current model ID.
    current_model: String,
    /// Active model client.
    client: Option<Box<dyn ModelClient>>,
}

impl ProviderManager {
    /// Creates a new ProviderManager with the given configuration.
    ///
    /// Uses the last used model/provider if available, otherwise falls back to defaults.
    pub fn new(config: CortexConfig) -> Self {
        // Try to use last used model/provider, otherwise use defaults
        let (current_provider, current_model) =
            if let Some((provider, model)) = config.get_last_model() {
                (provider.to_string(), model.to_string())
            } else {
                (
                    config.default_provider.clone(),
                    config.default_model.clone(),
                )
            };

        Self {
            config,
            current_provider,
            current_model,
            client: None,
        }
    }

    /// Loads configuration from file and creates a new ProviderManager.
    pub fn load() -> Result<Self> {
        let config = CortexConfig::load()?;
        Ok(Self::new(config))
    }

    /// Gets the current configuration.
    pub fn config(&self) -> &CortexConfig {
        &self.config
    }

    /// Gets a mutable reference to the configuration.
    pub fn config_mut(&mut self) -> &mut CortexConfig {
        &mut self.config
    }

    /// Takes the client out of the manager (for use in background tasks).
    ///
    /// The client can be restored later with `restore_client()`.
    /// Returns None if no client is available.
    pub fn take_client(&mut self) -> Option<Box<dyn ModelClient>> {
        self.client.take()
    }

    /// Restores a client to the manager.
    pub fn restore_client(&mut self, client: Box<dyn ModelClient>) {
        self.client = Some(client);
    }

    /// Checks if a client is currently available.
    pub fn has_client(&self) -> bool {
        self.client.is_some()
    }

    /// Gets the current provider ID.
    pub fn current_provider(&self) -> &str {
        &self.current_provider
    }

    /// Gets the current model ID.
    pub fn current_model(&self) -> &str {
        &self.current_model
    }

    /// Gets the display name of the current provider.
    pub fn current_provider_name(&self) -> &str {
        PROVIDERS
            .iter()
            .find(|p| p.id == self.current_provider)
            .map(|p| p.name)
            .unwrap_or(&self.current_provider)
    }

    /// Gets the display name of the current model.
    pub fn current_model_name(&self) -> String {
        // Try to find in models list
        let models = get_models_for_provider(&self.current_provider);
        models
            .iter()
            .find(|m| m.id == self.current_model)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| {
                // Extract name from model ID
                self.current_model
                    .split('/')
                    .next_back()
                    .unwrap_or(&self.current_model)
                    .to_string()
            })
    }

    /// Lists available providers (those with valid API keys).
    pub fn available_providers(&self) -> Vec<(&'static str, &'static str)> {
        self.config
            .available_providers()
            .iter()
            .map(|p| (p.id, p.name))
            .collect()
    }

    /// Lists models for the current provider.
    pub fn available_models(&self) -> Vec<ModelInfo> {
        get_models_for_provider(&self.current_provider)
    }

    /// Lists popular models (curated selection).
    pub fn popular_models(&self) -> Vec<ModelInfo> {
        get_popular_models()
    }

    /// Checks if the current provider is available.
    pub fn is_available(&self) -> bool {
        self.config.is_provider_available(&self.current_provider)
    }

    /// Sets the current provider.
    ///
    /// This invalidates the current client, requiring a new call to `ensure_client()`.
    pub fn set_provider(&mut self, provider: &str) -> Result<()> {
        // Validate provider exists
        if !PROVIDERS.iter().any(|p| p.id == provider) {
            return Err(anyhow!("Unknown provider: {}", provider));
        }

        // Check if provider is available
        if !self.config.is_provider_available(provider) {
            return Err(anyhow!(
                "Provider '{}' is not available. Check API key configuration.",
                provider
            ));
        }

        self.current_provider = provider.to_string();
        self.client = None; // Invalidate client

        // Set default model for provider if available
        if let Some(config) = self.config.providers.get(provider) {
            if let Some(model) = &config.default_model {
                self.current_model = model.clone();
            }
        } else {
            // Use first model from provider's model list
            let models = get_models_for_provider(provider);
            if let Some(first) = models.first() {
                self.current_model = first.id.clone();
            }
        }

        Ok(())
    }

    /// Sets the current model.
    ///
    /// The model can be a full ID (e.g., "anthropic/claude-opus-4-20250514") or an alias.
    pub fn set_model(&mut self, model: &str) -> Result<()> {
        // Resolve alias
        let resolved = self.config.resolve_alias(model);
        self.current_model = resolved;
        self.client = None; // Invalidate client
        Ok(())
    }

    /// Ensures a client is created for the current provider/model.
    pub fn ensure_client(&mut self) -> Result<()> {
        if self.client.is_some() {
            return Ok(());
        }

        // Determine actual provider ID for Cortex-core
        // For OpenRouter, we use "openrouter" as the provider
        let (provider_id, model_id) = if self.current_provider == "openrouter" {
            ("openrouter", self.current_model.clone())
        } else {
            // For direct providers, extract model name without provider prefix
            let model_id = self
                .current_model
                .split('/')
                .next_back()
                .unwrap_or(&self.current_model)
                .to_string();
            (self.current_provider.as_str(), model_id)
        };

        // Get API key - fail with clear error if not found
        let api_key = self
            .config
            .get_api_key(&self.current_provider)
            .ok_or_else(|| {
                let env_var = super::config::PROVIDERS
                    .iter()
                    .find(|p| p.id == self.current_provider)
                    .map(|p| p.env_var)
                    .unwrap_or("API_KEY");
                anyhow::anyhow!(
                    "API key not found for provider '{}'. Set the {} environment variable or configure it in your config file.",
                    self.current_provider,
                    env_var
                )
            })?;

        // Get base URL
        let base_url = self.config.get_base_url(&self.current_provider);

        // Create client via Cortex-core
        let client = create_client(provider_id, &model_id, &api_key, base_url.as_deref())
            .with_context(|| {
                format!(
                    "Failed to create client for provider '{}' model '{}'",
                    provider_id, model_id
                )
            })?;

        self.client = Some(client);
        Ok(())
    }

    /// Gets model capabilities if client is available.
    pub fn capabilities(&self) -> Option<&ModelCapabilities> {
        self.client.as_ref().map(|c| c.capabilities())
    }

    /// Sends a completion request and returns a stream of responses.
    ///
    /// This is the main method for getting AI responses. It handles:
    /// - Creating the client if needed
    /// - Building the completion request
    /// - Returning a stream of response events
    pub async fn complete(&mut self, messages: Vec<Message>) -> Result<ResponseStream> {
        self.ensure_client()?;

        let client = self
            .client
            .as_ref()
            .ok_or_else(|| anyhow!("No client available"))?;

        let request = CompletionRequest {
            messages,
            model: self.current_model.clone(),
            max_tokens: Some(self.config.max_tokens),
            temperature: Some(self.config.temperature),
            tools: vec![],
            stream: true,
        };

        client.complete(request).await.map_err(|e| anyhow!("{}", e))
    }

    /// Sends a completion request with tools for agentic mode.
    pub async fn complete_with_tools(
        &mut self,
        messages: Vec<Message>,
        tools: Vec<ToolDefinition>,
    ) -> Result<ResponseStream> {
        self.ensure_client()?;

        let client = self
            .client
            .as_ref()
            .ok_or_else(|| anyhow!("No client available"))?;

        let request = CompletionRequest {
            messages,
            model: self.current_model.clone(),
            max_tokens: Some(self.config.max_tokens),
            temperature: Some(self.config.temperature),
            tools,
            stream: true,
        };

        client.complete(request).await.map_err(|e| anyhow!("{}", e))
    }

    /// Sends a completion request and waits for the full response (non-streaming).
    pub async fn complete_sync(&mut self, messages: Vec<Message>) -> Result<CompletionResponse> {
        self.ensure_client()?;

        let client = self
            .client
            .as_ref()
            .ok_or_else(|| anyhow!("No client available"))?;

        let request = CompletionRequest {
            messages,
            model: self.current_model.clone(),
            max_tokens: Some(self.config.max_tokens),
            temperature: Some(self.config.temperature),
            tools: vec![],
            stream: false,
        };

        client
            .complete_sync(request)
            .await
            .map_err(|e| anyhow!("{}", e))
    }

    /// Saves the current configuration to file.
    pub fn save_config(&self) -> Result<()> {
        self.config.save()
    }

    /// Reloads configuration from file.
    ///
    /// This method reloads the configuration and recomputes derived values
    /// (current_provider and current_model) to ensure they reflect the new config.
    pub fn reload_config(&mut self) -> Result<()> {
        self.config = CortexConfig::load()?;
        self.client = None; // Invalidate client

        // Recompute derived values from new config
        let (new_provider, new_model) =
            if let Some((provider, model)) = self.config.get_last_model() {
                (provider.to_string(), model.to_string())
            } else {
                (
                    self.config.default_provider.clone(),
                    self.config.default_model.clone(),
                )
            };
        self.current_provider = new_provider;
        self.current_model = new_model;

        Ok(())
    }
}

// ============================================================
// DISPLAY FORMATTING
// ============================================================

impl ProviderManager {
    /// Formats provider information for display.
    pub fn format_provider_info(&self) -> String {
        format!(
            "{} / {}",
            self.current_provider_name(),
            self.current_model_name()
        )
    }

    /// Formats a short model identifier for status bar.
    pub fn format_short_model(&self) -> String {
        // Extract just the model name
        let model_name = self
            .current_model
            .split('/')
            .next_back()
            .unwrap_or(&self.current_model);

        // Shorten common model names
        match model_name {
            n if n.contains("claude-opus-4") => "Opus 4".to_string(),
            n if n.contains("claude-sonnet-4") => "Sonnet 4".to_string(),
            n if n.contains("claude-3.5-sonnet") => "Sonnet 3.5".to_string(),
            n if n.contains("claude-3.5-haiku") => "Haiku 3.5".to_string(),
            n if n.contains("gpt-4o-mini") => "GPT-4o Mini".to_string(),
            n if n.contains("gpt-4o") => "GPT-4o".to_string(),
            n if n.contains("o3-mini") => "O3 Mini".to_string(),
            n if n.contains("o3") => "O3".to_string(),
            n if n.contains("o1-mini") => "O1 Mini".to_string(),
            n if n.contains("o1") => "O1".to_string(),
            n if n.contains("gemini-2.5-pro") => "Gemini 2.5".to_string(),
            n if n.contains("gemini-2.0-flash") => "Gemini 2.0".to_string(),
            n if n.contains("deepseek-r1") => "R1".to_string(),
            n if n.contains("deepseek-chat") => "DeepSeek V3".to_string(),
            n if n.contains("llama-3.3") => "Llama 3.3".to_string(),
            n if n.contains("llama-3.1") => "Llama 3.1".to_string(),
            _ => {
                // Truncate long names
                if model_name.len() > 15 {
                    format!("{}...", &model_name[..12])
                } else {
                    model_name.to_string()
                }
            }
        }
    }
}

// ============================================================
// TESTS
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_provider_manager_new() {
        let config = CortexConfig::default();
        let manager = ProviderManager::new(config);

        assert_eq!(manager.current_provider(), "openrouter");
        assert!(manager.current_model().contains("claude-opus-4"));
    }

    #[test]
    fn test_format_short_model() {
        let config = CortexConfig::default();
        let mut manager = ProviderManager::new(config);

        manager.current_model = "anthropic/claude-opus-4-20250514".to_string();
        assert_eq!(manager.format_short_model(), "Opus 4");

        manager.current_model = "openai/gpt-4o".to_string();
        assert_eq!(manager.format_short_model(), "GPT-4o");

        manager.current_model = "deepseek/deepseek-r1".to_string();
        assert_eq!(manager.format_short_model(), "R1");
    }

    #[test]
    fn test_set_model_with_alias() {
        let config = CortexConfig::default();
        let mut manager = ProviderManager::new(config);

        manager.set_model("claude").unwrap();
        assert!(manager.current_model().contains("claude-opus-4"));

        manager.set_model("gpt4").unwrap();
        assert!(manager.current_model().contains("gpt-4o"));
    }

    #[test]
    fn test_available_providers() {
        let config = CortexConfig::default();
        let manager = ProviderManager::new(config);

        // Without env vars, only ollama should be available (no key required)
        let providers = manager.available_providers();
        assert!(providers.iter().any(|(id, _)| *id == "ollama"));
    }
}
