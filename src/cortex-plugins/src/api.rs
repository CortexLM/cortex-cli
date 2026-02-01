//! Plugin API for WASM plugins to interact with Cortex.
//!
//! This module provides the host functions that plugins can call
//! to interact with the Cortex system.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::{PluginError, Result};

/// Context provided to plugins during execution.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PluginContext {
    /// Current session ID
    pub session_id: Option<String>,

    /// Current message ID
    pub message_id: Option<String>,

    /// Working directory
    pub cwd: PathBuf,

    /// Agent name
    pub agent: Option<String>,

    /// Current model
    pub model: Option<String>,

    /// Plugin ID (set by the system)
    pub plugin_id: Option<String>,

    /// Extra data
    #[serde(default)]
    pub extra: HashMap<String, serde_json::Value>,
}

impl PluginContext {
    /// Create a new context with the working directory.
    pub fn new(cwd: impl Into<PathBuf>) -> Self {
        Self {
            cwd: cwd.into(),
            ..Default::default()
        }
    }

    /// Set the session ID.
    pub fn with_session(mut self, session_id: impl Into<String>) -> Self {
        self.session_id = Some(session_id.into());
        self
    }

    /// Set the message ID.
    pub fn with_message(mut self, message_id: impl Into<String>) -> Self {
        self.message_id = Some(message_id.into());
        self
    }

    /// Set the agent name.
    pub fn with_agent(mut self, agent: impl Into<String>) -> Self {
        self.agent = Some(agent.into());
        self
    }

    /// Set the model name.
    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Set the plugin ID.
    pub fn with_plugin(mut self, plugin_id: impl Into<String>) -> Self {
        self.plugin_id = Some(plugin_id.into());
        self
    }

    /// Add extra data.
    pub fn with_extra(mut self, key: impl Into<String>, value: serde_json::Value) -> Self {
        self.extra.insert(key.into(), value);
        self
    }
}

/// Log level for plugin logging.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

/// Command execution result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandResult {
    /// Exit code
    pub exit_code: i32,
    /// Standard output
    pub stdout: String,
    /// Standard error
    pub stderr: String,
    /// Whether the command succeeded
    pub success: bool,
}

/// HTTP request options.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpRequest {
    /// URL to request
    pub url: String,
    /// HTTP method
    pub method: String,
    /// Request headers
    #[serde(default)]
    pub headers: HashMap<String, String>,
    /// Request body
    #[serde(default)]
    pub body: Option<String>,
    /// Timeout in milliseconds
    #[serde(default = "default_timeout")]
    pub timeout_ms: u64,
}

fn default_timeout() -> u64 {
    30000
}

/// HTTP response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpResponse {
    /// Status code
    pub status: u16,
    /// Response headers
    pub headers: HashMap<String, String>,
    /// Response body
    pub body: String,
}

/// Plugin API trait - the interface plugins use to interact with Cortex.
#[async_trait::async_trait]
pub trait PluginApi: Send + Sync {
    // ========== File System ==========

    /// Read a file.
    async fn read_file(&self, path: &str) -> Result<String>;

    /// Write a file.
    async fn write_file(&self, path: &str, content: &str) -> Result<()>;

    /// Check if a file exists.
    async fn file_exists(&self, path: &str) -> Result<bool>;

    /// List directory contents.
    async fn list_dir(&self, path: &str) -> Result<Vec<String>>;

    /// Create a directory.
    async fn create_dir(&self, path: &str) -> Result<()>;

    /// Delete a file.
    async fn delete_file(&self, path: &str) -> Result<()>;

    // ========== Shell ==========

    /// Execute a shell command.
    async fn execute(&self, command: &[String]) -> Result<CommandResult>;

    // ========== Network ==========

    /// Make an HTTP request.
    async fn http_request(&self, request: HttpRequest) -> Result<HttpResponse>;

    // ========== Logging ==========

    /// Log a message.
    fn log(&self, level: LogLevel, message: &str);

    // ========== Configuration ==========

    /// Get a configuration value.
    async fn get_config(&self, key: &str) -> Option<serde_json::Value>;

    /// Set a configuration value.
    async fn set_config(&self, key: &str, value: serde_json::Value) -> Result<()>;

    // ========== Storage ==========

    /// Get a stored value for the plugin.
    async fn storage_get(&self, key: &str) -> Option<serde_json::Value>;

    /// Set a stored value for the plugin.
    async fn storage_set(&self, key: &str, value: serde_json::Value) -> Result<()>;

    /// Delete a stored value.
    async fn storage_delete(&self, key: &str) -> Result<()>;

    // ========== UI ==========

    /// Show a notification.
    async fn show_notification(&self, title: &str, message: &str) -> Result<()>;

    /// Copy text to clipboard.
    async fn copy_to_clipboard(&self, text: &str) -> Result<()>;
}

/// Host functions provided to WASM plugins.
///
/// This struct implements the actual functionality that WASM plugins
/// can call through the API.
pub struct PluginHostFunctions {
    /// Working directory
    cwd: PathBuf,

    /// Plugin ID
    plugin_id: String,

    /// Allowed file paths
    allowed_paths: Vec<PathBuf>,

    /// Allowed commands
    allowed_commands: Vec<String>,

    /// Allowed network domains
    allowed_domains: Option<Vec<String>>,

    /// Plugin storage
    storage: Arc<RwLock<HashMap<String, serde_json::Value>>>,

    /// Configuration
    config: Arc<RwLock<HashMap<String, serde_json::Value>>>,
}

impl PluginHostFunctions {
    /// Create new host functions.
    pub fn new(plugin_id: &str, cwd: PathBuf) -> Self {
        Self {
            cwd,
            plugin_id: plugin_id.to_string(),
            allowed_paths: vec![],
            allowed_commands: vec![],
            allowed_domains: None,
            storage: Arc::new(RwLock::new(HashMap::new())),
            config: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Allow access to specific paths.
    pub fn with_allowed_paths(mut self, paths: Vec<PathBuf>) -> Self {
        self.allowed_paths = paths;
        self
    }

    /// Allow specific commands.
    pub fn with_allowed_commands(mut self, commands: Vec<String>) -> Self {
        self.allowed_commands = commands;
        self
    }

    /// Allow access to specific domains.
    pub fn with_allowed_domains(mut self, domains: Vec<String>) -> Self {
        self.allowed_domains = Some(domains);
        self
    }

    /// Set initial configuration.
    pub async fn with_config(self, config: HashMap<String, serde_json::Value>) -> Self {
        *self.config.write().await = config;
        self
    }

    /// Resolve a path relative to the working directory.
    fn resolve_path(&self, path: &str) -> PathBuf {
        let path = std::path::Path::new(path);
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.cwd.join(path)
        }
    }

    /// Check if a path is allowed.
    fn is_path_allowed(&self, path: &Path) -> bool {
        if self.allowed_paths.is_empty() {
            return true;
        }

        for allowed in &self.allowed_paths {
            if path.starts_with(allowed) {
                return true;
            }
        }

        false
    }

    /// Check if a command is allowed.
    fn is_command_allowed(&self, command: &str) -> bool {
        if self.allowed_commands.is_empty() {
            return true;
        }

        self.allowed_commands
            .iter()
            .any(|c| c == command || c == "*")
    }

    /// Check if a domain is allowed.
    fn is_domain_allowed(&self, url: &str) -> bool {
        let Some(ref domains) = self.allowed_domains else {
            return true;
        };

        if domains.is_empty() {
            return true;
        }

        let Ok(parsed) = url::Url::parse(url) else {
            return false;
        };

        let Some(host) = parsed.host_str() else {
            return false;
        };

        domains
            .iter()
            .any(|d| host == d || host.ends_with(&format!(".{}", d)))
    }
}

#[async_trait::async_trait]
impl PluginApi for PluginHostFunctions {
    async fn read_file(&self, path: &str) -> Result<String> {
        let full_path = self.resolve_path(path);

        if !self.is_path_allowed(&full_path) {
            return Err(PluginError::PermissionDenied(format!(
                "Access to path '{}' is not allowed",
                path
            )));
        }

        tokio::fs::read_to_string(&full_path)
            .await
            .map_err(|e| PluginError::execution_error(&self.plugin_id, e.to_string()))
    }

    async fn write_file(&self, path: &str, content: &str) -> Result<()> {
        let full_path = self.resolve_path(path);

        if !self.is_path_allowed(&full_path) {
            return Err(PluginError::PermissionDenied(format!(
                "Access to path '{}' is not allowed",
                path
            )));
        }

        tokio::fs::write(&full_path, content)
            .await
            .map_err(|e| PluginError::execution_error(&self.plugin_id, e.to_string()))
    }

    async fn file_exists(&self, path: &str) -> Result<bool> {
        let full_path = self.resolve_path(path);

        if !self.is_path_allowed(&full_path) {
            return Err(PluginError::PermissionDenied(format!(
                "Access to path '{}' is not allowed",
                path
            )));
        }

        Ok(tokio::fs::try_exists(&full_path).await.unwrap_or(false))
    }

    async fn list_dir(&self, path: &str) -> Result<Vec<String>> {
        let full_path = self.resolve_path(path);

        if !self.is_path_allowed(&full_path) {
            return Err(PluginError::PermissionDenied(format!(
                "Access to path '{}' is not allowed",
                path
            )));
        }

        let mut entries = Vec::new();
        let mut dir = tokio::fs::read_dir(&full_path)
            .await
            .map_err(|e| PluginError::execution_error(&self.plugin_id, e.to_string()))?;

        while let Some(entry) = dir
            .next_entry()
            .await
            .map_err(|e| PluginError::execution_error(&self.plugin_id, e.to_string()))?
        {
            if let Some(name) = entry.file_name().to_str() {
                entries.push(name.to_string());
            }
        }

        Ok(entries)
    }

    async fn create_dir(&self, path: &str) -> Result<()> {
        let full_path = self.resolve_path(path);

        if !self.is_path_allowed(&full_path) {
            return Err(PluginError::PermissionDenied(format!(
                "Access to path '{}' is not allowed",
                path
            )));
        }

        tokio::fs::create_dir_all(&full_path)
            .await
            .map_err(|e| PluginError::execution_error(&self.plugin_id, e.to_string()))
    }

    async fn delete_file(&self, path: &str) -> Result<()> {
        let full_path = self.resolve_path(path);

        if !self.is_path_allowed(&full_path) {
            return Err(PluginError::PermissionDenied(format!(
                "Access to path '{}' is not allowed",
                path
            )));
        }

        tokio::fs::remove_file(&full_path)
            .await
            .map_err(|e| PluginError::execution_error(&self.plugin_id, e.to_string()))
    }

    async fn execute(&self, command: &[String]) -> Result<CommandResult> {
        if command.is_empty() {
            return Err(PluginError::execution_error(
                &self.plugin_id,
                "Empty command",
            ));
        }

        if !self.is_command_allowed(&command[0]) {
            return Err(PluginError::PermissionDenied(format!(
                "Command '{}' is not allowed",
                command[0]
            )));
        }

        let output = tokio::process::Command::new(&command[0])
            .args(&command[1..])
            .current_dir(&self.cwd)
            .output()
            .await
            .map_err(|e| PluginError::execution_error(&self.plugin_id, e.to_string()))?;

        Ok(CommandResult {
            exit_code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            success: output.status.success(),
        })
    }

    async fn http_request(&self, request: HttpRequest) -> Result<HttpResponse> {
        if !self.is_domain_allowed(&request.url) {
            return Err(PluginError::PermissionDenied(format!(
                "Access to URL '{}' is not allowed",
                request.url
            )));
        }

        let client = reqwest::Client::new();

        let method = request.method.to_uppercase();
        let mut req = match method.as_str() {
            "GET" => client.get(&request.url),
            "POST" => client.post(&request.url),
            "PUT" => client.put(&request.url),
            "DELETE" => client.delete(&request.url),
            "PATCH" => client.patch(&request.url),
            "HEAD" => client.head(&request.url),
            _ => {
                return Err(PluginError::execution_error(
                    &self.plugin_id,
                    format!("Unsupported HTTP method: {}", method),
                ));
            }
        };

        for (key, value) in &request.headers {
            req = req.header(key, value);
        }

        if let Some(body) = request.body {
            req = req.body(body);
        }

        let response = req
            .timeout(std::time::Duration::from_millis(request.timeout_ms))
            .send()
            .await
            .map_err(|e| PluginError::execution_error(&self.plugin_id, e.to_string()))?;

        let status = response.status().as_u16();
        let headers: HashMap<String, String> = response
            .headers()
            .iter()
            .filter_map(|(k, v)| Some((k.to_string(), v.to_str().ok()?.to_string())))
            .collect();

        let body = response
            .text()
            .await
            .map_err(|e| PluginError::execution_error(&self.plugin_id, e.to_string()))?;

        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }

    fn log(&self, level: LogLevel, message: &str) {
        match level {
            LogLevel::Trace => tracing::trace!(plugin = %self.plugin_id, "{}", message),
            LogLevel::Debug => tracing::debug!(plugin = %self.plugin_id, "{}", message),
            LogLevel::Info => tracing::info!(plugin = %self.plugin_id, "{}", message),
            LogLevel::Warn => tracing::warn!(plugin = %self.plugin_id, "{}", message),
            LogLevel::Error => tracing::error!(plugin = %self.plugin_id, "{}", message),
        }
    }

    async fn get_config(&self, key: &str) -> Option<serde_json::Value> {
        self.config.read().await.get(key).cloned()
    }

    async fn set_config(&self, key: &str, value: serde_json::Value) -> Result<()> {
        self.config.write().await.insert(key.to_string(), value);
        Ok(())
    }

    async fn storage_get(&self, key: &str) -> Option<serde_json::Value> {
        self.storage.read().await.get(key).cloned()
    }

    async fn storage_set(&self, key: &str, value: serde_json::Value) -> Result<()> {
        self.storage.write().await.insert(key.to_string(), value);
        Ok(())
    }

    async fn storage_delete(&self, key: &str) -> Result<()> {
        self.storage.write().await.remove(key);
        Ok(())
    }

    async fn show_notification(&self, title: &str, message: &str) -> Result<()> {
        // This would integrate with the TUI notification system
        tracing::info!(
            plugin = %self.plugin_id,
            title = %title,
            "Plugin notification: {}",
            message
        );
        Ok(())
    }

    async fn copy_to_clipboard(&self, text: &str) -> Result<()> {
        // This would integrate with the clipboard system
        tracing::debug!(
            plugin = %self.plugin_id,
            "Copy to clipboard: {} chars",
            text.len()
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plugin_context() {
        let ctx = PluginContext::new("/tmp")
            .with_session("session-123")
            .with_agent("build")
            .with_model("gpt-4");

        assert_eq!(ctx.session_id, Some("session-123".to_string()));
        assert_eq!(ctx.agent, Some("build".to_string()));
        assert_eq!(ctx.model, Some("gpt-4".to_string()));
    }

    #[test]
    fn test_host_functions_path_resolution() {
        let host = PluginHostFunctions::new("test", PathBuf::from("/home/user"));

        assert_eq!(
            host.resolve_path("file.txt"),
            PathBuf::from("/home/user/file.txt")
        );
        assert_eq!(
            host.resolve_path("/absolute/path"),
            PathBuf::from("/absolute/path")
        );
    }

    #[test]
    fn test_host_functions_path_allowed() {
        let host = PluginHostFunctions::new("test", PathBuf::from("/home/user"))
            .with_allowed_paths(vec![PathBuf::from("/home/user/project")]);

        assert!(host.is_path_allowed(&PathBuf::from("/home/user/project/file.txt")));
        assert!(!host.is_path_allowed(&PathBuf::from("/home/user/other/file.txt")));
    }

    #[test]
    fn test_host_functions_command_allowed() {
        let host = PluginHostFunctions::new("test", PathBuf::from("/tmp"))
            .with_allowed_commands(vec!["ls".to_string(), "cat".to_string()]);

        assert!(host.is_command_allowed("ls"));
        assert!(host.is_command_allowed("cat"));
        assert!(!host.is_command_allowed("rm"));
    }

    #[test]
    fn test_host_functions_domain_allowed() {
        let host = PluginHostFunctions::new("test", PathBuf::from("/tmp"))
            .with_allowed_domains(vec!["example.com".to_string()]);

        assert!(host.is_domain_allowed("https://example.com/api"));
        assert!(host.is_domain_allowed("https://api.example.com/v1"));
        assert!(!host.is_domain_allowed("https://other.com/api"));
    }
}
