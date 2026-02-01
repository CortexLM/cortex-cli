//! Shell/Interactive/REPL command for Cortex CLI.
//!
//! Provides an explicit interactive mode entry point:
//! - Start interactive TUI mode
//! - Pass through to main TUI functionality
//! - Serve as an alias for running without a subcommand

use anyhow::{Result, bail};
use clap::Parser;
use std::path::PathBuf;

/// Shell/Interactive CLI command.
///
/// This command provides an explicit way to enter interactive mode.
/// It is equivalent to running `cortex` without any subcommand.
#[derive(Debug, Parser)]
pub struct ShellCli {
    /// Model to use (e.g., claude-sonnet-4-20250514, gpt-4o)
    #[arg(short, long)]
    pub model: Option<String>,

    /// Working directory override
    #[arg(long = "cwd", short = 'C')]
    pub cwd: Option<PathBuf>,

    /// Configuration profile from config.toml
    #[arg(long = "profile", short = 'p')]
    pub config_profile: Option<String>,

    /// Enable web search capability
    #[arg(long = "search")]
    pub web_search: bool,

    /// Initial prompt to start the session with
    #[arg(trailing_var_arg = true)]
    pub prompt: Vec<String>,
}

impl ShellCli {
    /// Run the shell command.
    pub async fn run(self) -> Result<()> {
        use std::io::IsTerminal;

        // Check if stdin/stdout are TTYs
        if !std::io::stdin().is_terminal() {
            bail!(
                "Interactive shell requires a terminal (stdin is not a TTY).\n\
                 For piped input, use 'cortex run' or 'cortex exec' instead."
            );
        }

        if !std::io::stdout().is_terminal() {
            bail!(
                "Interactive shell requires a terminal (stdout is not a TTY).\n\
                 For non-interactive output, use 'cortex run' or 'cortex exec' instead."
            );
        }

        // Build config
        let mut config = cortex_engine::Config::default();

        // Apply model override
        if let Some(ref model) = self.model {
            use cortex_common::resolve_model_alias;
            if model.trim().is_empty() {
                bail!("Model name cannot be empty.");
            }
            config.model = resolve_model_alias(model).to_string();
        }

        // Apply working directory override
        if let Some(ref cwd) = self.cwd {
            let cwd_path = if cwd.is_absolute() {
                cwd.clone()
            } else {
                std::env::current_dir()?.join(cwd)
            };
            std::env::set_current_dir(&cwd_path)?;
            config.cwd = cwd_path;
        }

        // Get initial prompt if provided
        let initial_prompt = if !self.prompt.is_empty() {
            Some(self.prompt.join(" "))
        } else {
            None
        };

        // Initialize custom command registry
        let project_root = std::env::current_dir().ok();
        let _custom_registry = cortex_engine::init_custom_command_registry(
            &config.cortex_home,
            project_root.as_deref(),
        );

        // Scan custom commands
        if let Err(e) = _custom_registry.scan().await {
            tracing::warn!("Failed to scan custom commands: {}", e);
        }

        // Run TUI
        #[cfg(feature = "cortex-tui")]
        {
            cortex_tui::run(config, initial_prompt).await?;
        }

        #[cfg(not(feature = "cortex-tui"))]
        {
            bail!("Interactive mode requires the cortex-tui feature to be enabled.");
        }

        Ok(())
    }
}
