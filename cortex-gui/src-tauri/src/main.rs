//! Cortex GUI - Desktop Application Entry Point
//!
//! This is the main entry point for the Cortex GUI Tauri application.
//! It initializes tracing, sets up the application, and starts the event loop.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;
use tracing::error;
use tracing_subscriber::{EnvFilter, fmt, prelude::*};

fn main() -> ExitCode {
    // Initialize tracing subscriber for structured logging
    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("cortex_gui=info,tauri=info")),
        )
        .init();

    match cortex_gui_lib::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            error!(error = %err, "Failed to run Cortex GUI application");
            ExitCode::FAILURE
        }
    }
}
