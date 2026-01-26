//! Data models for Ollama API interactions.

use serde::{Deserialize, Serialize};

/// Represents a model available in Ollama.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaModel {
    /// The model name (e.g., "llama3.2:3b", "mistral").
    pub name: String,
    /// The model's digest/hash.
    #[serde(default)]
    pub digest: Option<String>,
    /// Size of the model in bytes.
    #[serde(default)]
    pub size: Option<u64>,
    /// When the model was last modified.
    #[serde(default)]
    pub modified_at: Option<String>,
    /// Model details.
    #[serde(default)]
    pub details: Option<ModelDetails>,
}

/// Additional details about a model.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelDetails {
    /// The format of the model (e.g., "gguf").
    #[serde(default)]
    pub format: Option<String>,
    /// The model family (e.g., "llama").
    #[serde(default)]
    pub family: Option<String>,
    /// Model families this model belongs to.
    #[serde(default)]
    pub families: Option<Vec<String>>,
    /// Parameter size (e.g., "3.2B").
    #[serde(default)]
    pub parameter_size: Option<String>,
    /// Quantization level (e.g., "Q4_K_M").
    #[serde(default)]
    pub quantization_level: Option<String>,
}

/// Message role in a chat conversation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
}

/// A single message in a chat conversation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    /// The role of the message sender.
    pub role: Role,
    /// The content of the message.
    pub content: String,
    /// Optional images (base64 encoded) for multimodal models.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub images: Option<Vec<String>>,
}

impl ChatMessage {
    /// Create a new system message.
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: Role::System,
            content: content.into(),
            images: None,
        }
    }

    /// Create a new user message.
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: Role::User,
            content: content.into(),
            images: None,
        }
    }

    /// Create a new assistant message.
    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: Role::Assistant,
            content: content.into(),
            images: None,
        }
    }

    /// Create a new user message with images.
    pub fn user_with_images(content: impl Into<String>, images: Vec<String>) -> Self {
        Self {
            role: Role::User,
            content: content.into(),
            images: Some(images),
        }
    }
}

/// Request for a chat completion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatCompletionRequest {
    /// The model to use.
    pub model: String,
    /// The conversation messages.
    pub messages: Vec<ChatMessage>,
    /// Whether to stream the response.
    #[serde(default)]
    pub stream: bool,
    /// Optional generation options.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<GenerationOptions>,
    /// Format of the response (e.g., "json").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Keep the model loaded in memory.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_alive: Option<String>,
}

impl ChatCompletionRequest {
    /// Create a new chat completion request.
    pub fn new(model: impl Into<String>, messages: Vec<ChatMessage>) -> Self {
        Self {
            model: model.into(),
            messages,
            stream: false,
            options: None,
            format: None,
            keep_alive: None,
        }
    }

    /// Enable streaming for this request.
    pub fn with_stream(mut self, stream: bool) -> Self {
        self.stream = stream;
        self
    }

    /// Set generation options.
    pub fn with_options(mut self, options: GenerationOptions) -> Self {
        self.options = Some(options);
        self
    }
}

/// Options for text generation.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GenerationOptions {
    /// Temperature for sampling (0.0 to 1.0).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    /// Top-p sampling parameter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,
    /// Top-k sampling parameter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_k: Option<i32>,
    /// Maximum number of tokens to generate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num_predict: Option<i32>,
    /// Stop sequences.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop: Option<Vec<String>>,
    /// Random seed for reproducibility.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
}

/// Response from a chat completion request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatCompletionResponse {
    /// The model used.
    pub model: String,
    /// When the response was created.
    pub created_at: String,
    /// The response message.
    pub message: ChatMessage,
    /// Whether the response is complete.
    #[serde(default)]
    pub done: bool,
    /// Reason the generation stopped.
    #[serde(default)]
    pub done_reason: Option<String>,
    /// Total duration in nanoseconds.
    #[serde(default)]
    pub total_duration: Option<u64>,
    /// Time spent loading the model in nanoseconds.
    #[serde(default)]
    pub load_duration: Option<u64>,
    /// Number of tokens in the prompt.
    #[serde(default)]
    pub prompt_eval_count: Option<u32>,
    /// Time spent evaluating the prompt in nanoseconds.
    #[serde(default)]
    pub prompt_eval_duration: Option<u64>,
    /// Number of tokens generated.
    #[serde(default)]
    pub eval_count: Option<u32>,
    /// Time spent generating tokens in nanoseconds.
    #[serde(default)]
    pub eval_duration: Option<u64>,
}

/// Streaming response chunk from chat completion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatCompletionChunk {
    /// The model used.
    pub model: String,
    /// When this chunk was created.
    pub created_at: String,
    /// The partial message.
    pub message: ChatMessage,
    /// Whether this is the final chunk.
    #[serde(default)]
    pub done: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chat_message_constructors() {
        let sys = ChatMessage::system("You are helpful");
        assert_eq!(sys.role, Role::System);
        assert_eq!(sys.content, "You are helpful");

        let user = ChatMessage::user("Hello");
        assert_eq!(user.role, Role::User);
        assert_eq!(user.content, "Hello");

        let asst = ChatMessage::assistant("Hi there!");
        assert_eq!(asst.role, Role::Assistant);
        assert_eq!(asst.content, "Hi there!");
    }

    #[test]
    fn test_chat_completion_request() {
        let req = ChatCompletionRequest::new(
            "llama3.2:3b",
            vec![ChatMessage::user("Hello")],
        );
        assert_eq!(req.model, "llama3.2:3b");
        assert!(!req.stream);
        assert_eq!(req.messages.len(), 1);
    }

    #[test]
    fn test_chat_completion_request_with_options() {
        let opts = GenerationOptions {
            temperature: Some(0.7),
            top_p: Some(0.9),
            ..Default::default()
        };
        let req = ChatCompletionRequest::new("llama3.2:3b", vec![])
            .with_stream(true)
            .with_options(opts);
        assert!(req.stream);
        assert!(req.options.is_some());
    }

    #[test]
    fn test_serialize_chat_message() {
        let msg = ChatMessage::user("Hello");
        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains("\"role\":\"user\""));
        assert!(json.contains("\"content\":\"Hello\""));
    }
}
