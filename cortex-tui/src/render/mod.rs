//! Rendering utilities for Cortex TUI.
//!
//! This module provides rendering utilities for terminal output:
//! - Streaming markdown rendering with incremental updates
//! - Line utilities for text manipulation
//!
//! ## Modules
//!
//! - [`markdown_stream`] - Streaming markdown collector for AI responses
//! - [`line_utils`] - Line manipulation utilities

pub mod line_utils;
pub mod markdown_stream;

// Re-export commonly used items
pub use line_utils::is_blank_line_spaces_only;
pub use markdown_stream::MarkdownStreamCollector;
