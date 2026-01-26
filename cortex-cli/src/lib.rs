//! Cortex CLI library module.
//!
//! This module provides shared CLI functionality including:
//! - ACP server for IDE integration
//! - Agent management commands
//! - Debug sandbox commands
//! - GitHub integration commands
//! - Login management
//! - MCP commands
//! - Models listing
//! - PR checkout commands
//! - Run command (non-interactive execution)
//! - Session export/import
//! - Upgrade management
//! - Usage statistics
//! - WSL path handling

pub mod acp_cmd;
pub mod agent_cmd;
pub mod debug_cmd;
pub mod debug_sandbox;
pub mod export_cmd;
pub mod github_cmd;
pub mod import_cmd;
pub mod login;
pub mod mcp_cmd;
pub mod models_cmd;
pub mod pr_cmd;
pub mod run_cmd;
pub mod scrape_cmd;
pub mod stats_cmd;
pub mod uninstall_cmd;
pub mod upgrade_cmd;

#[cfg(not(windows))]
pub mod wsl_paths;

use clap::Parser;
use cortex_common::CliConfigOverrides;

/// Parse a port number with a user-friendly error message.
///
/// Returns an error message like "Port must be between 0 and 65535, got 99999"
/// instead of the default Rust range syntax "99999 is not in 0..=65535".
pub fn parse_port(s: &str) -> Result<u16, String> {
    let port: u64 = s
        .parse()
        .map_err(|_| format!("'{}' is not a valid port number", s))?;

    if port > 65535 {
        return Err(format!("Port must be between 0 and 65535, got {}", port));
    }

    Ok(port as u16)
}

/// Seatbelt sandbox command (macOS).
#[derive(Debug, Parser)]
pub struct SeatbeltCommand {
    /// Enable workspace-write sandbox mode instead of read-only mode.
    #[arg(long = "full-auto", default_value_t = false)]
    pub full_auto: bool,

    /// While the command runs, capture macOS sandbox denials.
    #[arg(long = "log-denials", default_value_t = false)]
    pub log_denials: bool,

    #[clap(skip)]
    pub config_overrides: CliConfigOverrides,

    /// Full command args to run under seatbelt.
    #[arg(trailing_var_arg = true)]
    pub command: Vec<String>,
}

/// Landlock sandbox command (Linux).
#[derive(Debug, Parser)]
pub struct LandlockCommand {
    /// Enable workspace-write sandbox mode instead of read-only mode.
    #[arg(long = "full-auto", default_value_t = false)]
    pub full_auto: bool,

    #[clap(skip)]
    pub config_overrides: CliConfigOverrides,

    /// Full command args to run under landlock.
    #[arg(trailing_var_arg = true)]
    pub command: Vec<String>,
}

/// Windows sandbox command.
#[derive(Debug, Parser)]
pub struct WindowsCommand {
    /// Enable workspace-write sandbox mode instead of read-only mode.
    #[arg(long = "full-auto", default_value_t = false)]
    pub full_auto: bool,

    #[clap(skip)]
    pub config_overrides: CliConfigOverrides,

    /// Full command args to run under Windows restricted token sandbox.
    #[arg(trailing_var_arg = true)]
    pub command: Vec<String>,
}
