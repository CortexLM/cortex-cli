//! Shared utilities for the Cortex CLI.
//!
//! This module centralizes common functionality used across multiple CLI commands:
//! - Session ID resolution and validation
//! - URL validation and sanitization  
//! - File validation and security checks
//! - Clipboard operations
//! - Path validation utilities
//! - Terminal color detection

pub mod clipboard;
pub mod paths;
pub mod session;
pub mod terminal;
pub mod validation;

pub use clipboard::{copy_to_clipboard, read_clipboard};
pub use paths::{expand_tilde, get_cortex_home, validate_path_safety};
pub use session::{SessionIdError, resolve_session_id};
pub use terminal::{TermColor, is_terminal_output, should_use_colors};
pub use validation::{
    validate_env_var_name, validate_env_var_value, validate_model_name, validate_server_name,
    validate_url, validate_url_allowing_local,
};
