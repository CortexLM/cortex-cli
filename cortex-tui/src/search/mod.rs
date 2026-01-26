//! File search module for Cortex TUI.
//!
//! This module provides file search functionality for the `@filename` autocomplete
//! feature, allowing users to quickly find and reference files in their project.
//!
//! ## Features
//!
//! - **Fuzzy matching**: Find files even with typos or partial names
//! - **Debounced search**: Avoid excessive file system operations during typing
//! - **Cancellation**: Cancel in-flight searches when the query changes
//! - **Configurable**: Customize debounce, max results, hidden files, etc.
//!
//! ## Usage
//!
//! ```rust,ignore
//! use cortex_tui::search::{FileSearchConfig, FileSearchManager, FileMatch};
//! use std::path::PathBuf;
//!
//! // Create a search manager
//! let config = FileSearchConfig::default();
//! let (manager, mut rx) = FileSearchManager::new(config, PathBuf::from("/project"));
//!
//! // Trigger a search when user types after '@'
//! manager.on_query_change("main.rs".to_string());
//!
//! // Receive results asynchronously
//! tokio::spawn(async move {
//!     while let Some(result) = rx.recv().await {
//!         for file_match in result.matches {
//!             println!("Found: {} (score: {})", file_match.relative_path, file_match.score);
//!         }
//!     }
//! });
//! ```
//!
//! ## Integration with Autocomplete
//!
//! The file search integrates with the autocomplete widget through the `@` trigger:
//!
//! 1. User types `@` to trigger mention autocomplete
//! 2. If followed by a filename pattern (e.g., `@main`), file search is triggered
//! 3. Results are displayed in the autocomplete popup
//! 4. User can select a file to add it to the message context

pub mod file_search;

// Re-export main types for convenience
pub use file_search::{
    FileMatch,
    FileSearchConfig,
    FileSearchManager,
    FileSearchResult,
    fuzzy_match,
    fuzzy_match_with_indices,
};
