//! Hook system for Cortex CLI.
//!
//! Provides hooks for:
//! - File editing (formatters)
//! - Session completion
//! - Custom actions

pub mod config;
pub mod executor;
pub mod formatter;
pub mod hook;

pub use config::HookConfig;
pub use executor::HookExecutor;
pub use formatter::{Formatter, FormatterConfig, BUILTIN_FORMATTERS};
pub use hook::{Hook, HookContext, HookResult, HookType};

use thiserror::Error;

#[derive(Error, Debug)]
pub enum HookError {
    #[error("Hook execution failed: {0}")]
    ExecutionFailed(String),
    #[error("Hook not found: {0}")]
    NotFound(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Hook timeout")]
    Timeout,
}

pub type Result<T> = std::result::Result<T, HookError>;
