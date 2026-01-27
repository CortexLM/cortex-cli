//! Cortex CLI library module.
//!
//! This module provides shared CLI functionality including:
//! - ACP server for IDE integration
//! - Agent management commands
//! - Completion setup (first-run prompt for shell completions)
//! - Debug sandbox commands
//! - Exec command (complete headless execution mode)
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
//! - Terminal cleanup for graceful shutdown

use std::sync::atomic::{AtomicBool, Ordering};

static CLEANUP_REGISTERED: AtomicBool = AtomicBool::new(false);
static PANIC_HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);

/// Install a panic hook that suggests RUST_BACKTRACE for debugging.
///
/// This helps users provide useful bug reports by suggesting how to
/// get a full stack trace. The hook is only installed once.
pub fn install_panic_hook() {
    // Only install once
    if PANIC_HOOK_INSTALLED.swap(true, Ordering::SeqCst) {
        return;
    }

    let original_hook = std::panic::take_hook();

    std::panic::set_hook(Box::new(move |panic_info| {
        // Restore terminal state first
        restore_terminal();

        // Call original hook (prints the panic message)
        original_hook(panic_info);

        // Print helpful debugging information if RUST_BACKTRACE is not set
        if std::env::var("RUST_BACKTRACE").is_err() {
            eprintln!();
            eprintln!("\x1b[1;33mTip:\x1b[0m For a full backtrace, run with RUST_BACKTRACE=1");
            eprintln!("     For bug reports, please include the full output.");
        }
    }));
}

/// Install a Ctrl+C handler that restores the terminal before exiting.
/// This ensures the cursor is visible and terminal state is restored
/// even when interrupting a spinner or loading animation.
pub fn install_cleanup_handler() {
    // Only install once
    if CLEANUP_REGISTERED.swap(true, Ordering::SeqCst) {
        return;
    }

    let _ = ctrlc::set_handler(move || {
        // Restore terminal state
        restore_terminal();

        // Exit with standard interrupt code
        std::process::exit(130);
    });
}

/// Restore terminal state (cursor visibility, etc.).
/// Called on Ctrl+C or panic to ensure clean terminal state.
pub fn restore_terminal() {
    // Show cursor (in case it was hidden by a spinner)
    eprint!("\x1b[?25h");
    // Reset colors/styles
    eprint!("\x1b[0m");
    // Move to new line (in case we were mid-line)
    eprintln!();
    // Flush stderr
    let _ = std::io::Write::flush(&mut std::io::stderr());
}

pub mod acp_cmd;
pub mod agent_cmd;
pub mod completion_setup;
pub mod debug_cmd;
pub mod debug_sandbox;
pub mod exec_cmd;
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

/// Seatbelt sandbox command (macOS).
#[derive(Debug, Parser)]
pub struct SeatbeltCommand {
    /// Convenience alias for low-friction sandboxed automatic execution.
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
    /// Convenience alias for low-friction sandboxed automatic execution.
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
    /// Convenience alias for low-friction sandboxed automatic execution.
    #[arg(long = "full-auto", default_value_t = false)]
    pub full_auto: bool,

    #[clap(skip)]
    pub config_overrides: CliConfigOverrides,

    /// Full command args to run under Windows restricted token sandbox.
    #[arg(trailing_var_arg = true)]
    pub command: Vec<String>,
}
