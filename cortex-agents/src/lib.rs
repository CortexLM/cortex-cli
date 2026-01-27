//! Multi-agent system for Cortex CLI.
//!
//! Provides different agents with different capabilities:
//! - **build**: Full access agent for development work
//! - **plan**: Read-only agent for analysis and exploration
//! - **explore**: Fast agent for codebase exploration
//! - **general**: Sub-agent for parallel tasks
//! - **research**: Read-only investigation agent
//!
//! # Operation Modes
//!
//! Agents can operate in different modes that control their capabilities:
//! - **Build**: Full access to modify files and execute commands
//! - **Plan**: Read-only, describes changes without applying them
//! - **Spec**: Generates a detailed plan for user approval before building
//!
//! ```rust,ignore
//! use cortex_agents::spec::OperationMode;
//!
//! let mode = OperationMode::Build;
//! assert!(mode.can_write());
//!
//! let mode = OperationMode::Plan;
//! assert!(!mode.can_write());
//! ```
//!
//! # @Mention Support
//!
//! Users can invoke subagents directly using @agent syntax:
//! ```text
//! @general find all error handling patterns
//! @explore search for config files
//! @research analyze the authentication flow
//! ```
//!
//! # Agent Control System
//!
//! The `AgentControl` system provides centralized management of agent threads,
//! including spawning, status tracking, and lifecycle management.
//!
//! ```rust,ignore
//! use cortex_agents::{AgentControl, AgentInfo};
//!
//! let control = AgentControl::new();
//! let id = control.spawn_agent(AgentInfo::new("test"), None).await?;
//! let status = control.get_status(id).await;
//! ```

pub mod agent;
pub mod control;
pub mod mention;
pub mod permission;
pub mod prompt;
pub mod registry;
pub mod spec;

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
pub use control::{
    AgentControl, AgentControlError, AgentControlState, AgentLimits, AgentThread, AgentThreadId,
    AgentThreadStatus,
};
pub use mention::{
    extract_mention_and_text, find_first_valid_mention, parse_agent_mentions,
    parse_message_for_agent, starts_with_mention, AgentMention, ParsedAgentMessage,
    BUILTIN_SUBAGENTS, MENTION_SYSTEM_PROMPT,
};
pub use permission::{Permission, PermissionConfig};
pub use prompt::{build_system_prompt, build_system_prompt_with_mentions, build_tool_context};
pub use registry::{AgentRegistry, SMALL_MODEL_AGENTS};
pub use spec::{
    ApprovalDecision, ApprovalManager, ApprovalRequest, ChangeType, FileChange, ModeTransition,
    OperationMode, SpecPlan, SpecStep,
};

use thiserror::Error;

#[derive(Error, Debug)]
pub enum AgentError {
    #[error("Agent not found: {0}")]
    NotFound(String),
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    #[error("Agent configuration error: {0}")]
    ConfigError(String),
    #[error("Control error: {0}")]
    ControlError(#[from] AgentControlError),
}

pub type Result<T> = std::result::Result<T, AgentError>;
