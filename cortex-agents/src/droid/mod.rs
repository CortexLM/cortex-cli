//! Droid (Subagent) system for Cortex CLI.
//!
//! Droids are reusable, configurable subagents defined in Markdown files
//! with YAML frontmatter. They can be invoked via slash commands or @mentions.
//!
//! # Droid File Format
//!
//! ```markdown
//! ---
//! name: code-reviewer
//! description: Reviews diffs for correctness and security risks
//! model: inherit
//! reasoning_effort: high
//! tools: read-only
//! ---
//!
//! You are the team's senior code reviewer...
//! ```
//!
//! # Tool Categories
//!
//! - `read-only`: Read, LS, Grep, Glob
//! - `edit`: Create, Edit, ApplyPatch
//! - `execute`: Execute (shell commands)
//! - `web`: WebSearch, FetchUrl
//! - `all`: All available tools
//!
//! # Usage
//!
//! ```rust,ignore
//! use cortex_agents::droid::{DroidLoader, DroidRegistry};
//!
//! let loader = DroidLoader::new().with_default_paths(Some(&project_root));
//! let droids = loader.load_all().await?;
//!
//! let mut registry = DroidRegistry::new();
//! for droid in droids {
//!     registry.register(droid);
//! }
//!
//! if let Some(info) = registry.to_agent_info("code-reviewer") {
//!     // Use the agent info...
//! }
//! ```

pub mod config;
pub mod loader;
pub mod registry;

pub use config::{DroidConfig, DroidError, ReasoningEffort, ToolCategory, ToolsConfig};
pub use loader::DroidLoader;
pub use registry::DroidRegistry;
