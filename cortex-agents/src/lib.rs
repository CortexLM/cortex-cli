//! Multi-agent system for Cortex CLI.
//!
//! Provides different agents with different capabilities:
//! - **build**: Full access agent for development work
//! - **plan**: Read-only agent for analysis and exploration
//! - **explore**: Fast agent for codebase exploration
//! - **general**: Sub-agent for parallel tasks
//! - **research**: Read-only investigation agent
//!
//! # @Mention Support
//!
//! Users can invoke subagents directly using @agent syntax:
//! ```text
//! @general find all error handling patterns
//! @explore search for config files
//! @research analyze the authentication flow
//! ```

pub mod agent;
pub mod mention;
pub mod permission;
pub mod prompt;
pub mod registry;

pub use agent::{
    create_explore_agent,
    // Built-in agent factories
    create_general_agent,
    create_research_agent,
    Agent,
    AgentInfo,
    AgentMode,
    EXPLORE_AGENT_PROMPT,
    // Agent prompts
    GENERAL_AGENT_PROMPT,
    RESEARCH_AGENT_PROMPT,
};
pub use mention::{
    extract_mention_and_text, find_first_valid_mention, parse_agent_mentions,
    parse_message_for_agent, starts_with_mention, AgentMention, ParsedAgentMessage,
    BUILTIN_SUBAGENTS, MENTION_SYSTEM_PROMPT,
};
pub use permission::{Permission, PermissionConfig};
pub use prompt::{build_system_prompt, build_system_prompt_with_mentions, build_tool_context};
pub use registry::{AgentRegistry, SMALL_MODEL_AGENTS};

use thiserror::Error;

#[derive(Error, Debug)]
pub enum AgentError {
    #[error("Agent not found: {0}")]
    NotFound(String),
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    #[error("Agent configuration error: {0}")]
    ConfigError(String),
}

pub type Result<T> = std::result::Result<T, AgentError>;
