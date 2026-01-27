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
//! - SIGTERM handling for graceful process termination

use std::sync::atomic::{AtomicBool, Ordering};

static CLEANUP_REGISTERED: AtomicBool = AtomicBool::new(false);

/// Install a Ctrl+C handler that restores the terminal before exiting.
/// This ensures the cursor is visible and terminal state is restored
/// even when interrupting a spinner or loading animation.
///
/// Also handles SIGTERM on Unix systems for graceful container shutdown.
pub fn install_cleanup_handler() {
    // Only install once
    if CLEANUP_REGISTERED.swap(true, Ordering::SeqCst) {
        return;
    }

    // Install Ctrl+C (SIGINT) handler
    let _ = ctrlc::set_handler(move || {
        // Perform cleanup
        perform_cleanup();

        // Restore terminal state
        restore_terminal();

        // Exit with standard interrupt code
        std::process::exit(130);
    });

    // Install SIGTERM handler on Unix systems for graceful container shutdown
    #[cfg(unix)]
    {
        use std::sync::Once;
        static SIGTERM_HANDLER: Once = Once::new();
        SIGTERM_HANDLER.call_once(|| {
            // Use a simple approach: spawn a thread that waits for SIGTERM
            std::thread::spawn(|| {
                // Create a signal iterator for SIGTERM
                let mut signals =
                    signal_hook::iterator::Signals::new([signal_hook::consts::SIGTERM])
                        .expect("Failed to create signal handler");

                for sig in signals.forever() {
                    if sig == signal_hook::consts::SIGTERM {
                        // Perform cleanup
                        perform_cleanup();

                        // Restore terminal state
                        restore_terminal();

                        // Exit with SIGTERM code (128 + 15 = 143)
                        std::process::exit(143);
                    }
                }
            });
        });
    }
}

/// Perform cleanup operations before exit.
/// Removes lock files and temporary files.
fn perform_cleanup() {
    // Clean up lock files in cortex home directory
    if let Some(home) = dirs::home_dir() {
        let cortex_home = home.join(".cortex");
        cleanup_lock_files(&cortex_home);
    }

    // Clean up temporary files
    let temp_dir = std::env::temp_dir();
    cleanup_temp_files(&temp_dir);
}

/// Clean up lock files in the given directory.
fn cleanup_lock_files(dir: &std::path::Path) {
    if !dir.exists() {
        return;
    }

    // Remove .lock files
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().map_or(false, |e| e == "lock") {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}

/// Clean up temporary files created by cortex.
fn cleanup_temp_files(temp_dir: &std::path::Path) {
    if let Ok(entries) = std::fs::read_dir(temp_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            // Remove cortex-prefixed temp files
            if file_name.starts_with("cortex-") || file_name.starts_with(".cortex") {
                if path.is_dir() {
                    let _ = std::fs::remove_dir_all(&path);
                } else {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
    }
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
pub mod feedback_cmd;
pub mod github_cmd;
pub mod import_cmd;
pub mod lock_cmd;
pub mod login;
pub mod mcp_cmd;
pub mod models_cmd;
pub mod plugin_cmd;
pub mod pr_cmd;
pub mod run_cmd;
pub mod scrape_cmd;
pub mod stats_cmd;
pub mod styled_output;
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
