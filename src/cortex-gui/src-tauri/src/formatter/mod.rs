//! Formatter integration for Cortex Desktop
//!
//! This module provides code formatting capabilities via Prettier and other formatters.
//! It detects configuration files, runs formatters, and handles formatting requests.

// Submodules are public to expose Tauri command macro-generated symbols (__cmd__*)
pub mod commands;
mod handlers;
mod prettier;
mod types;

// Re-export types for external use
pub use types::{
    ConfigInfo, FormatRange, FormatRequest, FormatResult, FormatterInfo, FormatterOptions,
    FormatterType,
};

// Re-export Tauri commands
pub use commands::{
    formatter_check_available, formatter_detect_config, formatter_format, formatter_format_with,
    formatter_get_parser,
};

// Re-export Tauri command macro-generated items
pub use commands::{
    __cmd__formatter_check_available, __cmd__formatter_detect_config, __cmd__formatter_format,
    __cmd__formatter_format_with, __cmd__formatter_get_parser,
};

// Re-export Prettier configuration constant
pub use prettier::PRETTIER_CONFIG_FILES;
