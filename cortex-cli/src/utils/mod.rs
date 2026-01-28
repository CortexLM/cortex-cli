//! Shared utilities for the Cortex CLI.
//!
//! This module centralizes common functionality used across multiple CLI commands:
//! - Session ID resolution and validation
//! - URL validation and sanitization  
//! - File validation and security checks
//! - Clipboard operations
//! - Path validation utilities
//! - Terminal color detection and safe output
//!
//! # Design Principles
//!
//! - **DRY (Don't Repeat Yourself)**: All common functionality is centralized here
//! - **Safety**: Output functions handle broken pipes gracefully
//! - **Consistency**: Validation rules are uniform across all commands

pub mod clipboard;
pub mod paths;
pub mod session;
pub mod terminal;
pub mod validation;

// Re-export clipboard operations
pub use clipboard::{copy_to_clipboard, read_clipboard};

// Re-export path utilities
pub use paths::{
    SENSITIVE_PATHS, expand_tilde, get_cortex_home, is_sensitive_path, safe_join,
    validate_path_safety,
};

// Re-export session utilities
pub use session::{SessionIdError, get_most_recent_session, resolve_session_id};

// Re-export terminal utilities
pub use terminal::{
    TermColor, ToolDisplay, colors_disabled, format_duration, format_size, get_tool_display,
    is_light_theme, is_terminal_output, restore_terminal, safe_eprint, safe_eprintln, safe_print,
    safe_println, safe_println_empty, should_use_colors, should_use_colors_stderr,
};

// Re-export validation utilities
pub use validation::{
    ALLOWED_URL_SCHEMES, BLOCKED_URL_PATTERNS, MAX_ENV_VAR_NAME_LENGTH, MAX_ENV_VAR_VALUE_LENGTH,
    MAX_SERVER_NAME_LENGTH, MAX_URL_LENGTH, RESERVED_COMMAND_NAMES, is_reserved_command,
    validate_env_var_name, validate_env_var_value, validate_model_name, validate_server_name,
    validate_url, validate_url_allowing_local,
};
