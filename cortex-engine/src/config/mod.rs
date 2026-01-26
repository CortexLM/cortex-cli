//! Configuration management for Cortex.
//!
//! This module provides configuration loading with support for:
//! - Global configuration from `~/.cortex/config.toml`
//! - Per-project configuration from `.cortex/config.toml` or `Cortex.toml`
//! - Configuration merging (global → project → CLI args)
//! - Environment variable overrides (`cortex_CONFIG`, `cortex_CONFIG_DIR`)

mod config_discovery;
mod loader;
mod project_config;
mod types;

pub use config_discovery::{
    cache_size as config_cache_size, clear_cache as clear_config_cache, find_project_root, find_up,
    git_root, is_in_git_repo,
};
pub use loader::{
    CONFIG_FILE_JSON, CONFIG_FILE_JSONC, CORTEX_CONFIG_DIR_ENV, CORTEX_CONFIG_ENV, ConfigFormat,
    find_cortex_home, get_config_path, load_config, load_merged_config, load_merged_config_sync,
    parse_config_content, strip_json_comments,
};
pub use project_config::{
    PROJECT_CONFIG_NAMES, find_project_config, get_project_config_dir, get_project_config_path,
    load_project_config, merge_configs,
};
pub use types::*;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use cortex_protocol::{AskForApproval, SandboxPolicy};

use crate::retry::{BackoffStrategy, RetryConfig};

/// Main configuration struct.
#[derive(Debug, Clone)]
pub struct Config {
    /// Model to use.
    pub model: String,
    /// Model provider ID.
    pub model_provider_id: String,
    /// Provider configuration.
    pub model_provider: ModelProviderInfo,
    /// Context window size.
    pub model_context_window: Option<i64>,
    /// Auto-compact token limit.
    pub model_auto_compact_token_limit: Option<i64>,
    /// Approval policy.
    pub approval_policy: AskForApproval,
    /// Sandbox policy.
    pub sandbox_policy: SandboxPolicy,
    /// Working directory.
    pub cwd: PathBuf,
    /// Cortex home directory.
    pub cortex_home: PathBuf,
    /// MCP server configurations.
    pub mcp_servers: HashMap<String, McpServerConfig>,
    /// User instructions from AGENTS.md.
    pub user_instructions: Option<String>,
    /// History settings.
    pub history: HistoryConfig,
    /// Feature flags.
    pub features: Features,
    /// Reasoning effort.
    pub reasoning_effort: Option<ReasoningEffort>,
    /// Reasoning summary mode.
    pub reasoning_summary: ReasoningSummary,
    /// Hide agent reasoning in output.
    pub hide_agent_reasoning: bool,
    /// Show raw reasoning content.
    pub show_raw_agent_reasoning: bool,
    /// Check for updates on startup.
    pub check_for_update_on_startup: bool,
    /// Disable paste burst detection.
    pub disable_paste_burst: bool,
    /// Enable animations.
    pub animations: bool,
    /// Current agent profile.
    pub current_agent: Option<String>,
    /// Granular permission configuration.
    pub permission: PermissionConfig,
    /// Small model for lightweight tasks (title generation, summaries).
    /// Format: "provider/model" (e.g., "openai/gpt-4o-mini").
    pub small_model: Option<String>,
    /// API retry configuration for handling transient failures.
    pub retry_config: RetryConfig,
}

impl Default for Config {
    fn default() -> Self {
        let cortex_home = find_cortex_home().unwrap_or_else(|_| PathBuf::from(".cortex"));
        Self {
            model: "anthropic/claude-opus-4.5".to_string(),
            model_provider_id: "openrouter".to_string(),
            model_provider: ModelProviderInfo::default(),
            model_context_window: Some(128_000),
            model_auto_compact_token_limit: None,
            approval_policy: AskForApproval::default(),
            sandbox_policy: SandboxPolicy::default(),
            cwd: std::env::current_dir().unwrap_or_default(),
            cortex_home,
            mcp_servers: HashMap::new(),
            user_instructions: None,
            history: HistoryConfig::default(),
            features: Features::default(),
            reasoning_effort: None,
            reasoning_summary: ReasoningSummary::default(),
            hide_agent_reasoning: false,
            show_raw_agent_reasoning: false,
            check_for_update_on_startup: true,
            disable_paste_burst: false,
            animations: true,
            current_agent: None,
            permission: PermissionConfig::default(),
            small_model: None, // Auto-detected based on available providers
            retry_config: RetryConfig::default(),
        }
    }
}

impl Config {
    /// Load configuration with optional overrides.
    ///
    /// This method:
    /// 1. Loads global config from `~/.cortex/config.toml` (or `cortex_CONFIG_DIR`)
    /// 2. Discovers project config (`.cortex/config.toml` or `Cortex.toml`)
    /// 3. Merges them (global → project → CLI overrides)
    ///
    /// Environment variables:
    /// - `cortex_CONFIG`: Path to a specific config file
    /// - `cortex_CONFIG_DIR`: Directory containing config.toml
    /// - `cortex_HOME`: Alias for `cortex_CONFIG_DIR`
    pub async fn load(overrides: ConfigOverrides) -> std::io::Result<Self> {
        let cortex_home = find_cortex_home()?;

        // Get the working directory from overrides or current dir
        let cwd = overrides
            .cwd
            .clone()
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default();

        // Load merged config (global + project)
        let (toml, _project_config_path) = load_merged_config(&cortex_home, &cwd).await?;

        Ok(Self::from_toml(toml, overrides, cortex_home))
    }

    /// Load configuration synchronously with optional overrides.
    pub fn load_sync(overrides: ConfigOverrides) -> std::io::Result<Self> {
        let cortex_home = find_cortex_home()?;

        // Get the working directory from overrides or current dir
        let cwd = overrides
            .cwd
            .clone()
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default();

        // Load merged config (global + project)
        let (toml, _project_config_path) = load_merged_config_sync(&cortex_home, &cwd)?;

        Ok(Self::from_toml(toml, overrides, cortex_home))
    }

    /// Create config from TOML and overrides.
    pub fn from_toml(toml: ConfigToml, overrides: ConfigOverrides, cortex_home: PathBuf) -> Self {
        // Extract retry-related overrides before consuming overrides
        let max_retries_override = overrides.max_retries;
        let retry_initial_delay_ms_override = overrides.retry_initial_delay_ms;

        let cwd = overrides
            .cwd
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default();

        let model = overrides
            .model
            .or(toml.model)
            .unwrap_or_else(|| "anthropic/claude-opus-4.5".to_string());

        let model_provider_id = overrides
            .model_provider
            .or(toml.model_provider)
            .unwrap_or_else(|| "openrouter".to_string());

        let approval_policy = overrides
            .approval_policy
            .or(toml.approval_policy)
            .unwrap_or_default();

        let sandbox_policy = toml
            .sandbox_mode
            .map(|mode| match mode {
                SandboxMode::DangerFullAccess => SandboxPolicy::DangerFullAccess,
                SandboxMode::ReadOnly => SandboxPolicy::ReadOnly,
                SandboxMode::WorkspaceWrite => {
                    if let Some(cfg) = &toml.sandbox_workspace_write {
                        SandboxPolicy::WorkspaceWrite {
                            writable_roots: cfg.writable_roots.clone(),
                            network_access: cfg.network_access,
                            exclude_tmpdir_env_var: cfg.exclude_tmpdir_env_var,
                            exclude_slash_tmp: cfg.exclude_slash_tmp,
                        }
                    } else {
                        SandboxPolicy::default()
                    }
                }
            })
            .unwrap_or_default();

        // Build retry configuration from TOML and extracted CLI overrides
        let retry_config = Self::build_retry_config(
            &toml.retry,
            max_retries_override,
            retry_initial_delay_ms_override,
        );

        Self {
            model,
            model_provider_id,
            model_provider: ModelProviderInfo::default(),
            model_context_window: toml.model_context_window,
            model_auto_compact_token_limit: toml.model_auto_compact_token_limit,
            approval_policy,
            sandbox_policy,
            cwd,
            cortex_home,
            mcp_servers: toml.mcp_servers,
            user_instructions: toml.instructions,
            history: toml.history.unwrap_or_default(),
            features: Features::default(),
            reasoning_effort: toml.model_reasoning_effort,
            reasoning_summary: toml.model_reasoning_summary.unwrap_or_default(),
            hide_agent_reasoning: toml.hide_agent_reasoning.unwrap_or(false),
            show_raw_agent_reasoning: toml.show_raw_agent_reasoning.unwrap_or(false),
            check_for_update_on_startup: toml.check_for_update_on_startup.unwrap_or(true),
            disable_paste_burst: toml.disable_paste_burst.unwrap_or(false),
            animations: toml.tui.map(|t| t.animations).unwrap_or(true),
            current_agent: toml.current_agent,
            permission: toml.permission,
            small_model: toml.small_model,
            retry_config,
        }
    }

    /// Build retry configuration from TOML and CLI overrides.
    fn build_retry_config(
        toml_retry: &Option<RetryTomlConfig>,
        max_retries_override: Option<u32>,
        retry_initial_delay_ms_override: Option<u64>,
    ) -> RetryConfig {
        let mut config = RetryConfig::default();

        // Apply TOML configuration first
        if let Some(retry) = toml_retry {
            if let Some(max_retries) = retry.max_retries {
                config.max_attempts = max_retries;
            }
            if let Some(initial_delay_ms) = retry.initial_delay_ms {
                config.initial_delay = Duration::from_millis(initial_delay_ms);
            }
            if let Some(max_delay_ms) = retry.max_delay_ms {
                config.max_delay = Duration::from_millis(max_delay_ms);
            }
            if let Some(ref strategy) = retry.backoff_strategy {
                config.strategy = match strategy.to_lowercase().as_str() {
                    "fixed" => BackoffStrategy::Fixed,
                    "linear" => BackoffStrategy::Linear { increment: 1.0 },
                    "exponential" => BackoffStrategy::ExponentialBackoff { multiplier: 2.0 },
                    _ => BackoffStrategy::ExponentialBackoff { multiplier: 2.0 },
                };
            }
        }

        // CLI overrides take precedence
        if let Some(max_retries) = max_retries_override {
            config.max_attempts = max_retries;
        }
        if let Some(initial_delay_ms) = retry_initial_delay_ms_override {
            config.initial_delay = Duration::from_millis(initial_delay_ms);
        }

        config
    }
}

/// Configuration overrides from CLI.
#[derive(Debug, Clone, Default)]
pub struct ConfigOverrides {
    pub model: Option<String>,
    pub model_provider: Option<String>,
    pub cwd: Option<PathBuf>,
    pub approval_policy: Option<AskForApproval>,
    pub sandbox_mode: Option<SandboxMode>,
    pub additional_writable_roots: Vec<PathBuf>,
    /// Maximum number of retry attempts for API calls.
    pub max_retries: Option<u32>,
    /// Initial delay between retries in milliseconds.
    pub retry_initial_delay_ms: Option<u64>,
}
