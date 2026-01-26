//! Ollama client library for Cortex CLI.
//!
//! This crate provides a client for interacting with local Ollama instances,
//! including model listing, pulling, and health checking.

mod client;
mod models;
mod parser;
mod progress;
mod url;

pub use client::OllamaClient;
pub use models::{OllamaModel, ChatCompletionRequest, ChatCompletionResponse, ChatMessage, Role};
pub use progress::{
    CliProgressReporter, CollectingProgressReporter, NoOpProgressReporter, PullEvent,
    PullProgressReporter, TuiProgressReporter,
};

/// Default OSS model to use when `--oss` is passed without an explicit `-m`.
pub const DEFAULT_OSS_MODEL: &str = "llama3.2:3b";

/// Default Ollama server URL.
pub const DEFAULT_OLLAMA_URL: &str = "http://localhost:11434";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_model() {
        assert_eq!(DEFAULT_OSS_MODEL, "llama3.2:3b");
    }

    #[test]
    fn test_default_url() {
        assert_eq!(DEFAULT_OLLAMA_URL, "http://localhost:11434");
    }
}
