//! Hook executor for running hooks.

use crate::{Hook, HookContext, HookResult, HookType};
use std::process::Stdio;
use std::time::Instant;
use tokio::process::Command;
use tokio::sync::RwLock;
use tracing::{debug, error, info, warn};

/// Executor for running hooks.
pub struct HookExecutor {
    /// Registered hooks.
    hooks: RwLock<Vec<Hook>>,
    /// Default timeout in seconds.
    default_timeout: u64,
}

impl HookExecutor {
    pub fn new() -> Self {
        Self {
            hooks: RwLock::new(Vec::new()),
            default_timeout: 30,
        }
    }

    pub fn with_timeout(mut self, secs: u64) -> Self {
        self.default_timeout = secs;
        self
    }

    /// Register a hook.
    pub async fn register(&self, hook: Hook) {
        self.hooks.write().await.push(hook);
    }

    /// Register multiple hooks.
    pub async fn register_all(&self, hooks: Vec<Hook>) {
        self.hooks.write().await.extend(hooks);
    }

    /// Unregister a hook by ID.
    pub async fn unregister(&self, hook_id: &str) {
        self.hooks.write().await.retain(|h| h.id != hook_id);
    }

    /// Run hooks for a specific event type.
    pub async fn run(&self, hook_type: HookType, context: &HookContext) -> Vec<HookResult> {
        let hooks = self.hooks.read().await;
        let matching: Vec<_> = hooks
            .iter()
            .filter(|h| h.enabled && h.hook_type == hook_type)
            .filter(|h| {
                if let Some(ref path) = context.file_path {
                    h.matches_file(&path.to_string_lossy())
                } else {
                    true
                }
            })
            .cloned()
            .collect();
        drop(hooks);

        let mut results = Vec::new();
        for hook in matching {
            let result = self.execute_hook(&hook, context).await;
            let should_continue = result.success || hook.continue_on_error;
            results.push(result);

            if !should_continue {
                break;
            }
        }

        results
    }

    /// Run file edited hooks.
    pub async fn on_file_edited(&self, file_path: &str) -> Vec<HookResult> {
        let context = HookContext::new().with_file(file_path);
        self.run(HookType::FileEdited, &context).await
    }

    /// Run file created hooks.
    pub async fn on_file_created(&self, file_path: &str) -> Vec<HookResult> {
        let context = HookContext::new().with_file(file_path);
        self.run(HookType::FileCreated, &context).await
    }

    /// Run session completed hooks.
    pub async fn on_session_completed(&self, session_id: &str) -> Vec<HookResult> {
        let context = HookContext::new().with_session(session_id);
        self.run(HookType::SessionCompleted, &context).await
    }

    /// Execute a single hook.
    async fn execute_hook(&self, hook: &Hook, context: &HookContext) -> HookResult {
        let start = Instant::now();
        let cmd = hook.build_command(context);

        if cmd.is_empty() {
            return HookResult::failure(&hook.id, "Empty command", 0);
        }

        debug!("Executing hook {}: {:?}", hook.id, cmd);

        let mut command = Command::new(&cmd[0]);
        if cmd.len() > 1 {
            command.args(&cmd[1..]);
        }

        // Set environment
        for (key, value) in &hook.environment {
            command.env(key, value);
        }

        // Add context to environment
        if let Some(ref path) = context.file_path {
            command.env("CORTEX_FILE", path.to_string_lossy().to_string());
        }
        if let Some(ref session_id) = context.session_id {
            command.env("CORTEX_SESSION_ID", session_id);
        }
        if let Some(ref message_id) = context.message_id {
            command.env("CORTEX_MESSAGE_ID", message_id);
        }

        // Set working directory
        if let Some(ref cwd) = hook.cwd {
            command.current_dir(cwd);
        } else if let Some(ref path) = context.file_path {
            if let Some(parent) = path.parent() {
                command.current_dir(parent);
            }
        }

        command.stdout(Stdio::piped());
        command.stderr(Stdio::piped());

        let timeout = hook.timeout_secs.unwrap_or(self.default_timeout);

        let result =
            tokio::time::timeout(std::time::Duration::from_secs(timeout), command.output()).await;

        let duration_ms = start.elapsed().as_millis() as u64;

        match result {
            Ok(Ok(output)) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                let exit_code = output.status.code().unwrap_or(-1);

                if output.status.success() {
                    info!(
                        "Hook {} completed successfully in {}ms",
                        hook.id, duration_ms
                    );
                    HookResult::success(&hook.id, duration_ms)
                        .with_output(stdout, stderr)
                        .with_exit_code(exit_code)
                } else {
                    warn!(
                        "Hook {} failed with code {}: {}",
                        hook.id, exit_code, stderr
                    );
                    HookResult::failure(&hook.id, &stderr, duration_ms)
                        .with_output(stdout, stderr)
                        .with_exit_code(exit_code)
                }
            }
            Ok(Err(e)) => {
                error!("Hook {} execution error: {}", hook.id, e);
                HookResult::failure(&hook.id, e.to_string(), duration_ms)
            }
            Err(_) => {
                error!("Hook {} timed out after {}s", hook.id, timeout);
                HookResult::failure(&hook.id, "Timeout", duration_ms)
            }
        }
    }

    /// Check if command exists.
    pub async fn command_exists(cmd: &str) -> bool {
        #[cfg(windows)]
        let result = Command::new("where")
            .arg(cmd)
            .output()
            .await
            .map(|o| o.status.success())
            .unwrap_or(false);

        #[cfg(not(windows))]
        let result = Command::new("which")
            .arg(cmd)
            .output()
            .await
            .map(|o| o.status.success())
            .unwrap_or(false);

        result
    }
}

impl Default for HookExecutor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[cfg_attr(windows, ignore = "Unix shell commands not available on Windows")]
    async fn test_hook_executor() {
        let executor = HookExecutor::new();

        let hook = Hook::new(
            "echo-test",
            HookType::FileEdited,
            vec!["echo".to_string(), "Hello".to_string()],
        );

        executor.register(hook).await;

        let test_file = std::env::temp_dir().join("test.txt");
        let results = executor.on_file_edited(test_file.to_str().unwrap()).await;
        assert_eq!(results.len(), 1);
        assert!(results[0].success);
    }

    #[tokio::test]
    #[cfg_attr(windows, ignore = "Unix shell commands not available on Windows")]
    async fn test_hook_pattern_matching() {
        let executor = HookExecutor::new();

        let hook = Hook::new("rs-only", HookType::FileEdited, vec!["echo".to_string()])
            .with_pattern("*.rs");

        executor.register(hook).await;

        // Should match .rs files
        let test_rs_file = std::env::temp_dir().join("main.rs");
        let results = executor
            .on_file_edited(test_rs_file.to_str().unwrap())
            .await;
        assert_eq!(results.len(), 1);

        // Should not match .py files
        let test_py_file = std::env::temp_dir().join("main.py");
        let results = executor
            .on_file_edited(test_py_file.to_str().unwrap())
            .await;
        assert_eq!(results.len(), 0);
    }
}
