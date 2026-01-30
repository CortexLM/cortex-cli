//! Git Hooks Integration for Cortex CLI.
//!
//! This module provides AI-powered git hooks for:
//! - Pre-commit code review and validation
//! - Commit message generation and validation  
//! - Pre-push safety checks
//! - Security scanning for secrets
//!
//! # Example
//!
//! ```no_run
//! use cortex_engine::git::{HookManager, GitHook, HookConfig};
//!
//! # async fn example() -> anyhow::Result<()> {
//! // Create hook manager for current repository
//! let manager = HookManager::new(".")?;
//!
//! // Install pre-commit hook with AI review
//! let config = HookConfig::default()
//!     .with_ai_review(true)
//!     .with_secrets_check(true)
//!     .with_blocking(true);
//! manager.install_hook(GitHook::PreCommit, config).await?;
//!
//! // Run hook manually
//! let result = manager.run_hook(GitHook::PreCommit, &[]).await?;
//! if result.passed {
//!     println!("Hook passed!");
//! }
//! # Ok(())
//! # }
//! ```

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use async_trait::async_trait;
use regex::Regex;
use serde::{Deserialize, Serialize};
use tracing::info;

use crate::error::{CortexError, Result};
use crate::git_info::{GitDiff, find_git_root};

// ============================================================================
// Git Hook Types
// ============================================================================

/// Supported git hook types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GitHook {
    /// Pre-commit: runs before commit is created
    PreCommit,
    /// Prepare-commit-msg: runs before commit message editor
    PrepareCommitMsg,
    /// Commit-msg: validates commit message
    CommitMsg,
    /// Post-commit: runs after commit is created
    PostCommit,
    /// Pre-push: runs before push to remote
    PrePush,
    /// Pre-rebase: runs before rebase starts
    PreRebase,
}

impl GitHook {
    /// Get the hook filename.
    pub fn filename(&self) -> &'static str {
        match self {
            Self::PreCommit => "pre-commit",
            Self::PrepareCommitMsg => "prepare-commit-msg",
            Self::CommitMsg => "commit-msg",
            Self::PostCommit => "post-commit",
            Self::PrePush => "pre-push",
            Self::PreRebase => "pre-rebase",
        }
    }

    /// Get a description of the hook.
    pub fn description(&self) -> &'static str {
        match self {
            Self::PreCommit => "Runs before commit is created",
            Self::PrepareCommitMsg => "Prepares commit message before editor opens",
            Self::CommitMsg => "Validates commit message format",
            Self::PostCommit => "Runs after commit is created",
            Self::PrePush => "Runs before pushing to remote",
            Self::PreRebase => "Runs before rebase starts",
        }
    }

    /// Parse hook from string.
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().replace('_', "-").as_str() {
            "pre-commit" => Some(Self::PreCommit),
            "prepare-commit-msg" => Some(Self::PrepareCommitMsg),
            "commit-msg" => Some(Self::CommitMsg),
            "post-commit" => Some(Self::PostCommit),
            "pre-push" => Some(Self::PrePush),
            "pre-rebase" => Some(Self::PreRebase),
            _ => None,
        }
    }

    /// Get all hook types.
    pub fn all() -> Vec<Self> {
        vec![
            Self::PreCommit,
            Self::PrepareCommitMsg,
            Self::CommitMsg,
            Self::PostCommit,
            Self::PrePush,
            Self::PreRebase,
        ]
    }
}

impl std::fmt::Display for GitHook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.filename())
    }
}

// ============================================================================
// Hook Configuration
// ============================================================================

/// Configuration for a git hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookConfig {
    /// Whether the hook is enabled.
    pub enabled: bool,
    /// Enable AI-powered review.
    pub ai_review: bool,
    /// Block commit/push on issues found.
    pub block_on_issues: bool,
    /// AI model to use for review.
    pub model: Option<String>,
    /// Custom prompt for AI review.
    pub custom_prompt: Option<String>,
    /// Run linters before commit.
    pub run_linters: bool,
    /// Check for secrets.
    pub check_secrets: bool,
    /// Check for TODO/FIXME comments.
    pub check_todos: bool,
    /// Validate conventional commits format.
    pub conventional_commits: bool,
    /// Required commit message sections.
    pub required_sections: Vec<String>,
    /// Minimum commit message length.
    pub min_message_length: usize,
    /// Maximum commit message length for first line.
    pub max_subject_length: usize,
    /// Custom patterns to check for.
    pub custom_patterns: Vec<PatternCheck>,
    /// Timeout in seconds.
    pub timeout_secs: u64,
}

impl Default for HookConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ai_review: false,
            block_on_issues: false,
            model: None,
            custom_prompt: None,
            run_linters: true,
            check_secrets: true,
            check_todos: false,
            conventional_commits: true,
            required_sections: Vec::new(),
            min_message_length: 10,
            max_subject_length: 72,
            custom_patterns: Vec::new(),
            timeout_secs: 60,
        }
    }
}

impl HookConfig {
    /// Create a new config with AI review enabled.
    pub fn with_ai_review(mut self, enabled: bool) -> Self {
        self.ai_review = enabled;
        self
    }

    /// Set blocking mode.
    pub fn with_blocking(mut self, block: bool) -> Self {
        self.block_on_issues = block;
        self
    }

    /// Set the AI model.
    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Enable/disable secret checking.
    pub fn with_secrets_check(mut self, enabled: bool) -> Self {
        self.check_secrets = enabled;
        self
    }

    /// Enable/disable TODO checking.
    pub fn with_todo_check(mut self, enabled: bool) -> Self {
        self.check_todos = enabled;
        self
    }

    /// Set conventional commits requirement.
    pub fn with_conventional_commits(mut self, enabled: bool) -> Self {
        self.conventional_commits = enabled;
        self
    }

    /// Add a custom pattern check.
    pub fn with_pattern(mut self, pattern: PatternCheck) -> Self {
        self.custom_patterns.push(pattern);
        self
    }
}

/// Custom pattern to check in code.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatternCheck {
    /// Pattern name.
    pub name: String,
    /// Regex pattern.
    pub pattern: String,
    /// Error message if found.
    pub message: String,
    /// Whether to block on match.
    pub blocking: bool,
    /// File patterns to check (glob).
    pub file_patterns: Vec<String>,
}

impl PatternCheck {
    /// Create a new pattern check.
    pub fn new(
        name: impl Into<String>,
        pattern: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            pattern: pattern.into(),
            message: message.into(),
            blocking: true,
            file_patterns: Vec::new(),
        }
    }

    /// Set blocking behavior.
    pub fn with_blocking(mut self, blocking: bool) -> Self {
        self.blocking = blocking;
        self
    }

    /// Add file patterns.
    pub fn with_file_patterns(mut self, patterns: Vec<String>) -> Self {
        self.file_patterns = patterns;
        self
    }
}

// ============================================================================
// Hook Execution Results
// ============================================================================

/// Result of hook execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookExecutionResult {
    /// Hook that was executed.
    pub hook: GitHook,
    /// Whether the hook passed.
    pub passed: bool,
    /// Exit code (0 = success).
    pub exit_code: i32,
    /// Issues found during execution.
    pub issues: Vec<HookIssue>,
    /// Warnings (non-blocking).
    pub warnings: Vec<String>,
    /// Execution duration.
    pub duration_ms: u64,
    /// Output from hook execution.
    pub output: String,
    /// Generated commit message (for prepare-commit-msg).
    pub generated_message: Option<String>,
    /// AI review summary (if AI review enabled).
    pub ai_review: Option<String>,
}

impl HookExecutionResult {
    /// Create a new successful result.
    pub fn success(hook: GitHook, duration_ms: u64) -> Self {
        Self {
            hook,
            passed: true,
            exit_code: 0,
            issues: Vec::new(),
            warnings: Vec::new(),
            duration_ms,
            output: String::new(),
            generated_message: None,
            ai_review: None,
        }
    }

    /// Create a new failed result.
    pub fn failure(
        hook: GitHook,
        exit_code: i32,
        issues: Vec<HookIssue>,
        duration_ms: u64,
    ) -> Self {
        Self {
            hook,
            passed: false,
            exit_code,
            issues,
            warnings: Vec::new(),
            duration_ms,
            output: String::new(),
            generated_message: None,
            ai_review: None,
        }
    }

    /// Add output to the result.
    pub fn with_output(mut self, output: impl Into<String>) -> Self {
        self.output = output.into();
        self
    }

    /// Add a warning.
    pub fn with_warning(mut self, warning: impl Into<String>) -> Self {
        self.warnings.push(warning.into());
        self
    }

    /// Add generated message.
    pub fn with_generated_message(mut self, message: impl Into<String>) -> Self {
        self.generated_message = Some(message.into());
        self
    }

    /// Add AI review.
    pub fn with_ai_review(mut self, review: impl Into<String>) -> Self {
        self.ai_review = Some(review.into());
        self
    }

    /// Check if there are any blocking issues.
    pub fn has_blocking_issues(&self) -> bool {
        self.issues
            .iter()
            .any(|i| i.severity == IssueSeverity::Error)
    }
}

/// Issue found during hook execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookIssue {
    /// Issue category.
    pub category: IssueCategory,
    /// Severity level.
    pub severity: IssueSeverity,
    /// Issue message.
    pub message: String,
    /// File where issue was found.
    pub file: Option<PathBuf>,
    /// Line number.
    pub line: Option<usize>,
    /// Suggestion for fixing.
    pub suggestion: Option<String>,
}

impl HookIssue {
    /// Create a new issue.
    pub fn new(
        category: IssueCategory,
        severity: IssueSeverity,
        message: impl Into<String>,
    ) -> Self {
        Self {
            category,
            severity,
            message: message.into(),
            file: None,
            line: None,
            suggestion: None,
        }
    }

    /// Add file location.
    pub fn with_file(mut self, file: impl Into<PathBuf>) -> Self {
        self.file = Some(file.into());
        self
    }

    /// Add line number.
    pub fn with_line(mut self, line: usize) -> Self {
        self.line = Some(line);
        self
    }

    /// Add suggestion.
    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestion = Some(suggestion.into());
        self
    }

    /// Create a secret detection issue.
    pub fn secret(file: impl Into<PathBuf>, line: usize, pattern_name: &str) -> Self {
        Self::new(
            IssueCategory::Security,
            IssueSeverity::Error,
            format!("Potential secret detected: {}", pattern_name),
        )
        .with_file(file)
        .with_line(line)
        .with_suggestion("Remove the secret and use environment variables instead")
    }

    /// Create a TODO/FIXME issue.
    pub fn todo(file: impl Into<PathBuf>, line: usize, content: &str) -> Self {
        Self::new(
            IssueCategory::CodeQuality,
            IssueSeverity::Warning,
            format!("TODO/FIXME found: {}", content),
        )
        .with_file(file)
        .with_line(line)
    }
}

/// Category of hook issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueCategory {
    /// Security issues (secrets, vulnerabilities).
    Security,
    /// Code quality issues.
    CodeQuality,
    /// Formatting issues.
    Formatting,
    /// Commit message issues.
    CommitMessage,
    /// Test failures.
    Tests,
    /// Lint errors.
    Lint,
    /// Custom pattern match.
    CustomPattern,
}

impl std::fmt::Display for IssueCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Security => write!(f, "Security"),
            Self::CodeQuality => write!(f, "Code Quality"),
            Self::Formatting => write!(f, "Formatting"),
            Self::CommitMessage => write!(f, "Commit Message"),
            Self::Tests => write!(f, "Tests"),
            Self::Lint => write!(f, "Lint"),
            Self::CustomPattern => write!(f, "Custom Pattern"),
        }
    }
}

/// Severity level of an issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueSeverity {
    /// Error - blocks commit/push.
    Error,
    /// Warning - reported but doesn't block.
    Warning,
    /// Info - informational only.
    Info,
}

impl std::fmt::Display for IssueSeverity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Error => write!(f, "ERROR"),
            Self::Warning => write!(f, "WARNING"),
            Self::Info => write!(f, "INFO"),
        }
    }
}

/// Status of an installed hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookStatus {
    /// Hook type.
    pub hook: GitHook,
    /// Whether the hook is installed.
    pub installed: bool,
    /// Whether it's a Cortex hook.
    pub is_cortex: bool,
    /// Hook configuration (if Cortex hook).
    pub config: Option<HookConfig>,
    /// Path to hook file.
    pub path: PathBuf,
}

// ============================================================================
// Hook Manager
// ============================================================================

/// Cortex hook file marker.
const CORTEX_HOOK_MARKER: &str = "# Cortex Git Hook";

/// Default hook script template.
const HOOK_SCRIPT_TEMPLATE: &str = r#"#!/bin/bash
# Cortex Git Hook - {hook_name}
# Installed by Cortex CLI
# Do not edit manually - use 'cortex hooks' commands

exec cortex hook run {hook_name} "$@"
"#;

/// Windows hook script template.
const HOOK_SCRIPT_TEMPLATE_WIN: &str = r#"#!/bin/sh
# Cortex Git Hook - {hook_name}
# Installed by Cortex CLI
# Do not edit manually - use 'cortex hooks' commands

cortex.exe hook run {hook_name} "$@"
"#;

/// Manager for git hooks.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct HookManager {
    /// Repository root path.
    repo_path: PathBuf,
    /// Git hooks directory.
    hooks_dir: PathBuf,
    /// Hook configurations.
    configs: HashMap<GitHook, HookConfig>,
}

impl HookManager {
    /// Create a new hook manager for a repository.
    pub fn new(repo_path: impl AsRef<Path>) -> Result<Self> {
        let repo_path = find_git_root(repo_path.as_ref())?;
        let hooks_dir = repo_path.join(".git").join("hooks");

        Ok(Self {
            repo_path,
            hooks_dir,
            configs: HashMap::new(),
        })
    }

    /// Get the repository path.
    pub fn repo_path(&self) -> &Path {
        &self.repo_path
    }

    /// Get the hooks directory.
    pub fn hooks_dir(&self) -> &Path {
        &self.hooks_dir
    }

    /// Install a git hook.
    pub async fn install_hook(&self, hook: GitHook, config: HookConfig) -> Result<()> {
        let hook_path = self.hooks_dir.join(hook.filename());

        // Check for existing non-Cortex hook
        if hook_path.exists() && !self.is_cortex_hook(&hook_path)? {
            // Backup existing hook
            let backup_path = hook_path.with_extension("backup");
            fs::rename(&hook_path, &backup_path).map_err(|e| {
                CortexError::Internal(format!("Failed to backup existing hook: {}", e))
            })?;
            info!(
                "Backed up existing {} hook to {}",
                hook,
                backup_path.display()
            );
        }

        // Create hooks directory if needed
        if !self.hooks_dir.exists() {
            fs::create_dir_all(&self.hooks_dir).map_err(|e| {
                CortexError::Internal(format!("Failed to create hooks directory: {}", e))
            })?;
        }

        // Generate hook script
        let script = self.generate_hook_script(hook);

        // Write hook file
        fs::write(&hook_path, script)
            .map_err(|e| CortexError::Internal(format!("Failed to write hook file: {}", e)))?;

        // Make executable (Unix only)
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&hook_path)?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&hook_path, perms)?;
        }

        // Save config
        self.save_hook_config(hook, &config)?;

        info!("Installed {} hook", hook);
        Ok(())
    }

    /// Uninstall a git hook.
    pub fn uninstall_hook(&self, hook: GitHook) -> Result<()> {
        let hook_path = self.hooks_dir.join(hook.filename());

        if !hook_path.exists() {
            return Ok(());
        }

        // Only remove if it's a Cortex hook
        if !self.is_cortex_hook(&hook_path)? {
            return Err(CortexError::Internal(format!(
                "Hook {} is not a Cortex hook - not removing",
                hook
            )));
        }

        fs::remove_file(&hook_path)
            .map_err(|e| CortexError::Internal(format!("Failed to remove hook: {}", e)))?;

        // Restore backup if exists
        let backup_path = hook_path.with_extension("backup");
        if backup_path.exists() {
            fs::rename(&backup_path, &hook_path)
                .map_err(|e| CortexError::Internal(format!("Failed to restore backup: {}", e)))?;
            info!("Restored backup {} hook", hook);
        }

        // Remove config
        self.remove_hook_config(hook)?;

        info!("Uninstalled {} hook", hook);
        Ok(())
    }

    /// Install all hooks.
    pub async fn install_all(&self, config: HookConfig) -> Result<()> {
        for hook in GitHook::all() {
            self.install_hook(hook, config.clone()).await?;
        }
        Ok(())
    }

    /// Uninstall all Cortex hooks.
    pub fn uninstall_all(&self) -> Result<()> {
        for hook in GitHook::all() {
            self.uninstall_hook(hook)?;
        }
        Ok(())
    }

    /// List installed hooks.
    pub fn list_installed(&self) -> Result<Vec<(GitHook, bool)>> {
        let mut hooks = Vec::new();

        for hook in GitHook::all() {
            let hook_path = self.hooks_dir.join(hook.filename());
            if hook_path.exists() {
                let is_cortex = self.is_cortex_hook(&hook_path)?;
                hooks.push((hook, is_cortex));
            }
        }

        Ok(hooks)
    }

    /// Get status of all hooks.
    pub fn status(&self) -> Result<Vec<HookStatus>> {
        let mut statuses = Vec::new();

        for hook in GitHook::all() {
            let hook_path = self.hooks_dir.join(hook.filename());
            let installed = hook_path.exists();
            let is_cortex = if installed {
                self.is_cortex_hook(&hook_path)?
            } else {
                false
            };
            let config = if is_cortex {
                self.load_hook_config(hook).ok()
            } else {
                None
            };

            statuses.push(HookStatus {
                hook,
                installed,
                is_cortex,
                config,
                path: hook_path,
            });
        }

        Ok(statuses)
    }

    /// Run a hook manually.
    pub async fn run_hook(&self, hook: GitHook, args: &[&str]) -> Result<HookExecutionResult> {
        let start = Instant::now();
        let config = self.load_hook_config(hook).unwrap_or_default();

        if !config.enabled {
            return Ok(HookExecutionResult::success(hook, 0).with_output("Hook disabled"));
        }

        let result = match hook {
            GitHook::PreCommit => self.run_pre_commit(&config).await,
            GitHook::PrepareCommitMsg => {
                let msg_file = args.first().map(|s| PathBuf::from(s));
                self.run_prepare_commit_msg(&config, msg_file.as_ref())
                    .await
            }
            GitHook::CommitMsg => {
                let msg_file = args.first().map(|s| PathBuf::from(s));
                self.run_commit_msg(&config, msg_file.as_ref()).await
            }
            GitHook::PostCommit => self.run_post_commit(&config).await,
            GitHook::PrePush => self.run_pre_push(&config).await,
            GitHook::PreRebase => self.run_pre_rebase(&config).await,
        };

        let duration_ms = start.elapsed().as_millis() as u64;

        match result {
            Ok(mut result) => {
                result.duration_ms = duration_ms;
                Ok(result)
            }
            Err(e) => Ok(HookExecutionResult::failure(
                hook,
                1,
                vec![HookIssue::new(
                    IssueCategory::CodeQuality,
                    IssueSeverity::Error,
                    e.to_string(),
                )],
                duration_ms,
            )),
        }
    }

    /// Check if a hook file is a Cortex hook.
    fn is_cortex_hook(&self, path: &Path) -> Result<bool> {
        let content = fs::read_to_string(path)
            .map_err(|e| CortexError::Internal(format!("Failed to read hook: {}", e)))?;
        Ok(content.contains(CORTEX_HOOK_MARKER))
    }

    /// Generate hook script content.
    fn generate_hook_script(&self, hook: GitHook) -> String {
        let template = if cfg!(windows) {
            HOOK_SCRIPT_TEMPLATE_WIN
        } else {
            HOOK_SCRIPT_TEMPLATE
        };

        template
            .replace(
                "# Cortex Git Hook",
                &format!("{}\n# Cortex Git Hook", CORTEX_HOOK_MARKER),
            )
            .replace("{hook_name}", hook.filename())
    }

    /// Save hook configuration.
    fn save_hook_config(&self, hook: GitHook, config: &HookConfig) -> Result<()> {
        let config_dir = self.repo_path.join(".cortex").join("hooks");
        fs::create_dir_all(&config_dir).map_err(|e| {
            CortexError::Internal(format!("Failed to create config directory: {}", e))
        })?;

        let config_path = config_dir.join(format!("{}.toml", hook.filename()));
        let toml = toml::to_string_pretty(config)
            .map_err(|e| CortexError::Internal(format!("Failed to serialize config: {}", e)))?;

        fs::write(&config_path, toml)
            .map_err(|e| CortexError::Internal(format!("Failed to write config: {}", e)))?;

        Ok(())
    }

    /// Load hook configuration.
    fn load_hook_config(&self, hook: GitHook) -> Result<HookConfig> {
        let config_path = self
            .repo_path
            .join(".cortex")
            .join("hooks")
            .join(format!("{}.toml", hook.filename()));

        if !config_path.exists() {
            return Ok(HookConfig::default());
        }

        let content = fs::read_to_string(&config_path)
            .map_err(|e| CortexError::Internal(format!("Failed to read config: {}", e)))?;

        toml::from_str(&content)
            .map_err(|e| CortexError::Internal(format!("Failed to parse config: {}", e)))
    }

    /// Remove hook configuration.
    fn remove_hook_config(&self, hook: GitHook) -> Result<()> {
        let config_path = self
            .repo_path
            .join(".cortex")
            .join("hooks")
            .join(format!("{}.toml", hook.filename()));

        if config_path.exists() {
            fs::remove_file(&config_path)
                .map_err(|e| CortexError::Internal(format!("Failed to remove config: {}", e)))?;
        }

        Ok(())
    }

    // ========================================================================
    // Hook Implementations
    // ========================================================================

    /// Run pre-commit hook.
    async fn run_pre_commit(&self, config: &HookConfig) -> Result<HookExecutionResult> {
        let mut issues = Vec::new();
        let mut warnings = Vec::new();

        // Get staged changes
        let diff = GitDiff::staged(&self.repo_path)?;

        if diff.files.is_empty() {
            return Ok(HookExecutionResult::success(GitHook::PreCommit, 0)
                .with_output("No staged changes"));
        }

        // Check for secrets
        if config.check_secrets {
            let secret_issues = self.scan_secrets(&diff).await?;
            issues.extend(secret_issues);
        }

        // Check for TODOs
        if config.check_todos {
            let todo_issues = self.scan_todos(&diff).await?;
            for issue in todo_issues {
                if issue.severity == IssueSeverity::Warning {
                    warnings.push(issue.message.clone());
                }
            }
        }

        // Check custom patterns
        for pattern in &config.custom_patterns {
            let pattern_issues = self.scan_pattern(&diff, pattern).await?;
            issues.extend(pattern_issues);
        }

        // Determine pass/fail
        let has_blocking = issues.iter().any(|i| i.severity == IssueSeverity::Error);

        if has_blocking && config.block_on_issues {
            Ok(HookExecutionResult::failure(
                GitHook::PreCommit,
                1,
                issues,
                0,
            ))
        } else {
            let mut result = HookExecutionResult::success(GitHook::PreCommit, 0);
            result.issues = issues;
            result.warnings = warnings;
            Ok(result)
        }
    }

    /// Run prepare-commit-msg hook.
    async fn run_prepare_commit_msg(
        &self,
        config: &HookConfig,
        msg_file: Option<&PathBuf>,
    ) -> Result<HookExecutionResult> {
        // If AI review enabled, generate commit message
        if config.ai_review {
            let _diff = GitDiff::staged(&self.repo_path)?;
            let diff_content = GitDiff::content(&self.repo_path, true)?;

            // Generate commit message using AI
            let message = self.generate_commit_message(&diff_content, config).await?;

            // Write to message file if provided
            if let Some(file) = msg_file {
                fs::write(file, &message).map_err(|e| {
                    CortexError::Internal(format!("Failed to write commit message: {}", e))
                })?;
            }

            Ok(HookExecutionResult::success(GitHook::PrepareCommitMsg, 0)
                .with_generated_message(&message))
        } else {
            Ok(HookExecutionResult::success(GitHook::PrepareCommitMsg, 0))
        }
    }

    /// Run commit-msg hook.
    async fn run_commit_msg(
        &self,
        config: &HookConfig,
        msg_file: Option<&PathBuf>,
    ) -> Result<HookExecutionResult> {
        let mut issues = Vec::new();

        let message = if let Some(file) = msg_file {
            fs::read_to_string(file).map_err(|e| {
                CortexError::Internal(format!("Failed to read commit message: {}", e))
            })?
        } else {
            return Ok(HookExecutionResult::success(GitHook::CommitMsg, 0));
        };

        // Validate message length
        if message.len() < config.min_message_length {
            issues.push(HookIssue::new(
                IssueCategory::CommitMessage,
                IssueSeverity::Error,
                format!(
                    "Commit message too short ({} chars, min {})",
                    message.len(),
                    config.min_message_length
                ),
            ));
        }

        // Validate subject line length
        if let Some(subject) = message.lines().next() {
            if subject.len() > config.max_subject_length {
                issues.push(HookIssue::new(
                    IssueCategory::CommitMessage,
                    IssueSeverity::Warning,
                    format!(
                        "Subject line too long ({} chars, max {})",
                        subject.len(),
                        config.max_subject_length
                    ),
                ));
            }
        }

        // Validate conventional commits format
        if config.conventional_commits {
            if let Some(issue) = self.validate_conventional_commit(&message) {
                issues.push(issue);
            }
        }

        // Check required sections
        for section in &config.required_sections {
            if !message.contains(section) {
                issues.push(HookIssue::new(
                    IssueCategory::CommitMessage,
                    IssueSeverity::Warning,
                    format!("Missing required section: {}", section),
                ));
            }
        }

        let has_blocking = issues.iter().any(|i| i.severity == IssueSeverity::Error);

        if has_blocking && config.block_on_issues {
            Ok(HookExecutionResult::failure(
                GitHook::CommitMsg,
                1,
                issues,
                0,
            ))
        } else {
            let mut result = HookExecutionResult::success(GitHook::CommitMsg, 0);
            result.issues = issues;
            Ok(result)
        }
    }

    /// Run post-commit hook.
    async fn run_post_commit(&self, _config: &HookConfig) -> Result<HookExecutionResult> {
        // Post-commit is informational only
        Ok(HookExecutionResult::success(GitHook::PostCommit, 0))
    }

    /// Run pre-push hook.
    async fn run_pre_push(&self, config: &HookConfig) -> Result<HookExecutionResult> {
        let mut issues = Vec::new();

        // Get commits being pushed
        // This is a simplified implementation - real version would parse refs
        let diff = GitDiff::unstaged(&self.repo_path)?;

        // Full secrets scan
        if config.check_secrets {
            let secret_issues = self.scan_secrets(&diff).await?;
            issues.extend(secret_issues);
        }

        let has_blocking = issues.iter().any(|i| i.severity == IssueSeverity::Error);

        if has_blocking && config.block_on_issues {
            Ok(HookExecutionResult::failure(GitHook::PrePush, 1, issues, 0))
        } else {
            let mut result = HookExecutionResult::success(GitHook::PrePush, 0);
            result.issues = issues;
            Ok(result)
        }
    }

    /// Run pre-rebase hook.
    async fn run_pre_rebase(&self, _config: &HookConfig) -> Result<HookExecutionResult> {
        // Pre-rebase is typically a warning hook
        Ok(HookExecutionResult::success(GitHook::PreRebase, 0))
    }

    // ========================================================================
    // Scanning Functions
    // ========================================================================

    /// Scan for secrets in staged changes.
    async fn scan_secrets(&self, diff: &GitDiff) -> Result<Vec<HookIssue>> {
        let mut issues = Vec::new();

        let secret_patterns: Vec<(&str, &str)> = vec![
            ("AWS Access Key", r"AKIA[0-9A-Z]{16}"),
            (
                "AWS Secret Key",
                r#"(?i)aws(.{0,20})?['"][0-9a-zA-Z/+]{40}['"]"#,
            ),
            ("GitHub Token", r"ghp_[0-9a-zA-Z]{36}"),
            ("GitLab Token", r"glpat-[0-9a-zA-Z_-]{20}"),
            (
                "Generic API Key",
                r#"(?i)(api[_-]?key|apikey)['"]?\s*[:=]\s*['"][0-9a-zA-Z]{20,}['"]"#,
            ),
            (
                "Private Key",
                r"-----BEGIN (RSA |DSA |EC )?PRIVATE KEY-----",
            ),
            (
                "Password Assignment",
                r#"(?i)(password|passwd|pwd)['"]?\s*[:=]\s*['"][^'"]{8,}['"]"#,
            ),
        ];

        for file in &diff.files {
            // Skip binary files and common non-code files
            if should_ignore_path(&file.path) {
                continue;
            }

            // Read file content
            let file_path = self.repo_path.join(&file.path);
            if !file_path.exists() {
                continue;
            }

            let content = match fs::read_to_string(&file_path) {
                Ok(c) => c,
                Err(_) => continue, // Skip binary files
            };

            for (name, pattern) in &secret_patterns {
                if let Ok(re) = Regex::new(pattern) {
                    for (line_num, line) in content.lines().enumerate() {
                        if re.is_match(line) {
                            issues.push(HookIssue::secret(&file.path, line_num + 1, name));
                        }
                    }
                }
            }
        }

        Ok(issues)
    }

    /// Scan for TODO/FIXME comments.
    async fn scan_todos(&self, diff: &GitDiff) -> Result<Vec<HookIssue>> {
        let mut issues = Vec::new();
        let todo_pattern = Regex::new(r"(?i)\b(TODO|FIXME|XXX|HACK)\b").unwrap();

        for file in &diff.files {
            if should_ignore_path(&file.path) {
                continue;
            }

            let file_path = self.repo_path.join(&file.path);
            if !file_path.exists() {
                continue;
            }

            let content = match fs::read_to_string(&file_path) {
                Ok(c) => c,
                Err(_) => continue,
            };

            for (line_num, line) in content.lines().enumerate() {
                if let Some(_m) = todo_pattern.find(line) {
                    issues.push(HookIssue::todo(&file.path, line_num + 1, line.trim()));
                }
            }
        }

        Ok(issues)
    }

    /// Scan for custom pattern matches.
    async fn scan_pattern(&self, diff: &GitDiff, pattern: &PatternCheck) -> Result<Vec<HookIssue>> {
        let mut issues = Vec::new();
        let re = Regex::new(&pattern.pattern).map_err(|e| {
            CortexError::Internal(format!("Invalid pattern '{}': {}", pattern.pattern, e))
        })?;

        for file in &diff.files {
            // Check file pattern filter
            if !pattern.file_patterns.is_empty() {
                let matches_filter = pattern.file_patterns.iter().any(|p| {
                    glob::Pattern::new(p)
                        .map(|pat| pat.matches(&file.path.to_string_lossy()))
                        .unwrap_or(false)
                });
                if !matches_filter {
                    continue;
                }
            }

            let file_path = self.repo_path.join(&file.path);
            if !file_path.exists() {
                continue;
            }

            let content = match fs::read_to_string(&file_path) {
                Ok(c) => c,
                Err(_) => continue,
            };

            for (line_num, line) in content.lines().enumerate() {
                if re.is_match(line) {
                    let severity = if pattern.blocking {
                        IssueSeverity::Error
                    } else {
                        IssueSeverity::Warning
                    };

                    issues.push(
                        HookIssue::new(IssueCategory::CustomPattern, severity, &pattern.message)
                            .with_file(&file.path)
                            .with_line(line_num + 1),
                    );
                }
            }
        }

        Ok(issues)
    }

    /// Validate conventional commit format.
    fn validate_conventional_commit(&self, message: &str) -> Option<HookIssue> {
        let first_line = message.lines().next()?;

        // Conventional commit format: type(scope): description
        let conventional_re = Regex::new(
            r"^(feat|fix|docs|style|refactor|perf|test|build|ci|chore|revert)(\([a-z0-9-]+\))?: .+",
        )
        .unwrap();

        if !conventional_re.is_match(first_line) {
            Some(
                HookIssue::new(
                    IssueCategory::CommitMessage,
                    IssueSeverity::Error,
                    "Commit message doesn't follow conventional commits format",
                )
                .with_suggestion(
                    "Use format: type(scope): description\n\
                 Types: feat, fix, docs, style, refactor, perf, test, build, ci, chore, revert",
                ),
            )
        } else {
            None
        }
    }

    /// Generate commit message using AI.
    async fn generate_commit_message(&self, diff: &str, _config: &HookConfig) -> Result<String> {
        // This is a placeholder - actual implementation would call the AI
        // using the configured model

        // Extract likely type from changes
        let commit_type = if diff.contains("test") || diff.contains("spec") {
            "test"
        } else if diff.contains("README") || diff.contains(".md") {
            "docs"
        } else if diff.contains("fix") || diff.contains("bug") {
            "fix"
        } else {
            "feat"
        };

        Ok(format!(
            "{}(scope): describe your changes here\n\n\
             # Changes detected in this commit:\n\
             # - {} files changed\n\n\
             # Please edit this message to describe your changes.",
            commit_type,
            diff.lines()
                .filter(|l| l.starts_with("+++") || l.starts_with("---"))
                .count()
                / 2
        ))
    }
}

// ============================================================================
// Hook Runner Trait
// ============================================================================

/// Trait for custom hook implementations.
#[async_trait]
pub trait GitHookRunner: Send + Sync {
    /// Run the hook with given arguments.
    async fn run(&self, args: &[&str], config: &HookConfig) -> Result<HookExecutionResult>;
}

/// Pre-commit hook trait.
#[async_trait]
pub trait PreCommitHook: Send + Sync {
    /// Run pre-commit checks.
    async fn check(&self, diff: &GitDiff, config: &HookConfig) -> Result<Vec<HookIssue>>;
}

/// Prepare-commit-msg hook trait.
#[async_trait]
pub trait PrepareCommitMsgHook: Send + Sync {
    /// Generate or modify commit message.
    async fn prepare(&self, diff: &GitDiff, config: &HookConfig) -> Result<String>;
}

/// Commit-msg hook trait.
#[async_trait]
pub trait CommitMsgHook: Send + Sync {
    /// Validate commit message.
    async fn validate(&self, message: &str, config: &HookConfig) -> Result<Vec<HookIssue>>;
}

/// Pre-push hook trait.
#[async_trait]
pub trait PrePushHook: Send + Sync {
    /// Run pre-push checks.
    async fn check(&self, remote: &str, config: &HookConfig) -> Result<Vec<HookIssue>>;
}

// ============================================================================
// Utility Functions
// ============================================================================

/// Check if a path should be ignored for scanning.
pub fn should_ignore_path(path: &Path) -> bool {
    let path_str = path.to_string_lossy();

    // Ignore patterns
    let ignore_patterns = [
        ".git",
        "node_modules",
        "target",
        "dist",
        "build",
        ".next",
        "__pycache__",
        ".pyc",
        ".class",
        ".lock",
        "package-lock.json",
        "yarn.lock",
        "Cargo.lock",
        ".min.js",
        ".min.css",
        ".map",
        ".svg",
        ".png",
        ".jpg",
        ".jpeg",
        ".gif",
        ".ico",
        ".woff",
        ".woff2",
        ".ttf",
        ".eot",
    ];

    ignore_patterns.iter().any(|p| path_str.contains(p))
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hook_filename() {
        assert_eq!(GitHook::PreCommit.filename(), "pre-commit");
        assert_eq!(GitHook::PrepareCommitMsg.filename(), "prepare-commit-msg");
        assert_eq!(GitHook::CommitMsg.filename(), "commit-msg");
    }

    #[test]
    fn test_hook_from_str() {
        assert_eq!(GitHook::from_str("pre-commit"), Some(GitHook::PreCommit));
        assert_eq!(GitHook::from_str("pre_commit"), Some(GitHook::PreCommit));
        assert_eq!(GitHook::from_str("PRE-COMMIT"), Some(GitHook::PreCommit));
        assert_eq!(GitHook::from_str("invalid"), None);
    }

    #[test]
    fn test_hook_config_builder() {
        let config = HookConfig::default()
            .with_ai_review(true)
            .with_secrets_check(true)
            .with_blocking(true)
            .with_conventional_commits(true);

        assert!(config.ai_review);
        assert!(config.check_secrets);
        assert!(config.block_on_issues);
        assert!(config.conventional_commits);
    }

    #[test]
    fn test_issue_severity() {
        let issue = HookIssue::new(IssueCategory::Security, IssueSeverity::Error, "Test issue");

        assert_eq!(issue.category, IssueCategory::Security);
        assert_eq!(issue.severity, IssueSeverity::Error);
    }

    #[test]
    fn test_hook_result() {
        let result = HookExecutionResult::success(GitHook::PreCommit, 100)
            .with_output("Success")
            .with_warning("Minor issue");

        assert!(result.passed);
        assert_eq!(result.exit_code, 0);
        assert_eq!(result.warnings.len(), 1);
    }

    #[test]
    fn test_should_ignore_path() {
        assert!(should_ignore_path(Path::new(
            "node_modules/package/index.js"
        )));
        assert!(should_ignore_path(Path::new("target/debug/binary")));
        assert!(should_ignore_path(Path::new("image.png")));
        assert!(!should_ignore_path(Path::new("src/main.rs")));
    }

    #[test]
    fn test_pattern_check() {
        let pattern = PatternCheck::new("console.log", r"console\.log", "Remove debug logging")
            .with_blocking(true)
            .with_file_patterns(vec!["*.js".to_string(), "*.ts".to_string()]);

        assert!(pattern.blocking);
        assert_eq!(pattern.file_patterns.len(), 2);
    }
}
