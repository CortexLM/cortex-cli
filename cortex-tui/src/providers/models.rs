//! Model information and listings for providers.
//!
//! This module provides static model information for common providers,
//! as well as utilities for fetching dynamic model lists.

use serde::{Deserialize, Serialize};

// ============================================================
// TYPES
// ============================================================

/// Information about a model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    /// Model identifier (e.g., "anthropic/claude-opus-4-20250514").
    pub id: String,
    /// Display name.
    pub name: String,
    /// Provider ID.
    pub provider: String,
    /// Context window size in tokens.
    pub context_window: u32,
    /// Maximum output tokens.
    pub max_output: Option<u32>,
    /// Whether the model supports vision.
    pub vision: bool,
    /// Whether the model supports tool/function calling.
    pub tools: bool,
    /// Whether the model supports reasoning/thinking.
    pub reasoning: bool,
    /// Input cost per million tokens (USD).
    pub input_cost: Option<f64>,
    /// Output cost per million tokens (USD).
    pub output_cost: Option<f64>,
}

impl ModelInfo {
    /// Creates a new ModelInfo.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        provider: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            provider: provider.into(),
            context_window: 128000,
            max_output: None,
            vision: false,
            tools: true,
            reasoning: false,
            input_cost: None,
            output_cost: None,
        }
    }

    /// Sets the context window.
    pub fn context(mut self, tokens: u32) -> Self {
        self.context_window = tokens;
        self
    }

    /// Sets max output tokens.
    pub fn max_output(mut self, tokens: u32) -> Self {
        self.max_output = Some(tokens);
        self
    }

    /// Enables vision support.
    pub fn with_vision(mut self) -> Self {
        self.vision = true;
        self
    }

    /// Enables reasoning support.
    pub fn with_reasoning(mut self) -> Self {
        self.reasoning = true;
        self
    }

    /// Disables tools support.
    pub fn without_tools(mut self) -> Self {
        self.tools = false;
        self
    }

    /// Sets pricing.
    pub fn pricing(mut self, input: f64, output: f64) -> Self {
        self.input_cost = Some(input);
        self.output_cost = Some(output);
        self
    }
}

// ============================================================
// POPULAR MODELS
// ============================================================

/// Gets a curated list of popular models for quick selection.
pub fn get_popular_models() -> Vec<ModelInfo> {
    vec![
        // DEFAULT MODELS (OpenRouter)
        ModelInfo::new(
            "anthropic/claude-opus-4.5",
            "Claude Opus 4.5 (DEFAULT)",
            "openrouter",
        )
        .context(200000)
        .max_output(32000)
        .with_vision()
        .with_reasoning()
        .pricing(15.0, 75.0),
        ModelInfo::new(
            "anthropic/claude-haiku-4.5",
            "Claude Haiku 4.5 (DEFAULT)",
            "openrouter",
        )
        .context(200000)
        .max_output(8192)
        .with_vision()
        .pricing(0.8, 4.0),
        ModelInfo::new(
            "openai/gpt-5.2-codex",
            "GPT-5.2 Codex (DEFAULT)",
            "openrouter",
        )
        .context(256000)
        .max_output(32000)
        .with_vision()
        .with_reasoning()
        .pricing(10.0, 40.0),
        // Other Anthropic Claude models (via OpenRouter)
        ModelInfo::new(
            "anthropic/claude-opus-4-20250514",
            "Claude Opus 4",
            "openrouter",
        )
        .context(200000)
        .max_output(32000)
        .with_vision()
        .with_reasoning()
        .pricing(15.0, 75.0),
        ModelInfo::new(
            "anthropic/claude-sonnet-4-20250514",
            "Claude Sonnet 4",
            "openrouter",
        )
        .context(200000)
        .max_output(16000)
        .with_vision()
        .pricing(3.0, 15.0),
        ModelInfo::new(
            "anthropic/claude-3.5-sonnet",
            "Claude 3.5 Sonnet",
            "openrouter",
        )
        .context(200000)
        .max_output(8192)
        .with_vision()
        .pricing(3.0, 15.0),
        ModelInfo::new(
            "anthropic/claude-3.5-haiku",
            "Claude 3.5 Haiku",
            "openrouter",
        )
        .context(200000)
        .max_output(8192)
        .with_vision()
        .pricing(0.8, 4.0),
        // OpenAI (via OpenRouter)
        ModelInfo::new("openai/gpt-4o", "GPT-4o", "openrouter")
            .context(128000)
            .max_output(16384)
            .with_vision()
            .pricing(2.5, 10.0),
        ModelInfo::new("openai/gpt-4o-mini", "GPT-4o Mini", "openrouter")
            .context(128000)
            .max_output(16384)
            .with_vision()
            .pricing(0.15, 0.6),
        ModelInfo::new("openai/o1", "O1", "openrouter")
            .context(200000)
            .max_output(100000)
            .with_vision()
            .with_reasoning()
            .pricing(15.0, 60.0),
        ModelInfo::new("openai/o3", "O3", "openrouter")
            .context(200000)
            .max_output(100000)
            .with_vision()
            .with_reasoning()
            .pricing(20.0, 80.0),
        ModelInfo::new("openai/o3-mini", "O3 Mini", "openrouter")
            .context(200000)
            .max_output(100000)
            .with_reasoning()
            .pricing(1.1, 4.4),
        // Google (via OpenRouter)
        ModelInfo::new(
            "google/gemini-2.5-pro-preview-06-05",
            "Gemini 2.5 Pro",
            "openrouter",
        )
        .context(1000000)
        .max_output(65536)
        .with_vision()
        .with_reasoning()
        .pricing(1.25, 10.0),
        ModelInfo::new(
            "google/gemini-2.0-flash-001",
            "Gemini 2.0 Flash",
            "openrouter",
        )
        .context(1000000)
        .max_output(8192)
        .with_vision()
        .pricing(0.1, 0.4),
        // DeepSeek (via OpenRouter)
        ModelInfo::new("deepseek/deepseek-chat", "DeepSeek V3", "openrouter")
            .context(64000)
            .max_output(8192)
            .pricing(0.14, 0.28),
        ModelInfo::new("deepseek/deepseek-r1", "DeepSeek R1", "openrouter")
            .context(64000)
            .max_output(8192)
            .with_reasoning()
            .pricing(0.55, 2.19),
        // Meta Llama (via OpenRouter)
        ModelInfo::new(
            "meta-llama/llama-3.3-70b-instruct",
            "Llama 3.3 70B",
            "openrouter",
        )
        .context(128000)
        .max_output(4096)
        .pricing(0.4, 0.4),
        ModelInfo::new(
            "meta-llama/llama-3.1-405b-instruct",
            "Llama 3.1 405B",
            "openrouter",
        )
        .context(128000)
        .max_output(4096)
        .pricing(3.0, 3.0),
        // Mistral (via OpenRouter)
        ModelInfo::new(
            "mistralai/mistral-large-2411",
            "Mistral Large",
            "openrouter",
        )
        .context(128000)
        .max_output(4096)
        .pricing(2.0, 6.0),
        ModelInfo::new("mistralai/codestral-2501", "Codestral", "openrouter")
            .context(256000)
            .max_output(8192)
            .pricing(0.3, 0.9),
        // Qwen (via OpenRouter)
        ModelInfo::new(
            "qwen/qwen-2.5-coder-32b-instruct",
            "Qwen 2.5 Coder 32B",
            "openrouter",
        )
        .context(128000)
        .max_output(8192)
        .pricing(0.2, 0.2),
        ModelInfo::new("qwen/qwq-32b", "QwQ 32B", "openrouter")
            .context(128000)
            .max_output(8192)
            .with_reasoning()
            .pricing(0.2, 0.2),
    ]
}

// ============================================================
// PROVIDER-SPECIFIC MODELS
// ============================================================

/// Gets models for a specific provider.
pub fn get_models_for_provider(provider: &str) -> Vec<ModelInfo> {
    match provider {
        "openrouter" => get_openrouter_models(),
        "anthropic" => get_anthropic_models(),
        "openai" => get_openai_models(),
        "google" => get_google_models(),
        "groq" => get_groq_models(),
        "mistral" => get_mistral_models(),
        "deepseek" => get_deepseek_models(),
        "xai" => get_xai_models(),
        "ollama" => get_ollama_models(),
        _ => vec![],
    }
}

fn get_openrouter_models() -> Vec<ModelInfo> {
    // OpenRouter has access to all models - return popular ones
    get_popular_models()
}

fn get_anthropic_models() -> Vec<ModelInfo> {
    vec![
        ModelInfo::new("claude-opus-4-20250514", "Claude Opus 4", "anthropic")
            .context(200000)
            .max_output(32000)
            .with_vision()
            .with_reasoning()
            .pricing(15.0, 75.0),
        ModelInfo::new("claude-sonnet-4-20250514", "Claude Sonnet 4", "anthropic")
            .context(200000)
            .max_output(16000)
            .with_vision()
            .pricing(3.0, 15.0),
        ModelInfo::new(
            "claude-3-5-sonnet-20241022",
            "Claude 3.5 Sonnet",
            "anthropic",
        )
        .context(200000)
        .max_output(8192)
        .with_vision()
        .pricing(3.0, 15.0),
        ModelInfo::new("claude-3-5-haiku-20241022", "Claude 3.5 Haiku", "anthropic")
            .context(200000)
            .max_output(8192)
            .with_vision()
            .pricing(0.8, 4.0),
        ModelInfo::new("claude-3-opus-20240229", "Claude 3 Opus", "anthropic")
            .context(200000)
            .max_output(4096)
            .with_vision()
            .pricing(15.0, 75.0),
    ]
}

fn get_openai_models() -> Vec<ModelInfo> {
    vec![
        ModelInfo::new("gpt-4o", "GPT-4o", "openai")
            .context(128000)
            .max_output(16384)
            .with_vision()
            .pricing(2.5, 10.0),
        ModelInfo::new("gpt-4o-mini", "GPT-4o Mini", "openai")
            .context(128000)
            .max_output(16384)
            .with_vision()
            .pricing(0.15, 0.6),
        ModelInfo::new("o1", "O1", "openai")
            .context(200000)
            .max_output(100000)
            .with_vision()
            .with_reasoning()
            .pricing(15.0, 60.0),
        ModelInfo::new("o1-mini", "O1 Mini", "openai")
            .context(128000)
            .max_output(65536)
            .with_reasoning()
            .pricing(3.0, 12.0),
        ModelInfo::new("o3", "O3", "openai")
            .context(200000)
            .max_output(100000)
            .with_vision()
            .with_reasoning()
            .pricing(20.0, 80.0),
        ModelInfo::new("o3-mini", "O3 Mini", "openai")
            .context(200000)
            .max_output(100000)
            .with_reasoning()
            .pricing(1.1, 4.4),
        ModelInfo::new("gpt-4-turbo", "GPT-4 Turbo", "openai")
            .context(128000)
            .max_output(4096)
            .with_vision()
            .pricing(10.0, 30.0),
    ]
}

fn get_google_models() -> Vec<ModelInfo> {
    vec![
        ModelInfo::new("gemini-2.5-pro-preview-06-05", "Gemini 2.5 Pro", "google")
            .context(1000000)
            .max_output(65536)
            .with_vision()
            .with_reasoning()
            .pricing(1.25, 10.0),
        ModelInfo::new("gemini-2.0-flash", "Gemini 2.0 Flash", "google")
            .context(1000000)
            .max_output(8192)
            .with_vision()
            .pricing(0.1, 0.4),
        ModelInfo::new("gemini-1.5-pro", "Gemini 1.5 Pro", "google")
            .context(2000000)
            .max_output(8192)
            .with_vision()
            .pricing(1.25, 5.0),
        ModelInfo::new("gemini-1.5-flash", "Gemini 1.5 Flash", "google")
            .context(1000000)
            .max_output(8192)
            .with_vision()
            .pricing(0.075, 0.3),
    ]
}

fn get_groq_models() -> Vec<ModelInfo> {
    vec![
        ModelInfo::new("llama-3.3-70b-versatile", "Llama 3.3 70B", "groq")
            .context(128000)
            .max_output(32768)
            .pricing(0.59, 0.79),
        ModelInfo::new("llama-3.1-70b-versatile", "Llama 3.1 70B", "groq")
            .context(128000)
            .max_output(32768)
            .pricing(0.59, 0.79),
        ModelInfo::new("llama-3.1-8b-instant", "Llama 3.1 8B", "groq")
            .context(128000)
            .max_output(8192)
            .pricing(0.05, 0.08),
        ModelInfo::new("mixtral-8x7b-32768", "Mixtral 8x7B", "groq")
            .context(32768)
            .max_output(4096)
            .pricing(0.24, 0.24),
        ModelInfo::new("gemma2-9b-it", "Gemma 2 9B", "groq")
            .context(8192)
            .max_output(4096)
            .pricing(0.2, 0.2),
    ]
}

fn get_mistral_models() -> Vec<ModelInfo> {
    vec![
        ModelInfo::new("mistral-large-latest", "Mistral Large", "mistral")
            .context(128000)
            .max_output(4096)
            .pricing(2.0, 6.0),
        ModelInfo::new("mistral-medium-latest", "Mistral Medium", "mistral")
            .context(32000)
            .max_output(4096)
            .pricing(2.7, 8.1),
        ModelInfo::new("mistral-small-latest", "Mistral Small", "mistral")
            .context(32000)
            .max_output(4096)
            .pricing(0.2, 0.6),
        ModelInfo::new("codestral-latest", "Codestral", "mistral")
            .context(256000)
            .max_output(8192)
            .pricing(0.3, 0.9),
        ModelInfo::new("pixtral-large-latest", "Pixtral Large", "mistral")
            .context(128000)
            .max_output(4096)
            .with_vision()
            .pricing(2.0, 6.0),
    ]
}

fn get_deepseek_models() -> Vec<ModelInfo> {
    vec![
        ModelInfo::new("deepseek-chat", "DeepSeek V3", "deepseek")
            .context(64000)
            .max_output(8192)
            .pricing(0.14, 0.28),
        ModelInfo::new("deepseek-reasoner", "DeepSeek R1", "deepseek")
            .context(64000)
            .max_output(8192)
            .with_reasoning()
            .pricing(0.55, 2.19),
        ModelInfo::new("deepseek-coder", "DeepSeek Coder", "deepseek")
            .context(128000)
            .max_output(8192)
            .pricing(0.14, 0.28),
    ]
}

fn get_xai_models() -> Vec<ModelInfo> {
    vec![
        ModelInfo::new("grok-2", "Grok 2", "xai")
            .context(128000)
            .max_output(4096)
            .pricing(2.0, 10.0),
        ModelInfo::new("grok-2-mini", "Grok 2 Mini", "xai")
            .context(128000)
            .max_output(4096)
            .pricing(0.3, 0.5),
        ModelInfo::new("grok-vision-beta", "Grok Vision", "xai")
            .context(8192)
            .max_output(4096)
            .with_vision()
            .pricing(5.0, 15.0),
    ]
}

fn get_ollama_models() -> Vec<ModelInfo> {
    vec![
        ModelInfo::new("llama3.2", "Llama 3.2", "ollama")
            .context(128000)
            .max_output(4096),
        ModelInfo::new("llama3.1", "Llama 3.1", "ollama")
            .context(128000)
            .max_output(4096),
        ModelInfo::new("codellama", "Code Llama", "ollama")
            .context(16384)
            .max_output(4096),
        ModelInfo::new("deepseek-coder-v2", "DeepSeek Coder V2", "ollama")
            .context(128000)
            .max_output(4096),
        ModelInfo::new("qwen2.5-coder", "Qwen 2.5 Coder", "ollama")
            .context(128000)
            .max_output(4096),
        ModelInfo::new("mistral", "Mistral", "ollama")
            .context(32768)
            .max_output(4096),
        ModelInfo::new("mixtral", "Mixtral", "ollama")
            .context(32768)
            .max_output(4096),
        ModelInfo::new("phi4", "Phi 4", "ollama")
            .context(16384)
            .max_output(4096),
        ModelInfo::new("gemma2", "Gemma 2", "ollama")
            .context(8192)
            .max_output(4096),
    ]
}

// ============================================================
// TESTS
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_popular_models() {
        let models = get_popular_models();
        assert!(!models.is_empty());

        // Check Claude Opus 4.5 is first (DEFAULT)
        assert!(models[0].id.contains("claude-opus-4.5"));
    }

    #[test]
    fn test_provider_models() {
        let anthropic = get_models_for_provider("anthropic");
        assert!(!anthropic.is_empty());
        assert!(anthropic.iter().all(|m| m.provider == "anthropic"));

        let openai = get_models_for_provider("openai");
        assert!(!openai.is_empty());
        assert!(openai.iter().all(|m| m.provider == "openai"));

        let unknown = get_models_for_provider("unknown_provider");
        assert!(unknown.is_empty());
    }

    #[test]
    fn test_model_info_builder() {
        let model = ModelInfo::new("test-model", "Test Model", "test")
            .context(100000)
            .max_output(4096)
            .with_vision()
            .with_reasoning()
            .pricing(1.0, 2.0);

        assert_eq!(model.id, "test-model");
        assert_eq!(model.context_window, 100000);
        assert_eq!(model.max_output, Some(4096));
        assert!(model.vision);
        assert!(model.reasoning);
        assert!(model.tools);
        assert_eq!(model.input_cost, Some(1.0));
        assert_eq!(model.output_cost, Some(2.0));
    }
}
