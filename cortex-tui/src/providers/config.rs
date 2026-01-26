//! Provider configuration management.
//!
//! Handles loading and saving provider configurations, API key resolution,
//! and provider metadata.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

// ============================================================
// CONSTANTS
// ============================================================

/// Default provider (OpenRouter provides access to many models)
pub const DEFAULT_PROVIDER: &str = "openrouter";

/// Default model (Claude Opus 4.5)
pub const DEFAULT_MODEL: &str = "anthropic/claude-opus-4.5";

/// Configuration file name
pub const CONFIG_FILE: &str = "config.json";

/// Sessions directory name
pub const SESSIONS_DIR: &str = "sessions";

/// Environment variable for default model
pub const CORTEX_MODEL_ENV: &str = "CORTEX_MODEL";

/// Environment variable for default provider
pub const CORTEX_PROVIDER_ENV: &str = "CORTEX_PROVIDER";

/// Supported providers with their environment variable names
pub const PROVIDERS: &[ProviderInfo] = &[
    ProviderInfo {
        id: "openrouter",
        name: "OpenRouter",
        env_var: "OPENROUTER_API_KEY",
        base_url: "https://openrouter.ai/api/v1",
        requires_key: true,
    },
    ProviderInfo {
        id: "anthropic",
        name: "Anthropic",
        env_var: "ANTHROPIC_API_KEY",
        base_url: "https://api.anthropic.com",
        requires_key: true,
    },
    ProviderInfo {
        id: "openai",
        name: "OpenAI",
        env_var: "OPENAI_API_KEY",
        base_url: "https://api.openai.com/v1",
        requires_key: true,
    },
    ProviderInfo {
        id: "google",
        name: "Google",
        env_var: "GOOGLE_API_KEY",
        base_url: "https://generativelanguage.googleapis.com/v1beta",
        requires_key: true,
    },
    ProviderInfo {
        id: "groq",
        name: "Groq",
        env_var: "GROQ_API_KEY",
        base_url: "https://api.groq.com/openai/v1",
        requires_key: true,
    },
    ProviderInfo {
        id: "mistral",
        name: "Mistral",
        env_var: "MISTRAL_API_KEY",
        base_url: "https://api.mistral.ai/v1",
        requires_key: true,
    },
    ProviderInfo {
        id: "xai",
        name: "xAI",
        env_var: "XAI_API_KEY",
        base_url: "https://api.x.ai/v1",
        requires_key: true,
    },
    ProviderInfo {
        id: "deepseek",
        name: "DeepSeek",
        env_var: "DEEPSEEK_API_KEY",
        base_url: "https://api.deepseek.com",
        requires_key: true,
    },
    ProviderInfo {
        id: "together",
        name: "Together",
        env_var: "TOGETHER_API_KEY",
        base_url: "https://api.together.xyz/v1",
        requires_key: true,
    },
    ProviderInfo {
        id: "perplexity",
        name: "Perplexity",
        env_var: "PERPLEXITY_API_KEY",
        base_url: "https://api.perplexity.ai",
        requires_key: true,
    },
    ProviderInfo {
        id: "cohere",
        name: "Cohere",
        env_var: "COHERE_API_KEY",
        base_url: "https://api.cohere.ai/v1",
        requires_key: true,
    },
    ProviderInfo {
        id: "cerebras",
        name: "Cerebras",
        env_var: "CEREBRAS_API_KEY",
        base_url: "https://api.cerebras.ai/v1",
        requires_key: true,
    },
    ProviderInfo {
        id: "deepinfra",
        name: "DeepInfra",
        env_var: "DEEPINFRA_API_KEY",
        base_url: "https://api.deepinfra.com/v1/openai",
        requires_key: true,
    },
    ProviderInfo {
        id: "ollama",
        name: "Ollama",
        env_var: "OLLAMA_HOST",
        base_url: "http://localhost:11434",
        requires_key: false,
    },
];

// ============================================================
// TYPES
// ============================================================

/// Static provider information.
#[derive(Debug, Clone, Copy)]
pub struct ProviderInfo {
    /// Provider identifier (e.g., "openrouter").
    pub id: &'static str,
    /// Display name (e.g., "OpenRouter").
    pub name: &'static str,
    /// Environment variable for API key.
    pub env_var: &'static str,
    /// Default base URL.
    pub base_url: &'static str,
    /// Whether an API key is required.
    pub requires_key: bool,
}

impl ProviderInfo {
    /// Gets the API key from environment or config.
    pub fn get_api_key(&self, config_key: Option<&str>) -> Option<String> {
        // First check config
        if let Some(key) = config_key
            && !key.is_empty()
        {
            // Handle env var reference
            if key.starts_with('$') {
                return std::env::var(&key[1..]).ok();
            }
            if key.starts_with("env:") {
                return std::env::var(&key[4..]).ok();
            }
            return Some(key.to_string());
        }

        // Fall back to default env var
        std::env::var(self.env_var).ok()
    }

    /// Checks if this provider is available (has API key or doesn't need one).
    pub fn is_available(&self, config_key: Option<&str>) -> bool {
        !self.requires_key || self.get_api_key(config_key).is_some()
    }
}

/// Provider-specific configuration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProviderConfig {
    /// API key (direct value or env var reference like "$OPENAI_API_KEY").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,

    /// Custom base URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,

    /// Whether this provider is enabled.
    #[serde(default = "default_enabled")]
    pub enabled: bool,

    /// Default model for this provider.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
}

fn default_enabled() -> bool {
    true
}

/// Main configuration structure for Cortex.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CortexConfig {
    /// Default provider to use.
    #[serde(default = "default_provider")]
    pub default_provider: String,

    /// Default model to use.
    #[serde(default = "default_model")]
    pub default_model: String,

    /// Provider-specific configurations.
    #[serde(default)]
    pub providers: HashMap<String, ProviderConfig>,

    /// Model aliases (e.g., "claude" -> "anthropic/claude-opus-4-20250514").
    #[serde(default)]
    pub aliases: HashMap<String, String>,

    /// Maximum tokens for responses.
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,

    /// Default temperature.
    #[serde(default = "default_temperature")]
    pub temperature: f32,

    /// Auto-save sessions.
    #[serde(default = "default_auto_save")]
    pub auto_save: bool,

    /// Last used model (for persistence across sessions)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_model: Option<String>,

    /// Last used provider
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_provider: Option<String>,
}

fn default_provider() -> String {
    DEFAULT_PROVIDER.to_string()
}

fn default_model() -> String {
    DEFAULT_MODEL.to_string()
}

fn default_max_tokens() -> u32 {
    8192
}

fn default_temperature() -> f32 {
    0.7
}

fn default_auto_save() -> bool {
    true
}

impl Default for CortexConfig {
    fn default() -> Self {
        let mut aliases = HashMap::new();
        // Convenient aliases
        aliases.insert(
            "claude".to_string(),
            "anthropic/claude-opus-4.5".to_string(),
        );
        aliases.insert("opus".to_string(), "anthropic/claude-opus-4.5".to_string());
        aliases.insert(
            "haiku".to_string(),
            "anthropic/claude-haiku-4.5".to_string(),
        );
        aliases.insert(
            "sonnet".to_string(),
            "anthropic/claude-sonnet-4-20250514".to_string(),
        );
        aliases.insert("codex".to_string(), "openai/gpt-5.2-codex".to_string());
        aliases.insert("gpt4".to_string(), "openai/gpt-4o".to_string());
        aliases.insert("gpt".to_string(), "openai/gpt-4o".to_string());
        aliases.insert("o1".to_string(), "openai/o1".to_string());
        aliases.insert("o3".to_string(), "openai/o3".to_string());
        aliases.insert(
            "gemini".to_string(),
            "google/gemini-2.5-pro-preview-06-05".to_string(),
        );
        aliases.insert("deepseek".to_string(), "deepseek/deepseek-chat".to_string());
        aliases.insert("r1".to_string(), "deepseek/deepseek-r1".to_string());
        aliases.insert(
            "llama".to_string(),
            "meta-llama/llama-3.3-70b-instruct".to_string(),
        );

        Self {
            default_provider: default_provider(),
            default_model: default_model(),
            providers: HashMap::new(),
            aliases,
            max_tokens: default_max_tokens(),
            temperature: default_temperature(),
            auto_save: default_auto_save(),
            last_model: None,
            last_provider: None,
        }
    }
}

impl CortexConfig {
    /// Gets the Cortex configuration directory.
    pub fn config_dir() -> Result<PathBuf> {
        let config_dir = if cfg!(windows) {
            dirs::config_dir()
                .context("Could not find config directory")?
                .join("cortex")
        } else {
            dirs::home_dir()
                .context("Could not find home directory")?
                .join(".config")
                .join("cortex")
        };

        Ok(config_dir)
    }

    /// Gets the configuration file path.
    pub fn config_path() -> Result<PathBuf> {
        Ok(Self::config_dir()?.join(CONFIG_FILE))
    }

    /// Gets the sessions directory path.
    pub fn sessions_dir() -> Result<PathBuf> {
        Ok(Self::config_dir()?.join(SESSIONS_DIR))
    }

    /// Loads configuration from file, creating default if not exists.
    ///
    /// Environment variables `CORTEX_MODEL` and `CORTEX_PROVIDER` can be used
    /// to override the default model and provider settings from the config file.
    pub fn load() -> Result<Self> {
        let config_path = Self::config_path()?;

        let mut config = if config_path.exists() {
            let content = std::fs::read_to_string(&config_path)
                .with_context(|| format!("Failed to read config from {:?}", config_path))?;
            serde_json::from_str(&content).with_context(|| "Failed to parse config file")?
        } else {
            // Create default config
            let config = Self::default();
            config.save()?;
            config
        };

        // Apply environment variable overrides
        if let Ok(model) = std::env::var(CORTEX_MODEL_ENV) {
            if !model.is_empty() {
                config.default_model = model;
            }
        }
        if let Ok(provider) = std::env::var(CORTEX_PROVIDER_ENV) {
            if !provider.is_empty() {
                config.default_provider = provider;
            }
        }

        Ok(config)
    }

    /// Saves configuration to file.
    pub fn save(&self) -> Result<()> {
        let config_dir = Self::config_dir()?;
        std::fs::create_dir_all(&config_dir)
            .with_context(|| format!("Failed to create config directory {:?}", config_dir))?;

        let config_path = Self::config_path()?;
        let content = serde_json::to_string_pretty(self).context("Failed to serialize config")?;
        std::fs::write(&config_path, content)
            .with_context(|| format!("Failed to write config to {:?}", config_path))?;

        Ok(())
    }

    /// Gets the provider configuration for a given provider ID.
    pub fn get_provider_config(&self, provider_id: &str) -> Option<&ProviderConfig> {
        self.providers.get(provider_id)
    }

    /// Gets the API key for a provider.
    pub fn get_api_key(&self, provider_id: &str) -> Option<String> {
        let provider_info = PROVIDERS.iter().find(|p| p.id == provider_id)?;
        let config_key = self
            .providers
            .get(provider_id)
            .and_then(|c| c.api_key.as_deref());
        provider_info.get_api_key(config_key)
    }

    /// Gets the base URL for a provider.
    pub fn get_base_url(&self, provider_id: &str) -> Option<String> {
        // First check config override
        if let Some(config) = self.providers.get(provider_id)
            && let Some(url) = &config.base_url
        {
            return Some(url.clone());
        }

        // Fall back to default
        PROVIDERS
            .iter()
            .find(|p| p.id == provider_id)
            .map(|p| p.base_url.to_string())
    }

    /// Resolves a model alias to actual model name.
    pub fn resolve_alias(&self, model: &str) -> String {
        self.aliases
            .get(model)
            .cloned()
            .unwrap_or_else(|| model.to_string())
    }

    /// Lists available providers (those with valid API keys).
    pub fn available_providers(&self) -> Vec<&'static ProviderInfo> {
        PROVIDERS
            .iter()
            .filter(|p| {
                let config_key = self.providers.get(p.id).and_then(|c| c.api_key.as_deref());
                let enabled = self.providers.get(p.id).map(|c| c.enabled).unwrap_or(true);
                enabled && p.is_available(config_key)
            })
            .collect()
    }

    /// Checks if a provider is available.
    pub fn is_provider_available(&self, provider_id: &str) -> bool {
        self.available_providers()
            .iter()
            .any(|p| p.id == provider_id)
    }

    /// Saves the last used model and provider.
    pub fn save_last_model(&mut self, provider: &str, model: &str) -> Result<()> {
        self.last_provider = Some(provider.to_string());
        self.last_model = Some(model.to_string());
        self.save()
    }

    /// Gets the last used model if available.
    pub fn get_last_model(&self) -> Option<(&str, &str)> {
        match (&self.last_provider, &self.last_model) {
            (Some(p), Some(m)) => Some((p.as_str(), m.as_str())),
            _ => None,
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
    fn test_default_config() {
        let config = CortexConfig::default();
        assert_eq!(config.default_provider, "openrouter");
        assert_eq!(config.default_model, "anthropic/claude-opus-4.5");
        assert!(config.auto_save);
    }

    #[test]
    fn test_resolve_alias() {
        let config = CortexConfig::default();
        assert_eq!(config.resolve_alias("claude"), "anthropic/claude-opus-4.5");
        assert_eq!(config.resolve_alias("haiku"), "anthropic/claude-haiku-4.5");
        assert_eq!(config.resolve_alias("codex"), "openai/gpt-5.2-codex");
        assert_eq!(config.resolve_alias("unknown"), "unknown");
    }

    #[test]
    fn test_provider_info() {
        let openrouter = PROVIDERS.iter().find(|p| p.id == "openrouter").unwrap();
        assert_eq!(openrouter.name, "OpenRouter");
        assert!(openrouter.requires_key);

        let ollama = PROVIDERS.iter().find(|p| p.id == "ollama").unwrap();
        assert!(!ollama.requires_key);
    }

    #[test]
    fn test_serialization() {
        let config = CortexConfig::default();
        let json = serde_json::to_string(&config).unwrap();
        let parsed: CortexConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.default_provider, config.default_provider);
    }
}
