//! Ollama HTTP client implementation.

use bytes::BytesMut;
use futures::StreamExt;
use futures::stream::BoxStream;
use semver::Version;
use serde_json::Value as JsonValue;
use std::collections::VecDeque;
use std::io;

use crate::DEFAULT_OLLAMA_URL;
use crate::models::{
    ChatCompletionChunk, ChatCompletionRequest, ChatCompletionResponse, OllamaModel,
};
use crate::parser::pull_events_from_value;
use crate::progress::{PullEvent, PullProgressReporter};
use crate::url::{base_url_to_host_root, is_openai_compatible_base_url};

const OLLAMA_CONNECTION_ERROR: &str = "No running Ollama server detected. Start it with: `ollama serve` (after installing). Install instructions: https://github.com/ollama/ollama?tab=readme-ov-file#ollama";

/// Client for interacting with a local Ollama instance.
pub struct OllamaClient {
    client: reqwest::Client,
    host_root: String,
    uses_openai_compat: bool,
}

impl OllamaClient {
    /// Create a new OllamaClient with the default URL (localhost:11434).
    pub async fn new() -> io::Result<Self> {
        Self::with_base_url(DEFAULT_OLLAMA_URL).await
    }

    /// Create a new OllamaClient with a custom base URL.
    pub async fn with_base_url(base_url: &str) -> io::Result<Self> {
        let uses_openai_compat = is_openai_compatible_base_url(base_url);
        let host_root = base_url_to_host_root(base_url);
        let client = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(5))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let client = Self {
            client,
            host_root,
            uses_openai_compat,
        };
        client.probe_server().await?;
        Ok(client)
    }

    /// Create a client without probing the server (for testing or lazy initialization).
    pub fn without_probe(base_url: &str) -> Self {
        let uses_openai_compat = is_openai_compatible_base_url(base_url);
        let host_root = base_url_to_host_root(base_url);
        let client = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(5))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            client,
            host_root,
            uses_openai_compat,
        }
    }

    /// Get the base URL of this client.
    pub fn base_url(&self) -> &str {
        &self.host_root
    }

    /// Check if the Ollama server is healthy and reachable.
    pub async fn health_check(&self) -> io::Result<bool> {
        match self.probe_server().await {
            Ok(()) => Ok(true),
            Err(_) => Ok(false),
        }
    }

    /// Probe whether the server is reachable by hitting the appropriate health endpoint.
    async fn probe_server(&self) -> io::Result<()> {
        let url = if self.uses_openai_compat {
            format!("{}/v1/models", self.host_root.trim_end_matches('/'))
        } else {
            format!("{}/api/tags", self.host_root.trim_end_matches('/'))
        };
        let resp = self.client.get(url).send().await.map_err(|err| {
            tracing::warn!("Failed to connect to Ollama server: {err:?}");
            io::Error::other(OLLAMA_CONNECTION_ERROR)
        })?;
        if resp.status().is_success() {
            Ok(())
        } else {
            tracing::warn!(
                "Failed to probe server at {}: HTTP {}",
                self.host_root,
                resp.status()
            );
            Err(io::Error::other(OLLAMA_CONNECTION_ERROR))
        }
    }

    /// Return the list of models available on the local Ollama instance.
    pub async fn list_models(&self) -> io::Result<Vec<OllamaModel>> {
        let tags_url = format!("{}/api/tags", self.host_root.trim_end_matches('/'));
        let resp = self
            .client
            .get(tags_url)
            .send()
            .await
            .map_err(io::Error::other)?;
        if !resp.status().is_success() {
            return Ok(Vec::new());
        }
        let val = resp.json::<JsonValue>().await.map_err(io::Error::other)?;
        let models = val
            .get("models")
            .and_then(|m| m.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| serde_json::from_value::<OllamaModel>(v.clone()).ok())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Ok(models)
    }

    /// Return the list of model names known to the local Ollama instance.
    pub async fn fetch_model_names(&self) -> io::Result<Vec<String>> {
        let models = self.list_models().await?;
        Ok(models.into_iter().map(|m| m.name).collect())
    }

    /// Query the server for its version string, returning `None` when unavailable.
    pub async fn fetch_version(&self) -> io::Result<Option<Version>> {
        let version_url = format!("{}/api/version", self.host_root.trim_end_matches('/'));
        let resp = self
            .client
            .get(version_url)
            .send()
            .await
            .map_err(io::Error::other)?;
        if !resp.status().is_success() {
            return Ok(None);
        }
        let val = resp.json::<JsonValue>().await.map_err(io::Error::other)?;
        let Some(version_str) = val.get("version").and_then(|v| v.as_str()).map(str::trim) else {
            return Ok(None);
        };
        let normalized = version_str.trim_start_matches('v');
        match Version::parse(normalized) {
            Ok(version) => Ok(Some(version)),
            Err(err) => {
                tracing::warn!("Failed to parse Ollama version `{version_str}`: {err}");
                Ok(None)
            }
        }
    }

    /// Send a chat completion request and receive the full response.
    pub async fn chat_completion(
        &self,
        request: ChatCompletionRequest,
    ) -> io::Result<ChatCompletionResponse> {
        let url = format!("{}/api/chat", self.host_root.trim_end_matches('/'));
        let mut req = request;
        req.stream = false; // Ensure non-streaming for this method

        let resp = self
            .client
            .post(&url)
            .json(&req)
            .send()
            .await
            .map_err(io::Error::other)?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(io::Error::other(format!(
                "Chat completion failed: HTTP {status}: {body}"
            )));
        }

        let response = resp
            .json::<ChatCompletionResponse>()
            .await
            .map_err(io::Error::other)?;
        Ok(response)
    }

    /// Send a chat completion request and receive a streaming response.
    pub async fn chat_completion_stream(
        &self,
        request: ChatCompletionRequest,
    ) -> io::Result<BoxStream<'static, io::Result<ChatCompletionChunk>>> {
        let url = format!("{}/api/chat", self.host_root.trim_end_matches('/'));
        let mut req = request;
        req.stream = true; // Ensure streaming for this method

        let resp = self
            .client
            .post(&url)
            .json(&req)
            .send()
            .await
            .map_err(io::Error::other)?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(io::Error::other(format!(
                "Chat completion failed: HTTP {status}: {body}"
            )));
        }

        let mut stream = resp.bytes_stream();
        let mut buf = BytesMut::new();

        let s = async_stream::stream! {
            while let Some(chunk) = stream.next().await {
                match chunk {
                    Ok(bytes) => {
                        buf.extend_from_slice(&bytes);
                        while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
                            let line = buf.split_to(pos + 1);
                            if let Ok(text) = std::str::from_utf8(&line) {
                                let text = text.trim();
                                if text.is_empty() { continue; }
                                match serde_json::from_str::<ChatCompletionChunk>(text) {
                                    Ok(chunk) => yield Ok(chunk),
                                    Err(e) => {
                                        tracing::warn!("Failed to parse chunk: {e}");
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        yield Err(io::Error::other(e));
                        return;
                    }
                }
            }
        };

        Ok(Box::pin(s))
    }

    /// Start a model pull and emit streaming events. The returned stream ends when
    /// a Success event is observed or the server closes the connection.
    pub async fn pull_model_stream(
        &self,
        model: &str,
    ) -> io::Result<BoxStream<'static, PullEvent>> {
        let url = format!("{}/api/pull", self.host_root.trim_end_matches('/'));
        let resp = self
            .client
            .post(url)
            .json(&serde_json::json!({"model": model, "stream": true}))
            .send()
            .await
            .map_err(io::Error::other)?;
        if !resp.status().is_success() {
            return Err(io::Error::other(format!(
                "failed to start pull: HTTP {}",
                resp.status()
            )));
        }

        let mut stream = resp.bytes_stream();
        let mut buf = BytesMut::new();
        let _pending: VecDeque<PullEvent> = VecDeque::new();

        let s = async_stream::stream! {
            while let Some(chunk) = stream.next().await {
                match chunk {
                    Ok(bytes) => {
                        buf.extend_from_slice(&bytes);
                        while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
                            let line = buf.split_to(pos + 1);
                            if let Ok(text) = std::str::from_utf8(&line) {
                                let text = text.trim();
                                if text.is_empty() { continue; }
                                if let Ok(value) = serde_json::from_str::<JsonValue>(text) {
                                    for ev in pull_events_from_value(&value) { yield ev; }
                                    if let Some(err_msg) = value.get("error").and_then(|e| e.as_str()) {
                                        yield PullEvent::Error(err_msg.to_string());
                                        return;
                                    }
                                    if let Some(status) = value.get("status").and_then(|s| s.as_str()) {
                                        if status == "success" {
                                            yield PullEvent::Success;
                                            return;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Err(_) => {
                        // Connection error: end the stream.
                        return;
                    }
                }
            }
        };

        Ok(Box::pin(s))
    }

    /// Pull a model with progress callback.
    pub async fn pull_model<F>(&self, model: &str, mut progress_callback: F) -> io::Result<()>
    where
        F: FnMut(&PullEvent),
    {
        progress_callback(&PullEvent::Status(format!("Pulling model {model}...")));
        let mut stream = self.pull_model_stream(model).await?;
        while let Some(event) = stream.next().await {
            progress_callback(&event);
            match event {
                PullEvent::Success => {
                    return Ok(());
                }
                PullEvent::Error(err) => {
                    return Err(io::Error::other(format!("Pull failed: {err}")));
                }
                PullEvent::ChunkProgress { .. } | PullEvent::Status(_) => {
                    continue;
                }
            }
        }
        Err(io::Error::other(
            "Pull stream ended unexpectedly without success.",
        ))
    }

    /// High-level helper to pull a model and drive a progress reporter.
    pub async fn pull_with_reporter(
        &self,
        model: &str,
        reporter: &mut dyn PullProgressReporter,
    ) -> io::Result<()> {
        reporter.on_event(&PullEvent::Status(format!("Pulling model {model}...")))?;
        let mut stream = self.pull_model_stream(model).await?;
        while let Some(event) = stream.next().await {
            reporter.on_event(&event)?;
            match event {
                PullEvent::Success => {
                    return Ok(());
                }
                PullEvent::Error(err) => {
                    return Err(io::Error::other(format!("Pull failed: {err}")));
                }
                PullEvent::ChunkProgress { .. } | PullEvent::Status(_) => {
                    continue;
                }
            }
        }
        Err(io::Error::other(
            "Pull stream ended unexpectedly without success.",
        ))
    }

    /// Low-level constructor given a raw host root, e.g. "http://localhost:11434".
    #[cfg(test)]
    fn from_host_root(host_root: impl Into<String>) -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(5))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            client,
            host_root: host_root.into(),
            uses_openai_compat: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[tokio::test]
    async fn test_fetch_models_happy_path() {
        let server = wiremock::MockServer::start().await;
        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .and(wiremock::matchers::path("/api/tags"))
            .respond_with(
                wiremock::ResponseTemplate::new(200).set_body_raw(
                    serde_json::json!({
                        "models": [
                            {"name": "llama3.2:3b", "size": 1234567890},
                            {"name": "mistral", "size": 987654321_i64}
                        ]
                    })
                    .to_string(),
                    "application/json",
                ),
            )
            .mount(&server)
            .await;

        let client = OllamaClient::from_host_root(server.uri());
        let models = client.list_models().await.expect("fetch models");
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].name, "llama3.2:3b");
        assert_eq!(models[1].name, "mistral");
    }

    #[tokio::test]
    async fn test_fetch_model_names() {
        let server = wiremock::MockServer::start().await;
        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .and(wiremock::matchers::path("/api/tags"))
            .respond_with(
                wiremock::ResponseTemplate::new(200).set_body_raw(
                    serde_json::json!({
                        "models": [
                            {"name": "llama3.2:3b"},
                            {"name": "mistral"}
                        ]
                    })
                    .to_string(),
                    "application/json",
                ),
            )
            .mount(&server)
            .await;

        let client = OllamaClient::from_host_root(server.uri());
        let names = client.fetch_model_names().await.expect("fetch model names");
        assert!(names.contains(&"llama3.2:3b".to_string()));
        assert!(names.contains(&"mistral".to_string()));
    }

    #[tokio::test]
    async fn test_fetch_version() {
        let server = wiremock::MockServer::start().await;
        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .and(wiremock::matchers::path("/api/version"))
            .respond_with(wiremock::ResponseTemplate::new(200).set_body_raw(
                serde_json::json!({ "version": "0.14.1" }).to_string(),
                "application/json",
            ))
            .mount(&server)
            .await;

        let client = OllamaClient::from_host_root(server.uri());
        let version = client.fetch_version().await.expect("version fetch");
        assert_eq!(version, Some(Version::new(0, 14, 1)));
    }

    #[tokio::test]
    async fn test_probe_server_happy_path() {
        let server = wiremock::MockServer::start().await;

        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .and(wiremock::matchers::path("/api/tags"))
            .respond_with(wiremock::ResponseTemplate::new(200))
            .mount(&server)
            .await;

        let client = OllamaClient::from_host_root(server.uri());
        client.probe_server().await.expect("probe native");
    }

    #[tokio::test]
    async fn test_health_check() {
        let server = wiremock::MockServer::start().await;

        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .and(wiremock::matchers::path("/api/tags"))
            .respond_with(wiremock::ResponseTemplate::new(200))
            .mount(&server)
            .await;

        let client = OllamaClient::from_host_root(server.uri());
        let healthy = client.health_check().await.expect("health check");
        assert!(healthy);
    }

    #[tokio::test]
    async fn test_chat_completion() {
        let server = wiremock::MockServer::start().await;

        wiremock::Mock::given(wiremock::matchers::method("POST"))
            .and(wiremock::matchers::path("/api/chat"))
            .respond_with(
                wiremock::ResponseTemplate::new(200).set_body_raw(
                    serde_json::json!({
                        "model": "llama3.2:3b",
                        "created_at": "2024-01-01T00:00:00Z",
                        "message": {
                            "role": "assistant",
                            "content": "Hello! How can I help you?"
                        },
                        "done": true
                    })
                    .to_string(),
                    "application/json",
                ),
            )
            .mount(&server)
            .await;

        let client = OllamaClient::from_host_root(server.uri());
        let request = ChatCompletionRequest::new(
            "llama3.2:3b",
            vec![crate::models::ChatMessage::user("Hello")],
        );
        let response = client
            .chat_completion(request)
            .await
            .expect("chat completion");
        assert_eq!(response.model, "llama3.2:3b");
        assert!(response.done);
        assert_eq!(response.message.content, "Hello! How can I help you?");
    }
}
