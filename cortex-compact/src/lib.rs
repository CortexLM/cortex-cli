//! Auto-compaction for Cortex CLI conversations.
//!
//! Automatically summarizes conversation history when context
//! limit is approaching to allow continued interaction.

pub mod compactor;
pub mod config;
pub mod summarizer;

pub use compactor::{CompactionResult, Compactor};
pub use config::CompactionConfig;
pub use summarizer::{Summarizer, Summary};

use thiserror::Error;

#[derive(Error, Debug)]
pub enum CompactionError {
    #[error("Compaction failed: {0}")]
    Failed(String),
    #[error("Nothing to compact")]
    NothingToCompact,
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, CompactionError>;

/// Default prompt for compaction.
pub const COMPACTION_PROMPT: &str = r#"Summarize the conversation history above. Focus on:
1. Key decisions made
2. Important code changes
3. Outstanding tasks or issues
4. Context needed to continue the conversation

Be concise but preserve critical information."#;

/// Prefix for summaries.
pub const SUMMARY_PREFIX: &str = "[Previous conversation summary]\n";
