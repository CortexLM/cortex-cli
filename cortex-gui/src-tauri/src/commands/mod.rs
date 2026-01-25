//! Tauri command handlers for the Cortex GUI.
//!
//! This module exports all command handlers that are registered with Tauri
//! for IPC communication with the frontend.

pub mod config;
pub mod context;
pub mod files;
pub mod git;
pub mod github;
// pub mod linear;  // DISABLED: cortex_engine::linear not available in cortex-cli
pub mod mcp;
pub mod message;
pub mod plan;
pub mod session;
pub mod share;
pub mod submit;
pub mod terminal;
pub mod tools;
// pub mod workspace_scripts;  // DISABLED: cortex_engine::workspace_scripts not available in cortex-cli

// Re-export command handlers for registration in lib.rs
pub use message::{interrupt_session, submit_message};
pub use session::{create_session, delete_session, get_session, list_sessions};
pub use tools::approve_tool;
// pub use workspace_scripts::{  // DISABLED: cortex_engine::workspace_scripts not available in cortex-cli
//     check_scripts_exist, run_archive_script, run_dev_script, run_setup_script,
// };
