//! Plugin API for plugins to interact with Fabric.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Context provided to plugins during execution.
#[derive(Debug, Clone, Default)]
pub struct PluginContext {
    /// Current session ID.
    pub session_id: Option<String>,
    /// Current message ID.
    pub message_id: Option<String>,
    /// Working directory.
    pub cwd: PathBuf,
    /// Agent name.
    pub agent: Option<String>,
    /// Extra data.
    pub extra: HashMap<String, serde_json::Value>,
}

impl PluginContext {
    pub fn new(cwd: impl Into<PathBuf>) -> Self {
        Self {
            cwd: cwd.into(),
            ..Default::default()
        }
    }

    pub fn with_session(mut self, session_id: impl Into<String>) -> Self {
        self.session_id = Some(session_id.into());
        self
    }

    pub fn with_message(mut self, message_id: impl Into<String>) -> Self {
        self.message_id = Some(message_id.into());
        self
    }

    pub fn with_agent(mut self, agent: impl Into<String>) -> Self {
        self.agent = Some(agent.into());
        self
    }

    pub fn with_extra(mut self, key: impl Into<String>, value: serde_json::Value) -> Self {
        self.extra.insert(key.into(), value);
        self
    }
}

/// API available to plugins.
#[async_trait::async_trait]
pub trait PluginApi: Send + Sync {
    /// Read a file.
    async fn read_file(&self, path: &str) -> crate::Result<String>;

    /// Write a file.
    async fn write_file(&self, path: &str, content: &str) -> crate::Result<()>;

    /// Execute a command.
    async fn execute(&self, command: &[String]) -> crate::Result<CommandResult>;

    /// Log a message.
    fn log(&self, level: LogLevel, message: &str);

    /// Get configuration value.
    async fn get_config(&self, key: &str) -> Option<serde_json::Value>;

    /// Set configuration value.
    async fn set_config(&self, key: &str, value: serde_json::Value) -> crate::Result<()>;
}

/// Command execution result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub success: bool,
}

/// Log level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// Default plugin API implementation.
pub struct DefaultPluginApi {
    cwd: PathBuf,
}

impl DefaultPluginApi {
    pub fn new(cwd: impl Into<PathBuf>) -> Self {
        Self { cwd: cwd.into() }
    }
}

#[async_trait::async_trait]
impl PluginApi for DefaultPluginApi {
    async fn read_file(&self, path: &str) -> crate::Result<String> {
        let full_path = if std::path::Path::new(path).is_absolute() {
            PathBuf::from(path)
        } else {
            self.cwd.join(path)
        };

        tokio::fs::read_to_string(&full_path)
            .await
            .map_err(|e| crate::PluginError::ExecutionError(e.to_string()))
    }

    async fn write_file(&self, path: &str, content: &str) -> crate::Result<()> {
        let full_path = if std::path::Path::new(path).is_absolute() {
            PathBuf::from(path)
        } else {
            self.cwd.join(path)
        };

        tokio::fs::write(&full_path, content)
            .await
            .map_err(|e| crate::PluginError::ExecutionError(e.to_string()))
    }

    async fn execute(&self, command: &[String]) -> crate::Result<CommandResult> {
        if command.is_empty() {
            return Err(crate::PluginError::ExecutionError("Empty command".into()));
        }

        let output = tokio::process::Command::new(&command[0])
            .args(&command[1..])
            .current_dir(&self.cwd)
            .output()
            .await
            .map_err(|e| crate::PluginError::ExecutionError(e.to_string()))?;

        Ok(CommandResult {
            exit_code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            success: output.status.success(),
        })
    }

    fn log(&self, level: LogLevel, message: &str) {
        match level {
            LogLevel::Debug => tracing::debug!("{}", message),
            LogLevel::Info => tracing::info!("{}", message),
            LogLevel::Warn => tracing::warn!("{}", message),
            LogLevel::Error => tracing::error!("{}", message),
        }
    }

    async fn get_config(&self, _key: &str) -> Option<serde_json::Value> {
        None // TODO: Implement config access
    }

    async fn set_config(&self, _key: &str, _value: serde_json::Value) -> crate::Result<()> {
        Ok(()) // TODO: Implement config access
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plugin_context() {
        let ctx = PluginContext::new("/tmp")
            .with_session("session-123")
            .with_agent("build");

        assert_eq!(ctx.session_id, Some("session-123".to_string()));
        assert_eq!(ctx.agent, Some("build".to_string()));
    }
}
