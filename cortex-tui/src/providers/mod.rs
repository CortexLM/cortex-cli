//! Provider management for Cortex TUI.
//!
//! This module provides direct access to AI model providers without going through
//! a backend session. It manages provider configuration, API keys, and model selection.
//!
//! ## Supported Providers
//!
//! - **OpenRouter** (default) - Access to 200+ models via unified API
//! - **Anthropic** - Claude models
//! - **OpenAI** - GPT models
//! - **Google** - Gemini models
//! - **Groq** - Fast inference
//! - **Mistral** - Mistral models
//! - **xAI** - Grok models
//! - **DeepSeek** - DeepSeek models
//! - **Together** - Open source models
//! - **Perplexity** - Search-augmented models
//! - **Cohere** - Command models
//! - **Cerebras** - Fast inference
//! - **Ollama** - Local models (no API key)
//!
//! ## Example
//!
//! ```rust,ignore
//! use cortex_tui::providers::ProviderManager;
//!
//! // Load configuration and create manager
//! let mut manager = ProviderManager::load()?;
//!
//! // Send a completion request
//! let messages = vec![Message::user("Hello!")];
//! let stream = manager.complete(messages).await?;
//! ```

pub mod config;
pub mod manager;
pub mod models;

pub use config::{CortexConfig, PROVIDERS, ProviderConfig, ProviderInfo};
pub use manager::ProviderManager;
pub use models::{ModelInfo, get_models_for_provider, get_popular_models};
