//! Agent type definitions.
//!
//! Contains core data structures for agent management.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Agent operation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AgentMode {
    /// Primary agent (user-facing).
    #[default]
    Primary,
    /// Sub-agent (invoked by other agents).
    Subagent,
    /// Available as both primary and sub-agent.
    All,
}

impl std::fmt::Display for AgentMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AgentMode::Primary => write!(f, "primary"),
            AgentMode::Subagent => write!(f, "subagent"),
            AgentMode::All => write!(f, "all"),
        }
    }
}

impl std::str::FromStr for AgentMode {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "primary" => Ok(AgentMode::Primary),
            "subagent" | "sub" => Ok(AgentMode::Subagent),
            "all" | "both" => Ok(AgentMode::All),
            _ => Err(format!("Invalid mode: {s}. Use: primary, subagent, or all")),
        }
    }
}

/// Source of an agent definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentSource {
    /// Built-in agent.
    Builtin,
    /// Personal agent from ~/.cortex/agents/.
    Personal,
    /// Project agent from .cortex/agents/.
    Project,
}

impl std::fmt::Display for AgentSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Builtin => write!(f, "builtin"),
            Self::Personal => write!(f, "personal"),
            Self::Project => write!(f, "project"),
        }
    }
}

fn default_can_delegate() -> bool {
    true
}

/// Agent frontmatter configuration (from YAML in markdown files).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentFrontmatter {
    /// Agent name (unique identifier).
    pub name: String,
    /// Description of what this agent does.
    #[serde(default)]
    pub description: Option<String>,
    /// Agent mode.
    #[serde(default)]
    pub mode: AgentMode,
    /// Model to use (overrides default).
    #[serde(default)]
    pub model: Option<String>,
    /// Temperature setting.
    #[serde(default)]
    pub temperature: Option<f32>,
    /// Top-p setting.
    #[serde(default)]
    pub top_p: Option<f32>,
    /// Maximum tokens for response.
    #[serde(default)]
    pub max_tokens: Option<u32>,
    /// Allowed tools (None means all tools).
    #[serde(default, alias = "allowed-tools")]
    pub allowed_tools: Option<Vec<String>>,
    /// Denied tools.
    #[serde(default, alias = "denied-tools")]
    pub denied_tools: Vec<String>,
    /// Tags for categorization.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Whether agent can spawn sub-agents.
    #[serde(default = "default_can_delegate")]
    pub can_delegate: bool,
    /// Maximum number of turns.
    #[serde(default)]
    pub max_turns: Option<u32>,
    /// Display name (for UI).
    #[serde(default, alias = "display-name")]
    pub display_name: Option<String>,
    /// Color for UI (hex).
    #[serde(default)]
    pub color: Option<String>,
    /// Whether agent is hidden from UI.
    #[serde(default)]
    pub hidden: bool,
    /// Additional tools configuration (tool_name -> enabled).
    #[serde(default)]
    pub tools: HashMap<String, bool>,
}

/// A loaded agent definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentInfo {
    /// Agent name.
    pub name: String,
    /// Display name.
    pub display_name: Option<String>,
    /// Description.
    pub description: Option<String>,
    /// Agent mode.
    pub mode: AgentMode,
    /// Whether this is a built-in agent.
    pub native: bool,
    /// Whether agent is hidden from UI.
    pub hidden: bool,
    /// Custom system prompt.
    pub prompt: Option<String>,
    /// Temperature for generation.
    pub temperature: Option<f32>,
    /// Top-P for generation.
    pub top_p: Option<f32>,
    /// Color for UI (hex).
    pub color: Option<String>,
    /// Model override.
    pub model: Option<String>,
    /// Tools configuration (tool_name -> enabled).
    /// Empty means no tool-specific overrides.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub tools: HashMap<String, bool>,
    /// Allowed tools.
    pub allowed_tools: Option<Vec<String>>,
    /// Denied tools.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub denied_tools: Vec<String>,
    /// Maximum turns.
    pub max_turns: Option<u32>,
    /// Can delegate to sub-agents.
    pub can_delegate: bool,
    /// Tags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Source of the agent.
    pub source: AgentSource,
    /// Path to agent definition file.
    pub path: Option<PathBuf>,
}
