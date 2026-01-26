//! Hook definitions and types.
//!
//! SECURITY: This module handles hook command building with proper input sanitization.
//! All user-provided values (file paths, session IDs, etc.) are sanitized before
//! being substituted into command templates to prevent command injection attacks.

use cortex_common::sanitize::sanitize_for_shell;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Type of hook trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HookType {
    /// Triggered after a file is edited.
    FileEdited,
    /// Triggered after a file is created.
    FileCreated,
    /// Triggered after a file is deleted.
    FileDeleted,
    /// Triggered when a session completes.
    SessionCompleted,
}

impl HookType {
    pub fn as_str(&self) -> &'static str {
        match self {
            HookType::FileEdited => "file_edited",
            HookType::FileCreated => "file_created",
            HookType::FileDeleted => "file_deleted",
            HookType::SessionCompleted => "session_completed",
        }
    }
}

/// A hook definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hook {
    /// Hook identifier.
    pub id: String,
    /// Hook type.
    pub hook_type: HookType,
    /// File pattern (glob) - for file hooks.
    pub pattern: Option<String>,
    /// Command to execute.
    pub command: Vec<String>,
    /// Environment variables.
    #[serde(default)]
    pub environment: HashMap<String, String>,
    /// Working directory.
    pub cwd: Option<PathBuf>,
    /// Timeout in seconds.
    pub timeout_secs: Option<u64>,
    /// Whether hook is enabled.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Whether to continue on error.
    #[serde(default)]
    pub continue_on_error: bool,
}

fn default_true() -> bool {
    true
}

impl Hook {
    pub fn new(id: impl Into<String>, hook_type: HookType, command: Vec<String>) -> Self {
        Self {
            id: id.into(),
            hook_type,
            pattern: None,
            command,
            environment: HashMap::new(),
            cwd: None,
            timeout_secs: Some(30),
            enabled: true,
            continue_on_error: false,
        }
    }

    pub fn with_pattern(mut self, pattern: impl Into<String>) -> Self {
        self.pattern = Some(pattern.into());
        self
    }

    pub fn with_env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.environment.insert(key.into(), value.into());
        self
    }

    pub fn with_cwd(mut self, cwd: impl Into<PathBuf>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }

    pub fn with_timeout(mut self, secs: u64) -> Self {
        self.timeout_secs = Some(secs);
        self
    }

    /// Check if this hook matches a file path.
    pub fn matches_file(&self, path: &str) -> bool {
        if let Some(ref pattern) = self.pattern {
            glob::Pattern::new(pattern)
                .map(|p| p.matches(path))
                .unwrap_or(false)
        } else {
            true
        }
    }

    /// Build the command with substitutions.
    ///
    /// SECURITY: All substituted values are sanitized to prevent command injection.
    /// The substitution placeholders ({file}, {path}, {session_id}, {message_id})
    /// are replaced with sanitized versions of the context values.
    pub fn build_command(&self, context: &HookContext) -> Vec<String> {
        self.command
            .iter()
            .map(|arg| {
                let mut result = arg.clone();

                // SECURITY: Sanitize file paths before substitution
                if let Some(ref file) = context.file_path {
                    let sanitized_path = sanitize_for_shell(&file.to_string_lossy());
                    result = result.replace("{file}", &sanitized_path);
                    result = result.replace("{path}", &sanitized_path);
                }

                // SECURITY: Sanitize session_id before substitution
                if let Some(ref session_id) = context.session_id {
                    let sanitized_id = sanitize_for_shell(session_id);
                    result = result.replace("{session_id}", &sanitized_id);
                }

                // SECURITY: Sanitize message_id before substitution
                if let Some(ref message_id) = context.message_id {
                    let sanitized_id = sanitize_for_shell(message_id);
                    result = result.replace("{message_id}", &sanitized_id);
                }

                result
            })
            .collect()
    }
}

/// Context for hook execution.
#[derive(Debug, Clone, Default)]
pub struct HookContext {
    /// File path (for file hooks).
    pub file_path: Option<PathBuf>,
    /// Session ID.
    pub session_id: Option<String>,
    /// Message ID.
    pub message_id: Option<String>,
    /// Additional data.
    pub data: HashMap<String, String>,
}

impl HookContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.file_path = Some(path.into());
        self
    }

    pub fn with_session(mut self, session_id: impl Into<String>) -> Self {
        self.session_id = Some(session_id.into());
        self
    }

    pub fn with_message(mut self, message_id: impl Into<String>) -> Self {
        self.message_id = Some(message_id.into());
        self
    }

    pub fn with_data(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.data.insert(key.into(), value.into());
        self
    }
}

/// Result of hook execution.
#[derive(Debug, Clone)]
pub struct HookResult {
    /// Hook ID.
    pub hook_id: String,
    /// Whether hook succeeded.
    pub success: bool,
    /// Exit code.
    pub exit_code: Option<i32>,
    /// Stdout output.
    pub stdout: String,
    /// Stderr output.
    pub stderr: String,
    /// Duration in milliseconds.
    pub duration_ms: u64,
}

impl HookResult {
    pub fn success(hook_id: impl Into<String>, duration_ms: u64) -> Self {
        Self {
            hook_id: hook_id.into(),
            success: true,
            exit_code: Some(0),
            stdout: String::new(),
            stderr: String::new(),
            duration_ms,
        }
    }

    pub fn failure(hook_id: impl Into<String>, error: impl Into<String>, duration_ms: u64) -> Self {
        Self {
            hook_id: hook_id.into(),
            success: false,
            exit_code: None,
            stdout: String::new(),
            stderr: error.into(),
            duration_ms,
        }
    }

    pub fn with_output(mut self, stdout: String, stderr: String) -> Self {
        self.stdout = stdout;
        self.stderr = stderr;
        self
    }

    pub fn with_exit_code(mut self, code: i32) -> Self {
        self.exit_code = Some(code);
        self.success = code == 0;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hook_matches_file() {
        let hook =
            Hook::new("test", HookType::FileEdited, vec!["echo".to_string()]).with_pattern("*.rs");

        assert!(hook.matches_file("main.rs"));
        assert!(hook.matches_file("src/lib.rs"));
        assert!(!hook.matches_file("main.py"));
    }

    #[test]
    fn test_build_command() {
        let hook = Hook::new(
            "test",
            HookType::FileEdited,
            vec![
                "prettier".to_string(),
                "--write".to_string(),
                "{file}".to_string(),
            ],
        );

        let context = HookContext::new().with_file("/project/src/main.ts");

        let cmd = hook.build_command(&context);
        assert_eq!(cmd[2], "/project/src/main.ts");
    }

    #[test]
    fn test_build_command_sanitizes_injection_attempts() {
        let hook = Hook::new(
            "test",
            HookType::FileEdited,
            vec!["echo".to_string(), "{file}".to_string()],
        );

        // Attempt command injection via file path with $() syntax
        let context = HookContext::new().with_file("/project/$(rm -rf /)/main.ts");

        let cmd = hook.build_command(&context);
        // The $ character should be escaped
        assert!(cmd[1].contains("\\$"));

        // Test with backtick injection
        let context2 = HookContext::new().with_file("/project/`rm -rf /`/main.ts");
        let cmd2 = hook.build_command(&context2);
        // The backtick should be escaped
        assert!(cmd2[1].contains("\\`"));
    }

    #[test]
    fn test_sanitize_for_shell() {
        // Test that dangerous characters are escaped
        assert_eq!(sanitize_for_shell("normal-file.txt"), "normal-file.txt");
        assert_eq!(sanitize_for_shell("path/to/file"), "path/to/file");
        assert_eq!(sanitize_for_shell("file$var"), "file\\$var");
        assert_eq!(sanitize_for_shell("file`cmd`"), "file\\`cmd\\`");
        assert_eq!(sanitize_for_shell("file\"quote"), "file\\\"quote");
        assert_eq!(sanitize_for_shell("file\\slash"), "file\\\\slash");
    }
}
