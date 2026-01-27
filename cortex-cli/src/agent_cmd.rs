//! Agent management CLI commands.
//!
//! Provides commands for managing Cortex Agents:
//! - `Cortex Agent list` - List all available agents
//! - `Cortex Agent create` - Interactive wizard to create a new agent
//! - `Cortex Agent show <name>` - Show agent details

use anyhow::{Context, Result, bail};
use clap::Parser;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

/// Agent management CLI.
#[derive(Debug, Parser)]
pub struct AgentCli {
    #[command(subcommand)]
    pub subcommand: AgentSubcommand,
}

/// Agent subcommands.
#[derive(Debug, clap::Subcommand)]
pub enum AgentSubcommand {
    /// List all available agents.
    List(ListArgs),

    /// Show details for a specific agent.
    Show(ShowArgs),

    /// Create a new agent interactively.
    Create(CreateArgs),

    /// Edit an existing agent in your default editor.
    Edit(EditArgs),

    /// Remove a user-defined agent.
    Remove(RemoveArgs),

    /// Install an agent from the registry.
    Install(InstallArgs),

    /// Copy/clone an existing agent with a new name.
    #[command(visible_alias = "clone")]
    Copy(CopyArgs),

    /// Export an agent definition to stdout or a file.
    Export(ExportArgs),

    /// Import an agent definition from a file.
    Import(ImportArgs),

    /// Compare two agents by running the same prompt with both.
    Compare(CompareArgs),
}

/// Arguments for list command.
#[derive(Debug, Parser)]
pub struct ListArgs {
    /// Output as JSON.
    #[arg(long)]
    pub json: bool,

    /// Show only primary agents.
    #[arg(long)]
    pub primary: bool,

    /// Show only subagents.
    #[arg(long)]
    pub subagents: bool,

    /// Show all agents including hidden ones.
    #[arg(long)]
    pub all: bool,

    /// List agents from remote registry.
    #[arg(long)]
    pub remote: bool,

    /// Filter agents by pattern (glob-style matching).
    /// Example: --filter "python*" or --filter "*test*"
    #[arg(long)]
    pub filter: Option<String>,

    /// Filter agents by category.
    /// Example: --category development
    #[arg(long)]
    pub category: Option<String>,

    /// Output only agent names (one per line) for shell completion.
    #[arg(long, hide = true)]
    pub names_only: bool,
}

/// Arguments for show command.
#[derive(Debug, Parser)]
pub struct ShowArgs {
    /// Name of the agent to display.
    pub name: String,

    /// Output as JSON.
    #[arg(long)]
    pub json: bool,

    /// Show how agent would work with a specific model override.
    #[arg(long)]
    pub model: Option<String>,
}

/// Arguments for create command.
#[derive(Debug, Parser)]
#[command(
    about = "Create a new custom agent",
    long_about = "Create a new custom agent with a specific persona and capabilities.\n\n\
    Agents can be customized with:\n\
    - Custom system prompts that define the agent's personality and expertise\n\
    - Tool restrictions (allowed/disallowed tools) to limit agent capabilities\n\
    - Model preferences for specific use cases\n\
    - Color themes for visual identification in the UI\n\
    - Delegation settings to control sub-agent spawning\n\n\
    Examples:\n\
      cortex agent create my-agent --model gpt-4o --color '#FF5733'\n\
      cortex agent create reviewer --generate \"A code reviewer focused on security\"\n\
      cortex agent create --name helper --non-interactive"
)]
pub struct CreateArgs {
    /// Agent name (if not provided, interactive mode will prompt).
    #[arg(short, long)]
    pub name: Option<String>,

    /// Agent description.
    #[arg(short, long)]
    pub description: Option<String>,

    /// Agent mode: primary, subagent, or all.
    #[arg(short, long)]
    pub mode: Option<String>,

    /// Skip interactive prompts and use defaults.
    #[arg(long)]
    pub non_interactive: bool,

    /// Generate agent using AI from a natural language description.
    /// Example: --generate "A Rust expert that helps with memory safety and performance"
    /// Note: This feature requires authentication. Run 'cortex login' first or set CORTEX_AUTH_TOKEN.
    #[arg(short, long, value_name = "DESCRIPTION")]
    pub generate: Option<String>,

    /// Model to use for AI generation (default: gpt-4o).
    #[arg(long, default_value = "gpt-4o")]
    pub model: String,
}

/// Arguments for edit command.
#[derive(Debug, Parser)]
pub struct EditArgs {
    /// Name of the agent to edit.
    pub name: String,

    /// Editor to use (defaults to $EDITOR or $VISUAL).
    #[arg(short, long)]
    pub editor: Option<String>,
}

/// Arguments for remove command.
#[derive(Debug, Parser)]
pub struct RemoveArgs {
    /// Name of the agent to remove.
    pub name: String,

    /// Force removal without confirmation.
    #[arg(short, long)]
    pub force: bool,
}

/// Arguments for install command.
#[derive(Debug, Parser)]
pub struct InstallArgs {
    /// Name or URL of the agent to install from registry.
    pub name: String,

    /// Force overwrite if agent already exists.
    #[arg(short, long)]
    pub force: bool,

    /// Registry URL to install from (defaults to official registry).
    #[arg(long)]
    pub registry: Option<String>,
}

/// Arguments for copy command.
#[derive(Debug, Parser)]
pub struct CopyArgs {
    /// Name of the agent to copy.
    pub source: String,

    /// Name for the new agent copy.
    pub destination: String,

    /// Force overwrite if destination agent already exists.
    #[arg(short, long)]
    pub force: bool,
}

/// Arguments for export command.
#[derive(Debug, Parser)]
pub struct ExportArgs {
    /// Name of the agent to export.
    pub name: String,

    /// Output file path (defaults to stdout).
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// Export as JSON instead of markdown.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for import command.
#[derive(Debug, Parser)]
pub struct ImportArgs {
    /// Path to the agent file to import.
    pub path: PathBuf,

    /// Force overwrite if agent already exists.
    #[arg(short, long)]
    pub force: bool,

    /// New name for the imported agent (defaults to name from file).
    #[arg(long)]
    pub name: Option<String>,
}

/// Arguments for compare command.
#[derive(Debug, Parser)]
pub struct CompareArgs {
    /// First agent to compare.
    pub agent1: String,

    /// Second agent to compare.
    pub agent2: String,

    /// Prompt to test with both agents.
    #[arg(long, short)]
    pub prompt: String,

    /// Output as JSON.
    #[arg(long)]
    pub json: bool,
}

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

/// Agent frontmatter configuration (from YAML in markdown files).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentFrontmatter {
    /// Agent name (unique identifier).
    pub name: String,
    /// Agent version (e.g., "1.0.0").
    #[serde(default)]
    pub version: Option<String>,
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
    /// Allowed tools (None means all tools). Supports glob patterns like "File*".
    #[serde(default, alias = "allowed-tools")]
    pub allowed_tools: Option<Vec<String>>,
    /// Denied tools. Supports glob patterns like "File*".
    /// Note: denied_tools takes precedence over allowed_tools if a tool matches both.
    #[serde(default, alias = "denied-tools")]
    pub denied_tools: Vec<String>,
    /// Tags for categorization.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Category for organization (e.g., "development", "testing", "devops").
    #[serde(default)]
    pub category: Option<String>,
    /// Whether agent can spawn sub-agents.
    #[serde(default = "default_can_delegate")]
    pub can_delegate: bool,
    /// Maximum number of turns. Values above 1000 will trigger a warning.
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
    /// Required MCP servers for this agent.
    #[serde(default, alias = "requires-mcp")]
    pub requires_mcp: Vec<String>,
}

fn default_can_delegate() -> bool {
    true
}

/// A loaded agent definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentInfo {
    /// Agent name.
    pub name: String,
    /// Agent version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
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
    /// Allowed tools. Supports glob patterns (e.g., "File*").
    pub allowed_tools: Option<Vec<String>>,
    /// Denied tools. Supports glob patterns (e.g., "File*").
    /// Note: denied_tools takes precedence over allowed_tools.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub denied_tools: Vec<String>,
    /// Maximum turns.
    pub max_turns: Option<u32>,
    /// Maximum tokens for response (token budget).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    /// Can delegate to sub-agents.
    pub can_delegate: bool,
    /// Tags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Category for organization.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Required MCP servers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires_mcp: Vec<String>,
    /// Source of the agent.
    pub source: AgentSource,
    /// Path to agent definition file.
    pub path: Option<PathBuf>,
}

impl AgentCli {
    /// Run the agent command.
    pub async fn run(self) -> Result<()> {
        match self.subcommand {
            AgentSubcommand::List(args) => run_list(args).await,
            AgentSubcommand::Show(args) => run_show(args).await,
            AgentSubcommand::Create(args) => run_create(args).await,
            AgentSubcommand::Edit(args) => run_edit(args).await,
            AgentSubcommand::Remove(args) => run_remove(args).await,
            AgentSubcommand::Install(args) => run_install(args).await,
            AgentSubcommand::Copy(args) => run_copy(args).await,
            AgentSubcommand::Export(args) => run_export(args).await,
            AgentSubcommand::Import(args) => run_import(args).await,
            AgentSubcommand::Compare(args) => run_compare(args).await,
        }
    }
}

/// Validate a model name for agent creation.
///
/// Returns the validated model name, resolving aliases if needed.
/// Checks that the model is in valid format (provider/model or known alias).
fn validate_model_name(model: &str) -> Result<String> {
    use cortex_common::resolve_model_alias;

    // First, resolve any alias (e.g., "sonnet" -> "anthropic/claude-sonnet-4-20250514")
    let resolved = resolve_model_alias(model);

    // Check if model is in provider/model format or just model name
    // Valid formats:
    // - "provider/model" (e.g., "anthropic/claude-sonnet-4-20250514")
    // - Known model name (e.g., "gpt-4o", "claude-sonnet-4-20250514")
    // - Known alias (e.g., "sonnet", "opus")

    // If the model contains a '/', it should be in provider/model format
    if resolved.contains('/') {
        let parts: Vec<&str> = resolved.splitn(2, '/').collect();
        if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() {
            bail!(
                "Invalid model format: '{}'. Expected 'provider/model' format.\n\
                 Examples: anthropic/claude-sonnet-4-20250514, openai/gpt-4o\n\
                 Run 'cortex models list' to see available models.",
                model
            );
        }
        // Validate provider is a known provider
        let valid_providers = [
            "anthropic",
            "openai",
            "google",
            "mistral",
            "xai",
            "deepseek",
            "ollama",
        ];
        let provider = parts[0].to_lowercase();
        if !valid_providers.contains(&provider.as_str()) {
            eprintln!(
                "Warning: Unknown provider '{}'. Known providers: {}",
                provider,
                valid_providers.join(", ")
            );
        }
    } else {
        // Model name without provider - check if it looks valid
        // Model names typically contain alphanumeric chars, hyphens, dots, and colons
        let valid_chars = resolved
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' || c == ':');
        if !valid_chars || resolved.is_empty() {
            bail!(
                "Invalid model name: '{}'. Model names should contain only alphanumeric characters, hyphens, underscores, dots, and colons.\n\
                 Run 'cortex models list' to see available models.",
                model
            );
        }
    }

    Ok(resolved.to_string())
}

/// Get the agents directory path.
fn get_agents_dir() -> Result<PathBuf> {
    let cortex_home = dirs::home_dir()
        .map(|h| h.join(".cortex"))
        .ok_or_else(|| anyhow::anyhow!("Could not determine home directory"))?;
    Ok(cortex_home.join("agents"))
}

/// Get all project agents directories.
///
/// Returns directories in priority order:
/// 1. `.agents/` (https://agent.md/ compatible)
/// 2. `.agent/` (https://agent.md/ compatible)
/// 3. `.cortex/agents/` (traditional format)
fn get_project_agents_dirs() -> Vec<PathBuf> {
    let cwd = match std::env::current_dir() {
        Ok(p) => p,
        Err(_) => return Vec::new(),
    };

    let candidates = [
        cwd.join(".agents"),                // agent.md format
        cwd.join(".agent"),                 // agent.md format (singular)
        cwd.join(".cortex").join("agents"), // traditional format
    ];

    candidates.into_iter().filter(|p| p.exists()).collect()
}

/// Load all agents from various sources.
pub fn load_all_agents() -> Result<Vec<AgentInfo>> {
    let mut agents = Vec::new();
    let mut seen_names = std::collections::HashSet::new();

    // Load built-in agents first
    for agent in load_builtin_agents() {
        seen_names.insert(agent.name.clone());
        agents.push(agent);
    }

    // Load project agents from multiple directories (.agents/, .agent/, .cortex/agents/)
    // Project agents take precedence over personal agents
    for project_dir in get_project_agents_dirs() {
        if let Ok(project_agents) = load_agents_from_dir(&project_dir, AgentSource::Project) {
            for agent in project_agents {
                if !seen_names.contains(&agent.name) {
                    seen_names.insert(agent.name.clone());
                    agents.push(agent);
                }
            }
        }
    }

    // Load personal agents from ~/.cortex/agents/
    let personal_dir = get_agents_dir()?;
    if personal_dir.exists() {
        if let Ok(personal_agents) = load_agents_from_dir(&personal_dir, AgentSource::Personal) {
            for agent in personal_agents {
                if !seen_names.contains(&agent.name) {
                    seen_names.insert(agent.name.clone());
                    agents.push(agent);
                }
            }
        }
    }

    Ok(agents)
}

/// Load built-in agents.
fn load_builtin_agents() -> Vec<AgentInfo> {
    vec![
        AgentInfo {
            name: "build".to_string(),
            version: Some("1.0.0".to_string()),
            display_name: Some("Build".to_string()),
            description: Some("Full access agent for development work".to_string()),
            mode: AgentMode::Primary,
            native: true,
            hidden: false,
            prompt: None,
            temperature: None,
            top_p: None,
            color: Some("#22c55e".to_string()),
            model: None,
            tools: HashMap::new(),
            allowed_tools: None,
            denied_tools: Vec::new(),
            max_turns: None,
            max_tokens: None,
            can_delegate: true,
            tags: vec!["development".to_string()],
            category: Some("development".to_string()),
            requires_mcp: Vec::new(),
            source: AgentSource::Builtin,
            path: None,
        },
        AgentInfo {
            name: "plan".to_string(),
            version: Some("1.0.0".to_string()),
            display_name: Some("Plan".to_string()),
            description: Some("Read-only agent for analysis and code exploration".to_string()),
            mode: AgentMode::Primary,
            native: true,
            hidden: false,
            prompt: None,
            temperature: None,
            top_p: None,
            color: Some("#3b82f6".to_string()),
            model: None,
            tools: HashMap::new(),
            allowed_tools: Some(vec![
                "Read".to_string(),
                "Grep".to_string(),
                "Glob".to_string(),
                "LS".to_string(),
            ]),
            denied_tools: vec!["Execute".to_string(), "Create".to_string(), "Edit".to_string()],
            max_turns: None,
            max_tokens: None,
            can_delegate: false,
            tags: vec!["analysis".to_string(), "read-only".to_string()],
            category: Some("analysis".to_string()),
            requires_mcp: Vec::new(),
            source: AgentSource::Builtin,
            path: None,
        },
        AgentInfo {
            name: "explore".to_string(),
            version: Some("1.0.0".to_string()),
            display_name: Some("Explore".to_string()),
            description: Some("Fast agent specialized for exploring codebases".to_string()),
            mode: AgentMode::Subagent,
            native: true,
            hidden: false,
            prompt: Some("You are a fast, focused agent specialized in exploring codebases. Your goal is to quickly find relevant information.".to_string()),
            temperature: Some(0.3),
            top_p: None,
            color: Some("#f59e0b".to_string()),
            model: None,
            tools: [
                ("edit".to_string(), false),
                ("write".to_string(), false),
                ("todoread".to_string(), false),
                ("todowrite".to_string(), false),
            ].into_iter().collect(),
            allowed_tools: Some(vec![
                "Read".to_string(),
                "Grep".to_string(),
                "Glob".to_string(),
                "LS".to_string(),
            ]),
            denied_tools: Vec::new(),
            max_turns: Some(10),
            max_tokens: None,
            can_delegate: false,
            tags: vec!["code".to_string(), "analysis".to_string()],
            category: Some("analysis".to_string()),
            requires_mcp: Vec::new(),
            source: AgentSource::Builtin,
            path: None,
        },
        AgentInfo {
            name: "general".to_string(),
            version: Some("1.0.0".to_string()),
            display_name: Some("General".to_string()),
            description: Some("General-purpose agent for researching complex questions and executing multi-step tasks".to_string()),
            mode: AgentMode::Subagent,
            native: true,
            hidden: true,
            prompt: None,
            temperature: None,
            top_p: None,
            color: Some("#8b5cf6".to_string()),
            model: None,
            tools: [
                ("todoread".to_string(), false),
                ("todowrite".to_string(), false),
            ].into_iter().collect(),
            allowed_tools: None,
            denied_tools: Vec::new(),
            max_turns: None,
            max_tokens: None,
            can_delegate: true,
            tags: vec!["general".to_string()],
            category: Some("general".to_string()),
            requires_mcp: Vec::new(),
            source: AgentSource::Builtin,
            path: None,
        },
        AgentInfo {
            name: "code-explorer".to_string(),
            version: Some("1.0.0".to_string()),
            display_name: Some("Code Explorer".to_string()),
            description: Some("Explore and understand codebases. Use for analyzing code structure, finding patterns, and understanding implementations.".to_string()),
            mode: AgentMode::Subagent,
            native: true,
            hidden: false,
            prompt: Some(CODE_EXPLORER_PROMPT.to_string()),
            temperature: Some(0.3),
            top_p: None,
            color: Some("#06b6d4".to_string()),
            model: None,
            tools: HashMap::new(),
            allowed_tools: Some(vec![
                "Read".to_string(),
                "Grep".to_string(),
                "Glob".to_string(),
                "LS".to_string(),
            ]),
            denied_tools: Vec::new(),
            max_turns: Some(10),
            max_tokens: None,
            can_delegate: false,
            tags: vec!["code".to_string(), "analysis".to_string()],
            category: Some("analysis".to_string()),
            requires_mcp: Vec::new(),
            source: AgentSource::Builtin,
            path: None,
        },
        AgentInfo {
            name: "code-reviewer".to_string(),
            version: Some("1.0.0".to_string()),
            display_name: Some("Code Reviewer".to_string()),
            description: Some("Review code for quality, bugs, and best practices".to_string()),
            mode: AgentMode::Subagent,
            native: true,
            hidden: false,
            prompt: Some(CODE_REVIEWER_PROMPT.to_string()),
            temperature: Some(0.2),
            top_p: None,
            color: Some("#ef4444".to_string()),
            model: None,
            tools: HashMap::new(),
            allowed_tools: Some(vec![
                "Read".to_string(),
                "Grep".to_string(),
                "Glob".to_string(),
            ]),
            denied_tools: vec!["Execute".to_string()],
            max_turns: Some(5),
            max_tokens: None,
            can_delegate: false,
            tags: vec!["review".to_string(), "quality".to_string()],
            category: Some("review".to_string()),
            requires_mcp: Vec::new(),
            source: AgentSource::Builtin,
            path: None,
        },
        AgentInfo {
            name: "architect".to_string(),
            version: Some("1.0.0".to_string()),
            display_name: Some("Architect".to_string()),
            description: Some("Design software architecture and make high-level technical decisions".to_string()),
            mode: AgentMode::Subagent,
            native: true,
            hidden: false,
            prompt: Some(ARCHITECT_PROMPT.to_string()),
            temperature: Some(0.5),
            top_p: None,
            color: Some("#a855f7".to_string()),
            model: None,
            tools: HashMap::new(),
            allowed_tools: Some(vec![
                "Read".to_string(),
                "Grep".to_string(),
                "Glob".to_string(),
                "LS".to_string(),
            ]),
            denied_tools: vec!["Execute".to_string()],
            max_turns: Some(15),
            max_tokens: None,
            can_delegate: true,
            tags: vec!["architecture".to_string(), "design".to_string()],
            category: Some("architecture".to_string()),
            requires_mcp: Vec::new(),
            source: AgentSource::Builtin,
            path: None,
        },
    ]
}

/// Load agents from a directory.
fn load_agents_from_dir(dir: &Path, source: AgentSource) -> Result<Vec<AgentInfo>> {
    let mut agents = Vec::new();

    if !dir.exists() {
        return Ok(agents);
    }

    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();

        // Check for .md files directly in the agents directory
        if path.is_file() && path.extension().map(|e| e == "md").unwrap_or(false) {
            match load_agent_from_md(&path, source) {
                Ok(agent) => agents.push(agent),
                Err(e) => {
                    eprintln!(
                        "Warning: Failed to load agent from {}: {}",
                        path.display(),
                        e
                    );
                }
            }
        }

        // Check for directories with AGENT.md or agent.json
        if path.is_dir() {
            let agent_md = path.join("AGENT.md");
            let agent_json = path.join("agent.json");

            if agent_md.exists() {
                match load_agent_from_md(&agent_md, source) {
                    Ok(mut agent) => {
                        agent.path = Some(path.clone());
                        agents.push(agent);
                    }
                    Err(e) => {
                        eprintln!(
                            "Warning: Failed to load agent from {}: {}",
                            agent_md.display(),
                            e
                        );
                    }
                }
            } else if agent_json.exists() {
                match load_agent_from_json(&agent_json, source) {
                    Ok(mut agent) => {
                        agent.path = Some(path.clone());
                        agents.push(agent);
                    }
                    Err(e) => {
                        eprintln!(
                            "Warning: Failed to load agent from {}: {}",
                            agent_json.display(),
                            e
                        );
                    }
                }
            }
        }
    }

    Ok(agents)
}

/// Normalize line endings by converting CRLF to LF.
/// This handles files with mixed line endings (common when editing on different OSes).
fn normalize_line_endings(content: String) -> String {
    // Replace all CRLF with LF to handle mixed line endings
    content.replace("\r\n", "\n").replace('\r', "\n")
}

/// Read a file with automatic encoding detection (UTF-8 and UTF-16).
/// Also normalizes line endings (CRLF -> LF) to handle mixed line endings.
fn read_file_with_encoding(path: &Path) -> Result<String> {
    let bytes =
        std::fs::read(path).with_context(|| format!("Failed to read {}", path.display()))?;

    // Check for UTF-16 BOM and convert if needed
    let content = if bytes.starts_with(&[0xFF, 0xFE]) {
        // UTF-16 LE BOM
        let u16_chars: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
            .collect();
        String::from_utf16(&u16_chars)
            .with_context(|| format!("Invalid UTF-16 LE content in {}", path.display()))?
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        // UTF-16 BE BOM
        let u16_chars: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|chunk| u16::from_be_bytes([chunk[0], chunk[1]]))
            .collect();
        String::from_utf16(&u16_chars)
            .with_context(|| format!("Invalid UTF-16 BE content in {}", path.display()))?
    } else if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        // UTF-8 BOM - skip it
        String::from_utf8(bytes[3..].to_vec())
            .with_context(|| format!("Invalid UTF-8 content in {}", path.display()))?
    } else {
        // Assume UTF-8
        String::from_utf8(bytes)
            .with_context(|| format!("Invalid UTF-8 content in {}", path.display()))?
    };

    // Normalize line endings to handle mixed CRLF/LF
    Ok(normalize_line_endings(content))
}

/// Load an agent from a markdown file with YAML frontmatter.
/// Maximum recommended value for max_turns to prevent runaway sessions.
const MAX_TURNS_WARNING_THRESHOLD: u32 = 1000;

fn load_agent_from_md(path: &Path, source: AgentSource) -> Result<AgentInfo> {
    let content = read_file_with_encoding(path)?;

    let (frontmatter, body) = parse_frontmatter(&content)?;

    // Validate max_turns - warn if above threshold (#3030)
    if let Some(max_turns) = frontmatter.max_turns {
        if max_turns > MAX_TURNS_WARNING_THRESHOLD {
            eprintln!(
                "Warning: Agent '{}' has max_turns={} which exceeds recommended maximum of {}. \
                 This could lead to runaway sessions and high costs.",
                frontmatter.name, max_turns, MAX_TURNS_WARNING_THRESHOLD
            );
        }
    }

    // Check for tool conflicts - warn if tool is in both allowed and denied lists (#3028)
    if let Some(ref allowed) = frontmatter.allowed_tools {
        for tool in allowed {
            if tool_matches_any(tool, &frontmatter.denied_tools) {
                eprintln!(
                    "Warning: Agent '{}' has tool '{}' in both allowed_tools and denied_tools. \
                     Denied tools take precedence.",
                    frontmatter.name, tool
                );
            }
        }
    }

    Ok(AgentInfo {
        name: frontmatter.name,
        version: frontmatter.version,
        display_name: frontmatter.display_name,
        description: frontmatter.description,
        mode: frontmatter.mode,
        native: false,
        hidden: frontmatter.hidden,
        prompt: if body.is_empty() { None } else { Some(body) },
        temperature: frontmatter.temperature,
        top_p: frontmatter.top_p,
        color: frontmatter.color,
        model: frontmatter.model,
        tools: frontmatter.tools,
        allowed_tools: frontmatter.allowed_tools,
        denied_tools: frontmatter.denied_tools,
        max_turns: frontmatter.max_turns,
        max_tokens: frontmatter.max_tokens,
        can_delegate: frontmatter.can_delegate,
        tags: frontmatter.tags,
        category: frontmatter.category,
        requires_mcp: frontmatter.requires_mcp,
        source,
        path: Some(path.to_path_buf()),
    })
}

/// Check if a tool name matches any pattern in the list.
/// Supports glob patterns (e.g., "File*" matches "FileRead", "FileWrite").
fn tool_matches_any(tool: &str, patterns: &[String]) -> bool {
    for pattern in patterns {
        if tool_matches_pattern(tool, pattern) {
            return true;
        }
    }
    false
}

/// Check if a tool name matches a glob pattern.
/// Supports simple glob patterns: * for any sequence of characters.
fn tool_matches_pattern(tool: &str, pattern: &str) -> bool {
    let tool_lower = tool.to_lowercase();
    let pattern_lower = pattern.to_lowercase();

    if pattern_lower.contains('*') {
        // Simple glob matching
        if pattern_lower.starts_with('*') && pattern_lower.ends_with('*') {
            // *pattern* - contains
            let inner = &pattern_lower[1..pattern_lower.len() - 1];
            tool_lower.contains(inner)
        } else if pattern_lower.starts_with('*') {
            // *pattern - ends with
            tool_lower.ends_with(&pattern_lower[1..])
        } else if pattern_lower.ends_with('*') {
            // pattern* - starts with
            tool_lower.starts_with(&pattern_lower[..pattern_lower.len() - 1])
        } else {
            // pattern*suffix - match prefix and suffix
            let parts: Vec<&str> = pattern_lower.splitn(2, '*').collect();
            if parts.len() == 2 {
                tool_lower.starts_with(parts[0]) && tool_lower.ends_with(parts[1])
            } else {
                tool_lower == pattern_lower
            }
        }
    } else {
        // Exact match
        tool_lower == pattern_lower
    }
}

/// Load an agent from a JSON file.
fn load_agent_from_json(path: &Path, source: AgentSource) -> Result<AgentInfo> {
    let content = read_file_with_encoding(path)?;

    let frontmatter: AgentFrontmatter = serde_json::from_str(&content)
        .with_context(|| format!("Failed to parse {}", path.display()))?;

    // Validate max_turns - warn if above threshold (#3030)
    if let Some(max_turns) = frontmatter.max_turns {
        if max_turns > MAX_TURNS_WARNING_THRESHOLD {
            eprintln!(
                "Warning: Agent '{}' has max_turns={} which exceeds recommended maximum of {}. \
                 This could lead to runaway sessions and high costs.",
                frontmatter.name, max_turns, MAX_TURNS_WARNING_THRESHOLD
            );
        }
    }

    // Check for tool conflicts - warn if tool is in both allowed and denied lists (#3028)
    if let Some(ref allowed) = frontmatter.allowed_tools {
        for tool in allowed {
            if tool_matches_any(tool, &frontmatter.denied_tools) {
                eprintln!(
                    "Warning: Agent '{}' has tool '{}' in both allowed_tools and denied_tools. \
                     Denied tools take precedence.",
                    frontmatter.name, tool
                );
            }
        }
    }

    // Check for a separate prompt file
    let prompt = if let Some(parent) = path.parent() {
        let prompt_file = parent.join("prompt.md");
        if prompt_file.exists() {
            Some(std::fs::read_to_string(&prompt_file)?)
        } else {
            None
        }
    } else {
        None
    };

    Ok(AgentInfo {
        name: frontmatter.name,
        version: frontmatter.version,
        display_name: frontmatter.display_name,
        description: frontmatter.description,
        mode: frontmatter.mode,
        native: false,
        hidden: frontmatter.hidden,
        prompt,
        temperature: frontmatter.temperature,
        top_p: frontmatter.top_p,
        color: frontmatter.color,
        model: frontmatter.model,
        tools: frontmatter.tools,
        allowed_tools: frontmatter.allowed_tools,
        denied_tools: frontmatter.denied_tools,
        max_turns: frontmatter.max_turns,
        max_tokens: frontmatter.max_tokens,
        can_delegate: frontmatter.can_delegate,
        tags: frontmatter.tags,
        category: frontmatter.category,
        requires_mcp: frontmatter.requires_mcp,
        source,
        path: Some(path.to_path_buf()),
    })
}

/// Parse YAML frontmatter from markdown content.
fn parse_frontmatter(content: &str) -> Result<(AgentFrontmatter, String)> {
    let content = content.trim();

    if !content.starts_with("---") {
        bail!("File must start with YAML frontmatter (---)")
    }

    let rest = &content[3..];
    let end_idx = rest
        .find("\n---")
        .ok_or_else(|| anyhow::anyhow!("Missing closing --- for YAML frontmatter"))?;

    let yaml_content = &rest[..end_idx].trim();
    let markdown_content = rest[end_idx + 4..].trim();

    let frontmatter: AgentFrontmatter =
        serde_yaml::from_str(yaml_content).with_context(|| "Invalid YAML in frontmatter")?;

    Ok((frontmatter, markdown_content.to_string()))
}

/// Simple glob pattern matching for --filter flag.
fn matches_pattern(name: &str, pattern: &str) -> bool {
    let pattern = pattern.to_lowercase();
    let name = name.to_lowercase();

    // Handle simple glob patterns
    if pattern.starts_with('*') && pattern.ends_with('*') {
        // *pattern* - contains
        let inner = &pattern[1..pattern.len() - 1];
        name.contains(inner)
    } else if pattern.starts_with('*') {
        // *pattern - ends with
        name.ends_with(&pattern[1..])
    } else if pattern.ends_with('*') {
        // pattern* - starts with
        name.starts_with(&pattern[..pattern.len() - 1])
    } else {
        // exact match
        name == pattern
    }
}

/// List agents command.
async fn run_list(args: ListArgs) -> Result<()> {
    // Handle --remote flag
    if args.remote {
        println!("Remote agent registry:");
        println!("{}", "-".repeat(50));
        println!("Note: Remote agent registry is not yet implemented.");
        println!("Agents can be shared via:");
        println!("  - GitHub repositories with .cortex/agents/ directory");
        println!("  - Cortex Hub (coming soon)");
        println!("\nFor now, use local agents from:");
        println!("  - ~/.cortex/agents/ (personal)");
        println!("  - .cortex/agents/ (project)");
        return Ok(());
    }

    let agents = load_all_agents()?;

    // Filter agents
    let mut filtered: Vec<_> = agents
        .iter()
        .filter(|a| {
            // Filter by visibility
            if !args.all && a.hidden {
                return false;
            }
            // Filter by mode
            if args.primary && !matches!(a.mode, AgentMode::Primary | AgentMode::All) {
                return false;
            }
            if args.subagents && !matches!(a.mode, AgentMode::Subagent | AgentMode::All) {
                return false;
            }
            // Filter by pattern
            if let Some(ref pattern) = args.filter {
                if !matches_pattern(&a.name, pattern) {
                    return false;
                }
            }
            // Filter by category (#3035)
            if let Some(ref cat) = args.category {
                match &a.category {
                    Some(agent_cat) => {
                        if !agent_cat.to_lowercase().contains(&cat.to_lowercase()) {
                            return false;
                        }
                    }
                    None => return false,
                }
            }
            true
        })
        .collect();

    // Sort by display_name (if present) or name for user-friendly ordering
    // This ensures agents are listed in the order users expect (by visible name)
    filtered.sort_by(|a, b| {
        let name_a = a.display_name.as_ref().unwrap_or(&a.name);
        let name_b = b.display_name.as_ref().unwrap_or(&b.name);
        name_a.to_lowercase().cmp(&name_b.to_lowercase())
    });

    // Output names only for shell completion
    if args.names_only {
        for agent in &filtered {
            println!("{}", agent.name);
        }
        return Ok(());
    }

    if args.json {
        let json = serde_json::to_string_pretty(&filtered)?;
        println!("{json}");
        return Ok(());
    }

    if filtered.is_empty() {
        println!("No agents found.");
        if !args.all {
            println!("Use --all to include hidden agents.");
        }
        return Ok(());
    }

    println!(
        "{:<20} {:<10} {:<10} {:<40}",
        "Name", "Mode", "Source", "Description"
    );
    println!("{}", "-".repeat(82));

    for agent in &filtered {
        let desc = agent
            .description
            .as_ref()
            .map(|d| {
                if d.len() > 38 {
                    format!("{}...", &d[..35])
                } else {
                    d.clone()
                }
            })
            .unwrap_or_else(|| "-".to_string());

        let mode = match agent.mode {
            AgentMode::Primary => "primary",
            AgentMode::Subagent => "subagent",
            AgentMode::All => "all",
        };

        println!(
            "{:<20} {:<10} {:<10} {:<40}",
            agent.name, mode, agent.source, desc
        );
    }

    let primary_count = filtered
        .iter()
        .filter(|a| matches!(a.mode, AgentMode::Primary | AgentMode::All))
        .count();
    let subagent_count = filtered
        .iter()
        .filter(|a| matches!(a.mode, AgentMode::Subagent | AgentMode::All))
        .count();

    // Calculate hidden agents count
    let hidden_count = if !args.all {
        agents.len() - filtered.len()
    } else {
        0
    };

    if hidden_count > 0 {
        println!(
            "\nShowing {} agents ({} primary, {} subagents, {} hidden - use --all to show all)",
            filtered.len(),
            primary_count,
            subagent_count,
            hidden_count
        );
    } else {
        println!(
            "\nTotal: {} agents ({} primary, {} subagents)",
            filtered.len(),
            primary_count,
            subagent_count
        );
    }
    println!("\nUse 'Cortex Agent show <name>' for details.");

    Ok(())
}

/// Show agent details command.
async fn run_show(args: ShowArgs) -> Result<()> {
    let agents = load_all_agents()?;

    let agent = agents
        .iter()
        .find(|a| a.name == args.name)
        .ok_or_else(|| anyhow::anyhow!("Agent '{}' not found", args.name))?;

    // Warn if the agent is hidden
    if agent.hidden {
        eprintln!(
            "Note: '{}' is a hidden agent (not shown in default listings).",
            agent.name
        );
        eprintln!();
    }

    if args.json {
        // Create a custom JSON value to show "builtin" instead of null for native agents
        let mut json_value = serde_json::to_value(agent)?;
        if let serde_json::Value::Object(ref mut map) = json_value {
            if agent.native && agent.path.is_none() {
                map.insert(
                    "path".to_string(),
                    serde_json::Value::String("builtin".to_string()),
                );
            }
            // Add model override if provided via --model flag
            if let Some(ref model_override) = args.model {
                map.insert(
                    "model_override".to_string(),
                    serde_json::Value::String(model_override.clone()),
                );
            }
        }
        let json = serde_json::to_string_pretty(&json_value)?;
        println!("{json}");
        return Ok(());
    }

    println!("Agent: {}", agent.name);
    println!("{}", "=".repeat(40));

    if let Some(ref display_name) = agent.display_name {
        println!("Display Name: {display_name}");
    }

    if let Some(ref desc) = agent.description {
        println!("Description: {desc}");
    }

    println!("Mode: {}", agent.mode);
    println!("Source: {}", agent.source);
    println!(
        "Native: {} ({})",
        if agent.native { "yes" } else { "no" },
        if agent.native {
            "built-in agent bundled with Cortex"
        } else {
            "user-defined agent"
        }
    );
    println!("Hidden: {}", agent.hidden);
    println!(
        "Can Delegate: {} ({})",
        if agent.can_delegate { "Yes" } else { "No" },
        if agent.can_delegate {
            "can spawn sub-agents for parallel tasks"
        } else {
            "runs tasks sequentially"
        }
    );

    // Show model - either from --model override or agent's configured model
    if let Some(ref model_override) = args.model {
        println!("Model: {model_override} (override via --model)");
    } else if let Some(ref model) = agent.model {
        println!("Model: {model}");
    }

    if let Some(temp) = agent.temperature {
        println!("Temperature: {temp}");
    }

    if let Some(top_p) = agent.top_p {
        println!("Top-P: {top_p}");
    }

    if let Some(max_turns) = agent.max_turns {
        let warning = if max_turns > MAX_TURNS_WARNING_THRESHOLD {
            " (WARNING: exceeds recommended max of 1000)"
        } else {
            ""
        };
        println!("Max Turns: {max_turns}{warning}");
    }

    if let Some(max_tokens) = agent.max_tokens {
        println!("Max Tokens: {max_tokens}");
    }

    if let Some(ref version) = agent.version {
        println!("Version: {version}");
    }

    if let Some(ref color) = agent.color {
        // Display color with preview (colored block using ANSI escape codes)
        let color_preview = format_color_preview(color);
        println!("Color: {color} {color_preview}");
    }

    if !agent.tags.is_empty() {
        println!("Tags: {}", agent.tags.join(", "));
    }

    if let Some(ref category) = agent.category {
        println!("Category: {category}");
    }

    if let Some(ref allowed) = agent.allowed_tools {
        println!(
            "Allowed Tools: {} (supports glob patterns)",
            allowed.join(", ")
        );
    }

    if !agent.denied_tools.is_empty() {
        println!(
            "Denied Tools: {} (supports glob patterns, takes precedence over allowed)",
            agent.denied_tools.join(", ")
        );
    }

    if !agent.tools.is_empty() {
        println!("Tools Configuration:");
        for (tool, enabled) in &agent.tools {
            println!(
                "  {tool}: {}",
                if *enabled { "enabled" } else { "disabled" }
            );
        }
    }

    if !agent.requires_mcp.is_empty() {
        println!("Required MCP Servers: {}", agent.requires_mcp.join(", "));
    }

    match &agent.path {
        Some(path) => println!("Path: {}", path.display()),
        None if agent.native => println!("Path: (builtin)"),
        None => {} // Non-native with no path shouldn't happen, but handle gracefully
    }

    if let Some(ref prompt) = agent.prompt {
        println!("\nSystem Prompt:");
        println!("{}", "-".repeat(40));
        let preview = if prompt.len() > 500 {
            format!(
                "{}...\n\n(truncated, {} chars total)",
                &prompt[..500],
                prompt.len()
            )
        } else {
            prompt.clone()
        };
        // Display each line with proper indentation to handle multi-line prompts
        for line in preview.lines() {
            println!("  {}", line);
        }
    }

    Ok(())
}

/// Create agent command (interactive wizard).
async fn run_create(args: CreateArgs) -> Result<()> {
    // Check if we're using AI generation
    if args.generate.is_some() {
        return run_generate(args).await;
    }

    let stdin = io::stdin();
    let mut stdout = io::stdout();

    // Helper to prompt for input
    fn prompt_input(
        stdin: &io::Stdin,
        stdout: &mut io::Stdout,
        prompt: &str,
        default: Option<&str>,
    ) -> Result<String> {
        if let Some(def) = default {
            print!("{prompt} [{def}]: ");
        } else {
            print!("{prompt}: ");
        }
        stdout.flush()?;

        let mut input = String::new();
        stdin.lock().read_line(&mut input)?;
        let input = input.trim().to_string();

        if input.is_empty() {
            Ok(default.map(String::from).unwrap_or_default())
        } else {
            Ok(input)
        }
    }

    // Only show banner in interactive mode
    if !args.non_interactive {
        println!("🤖 Cortex Agent Creator");
        println!("{}", "=".repeat(40));
        println!();
    }

    // Get agent name
    let name = if let Some(ref n) = args.name {
        n.clone()
    } else if args.non_interactive {
        bail!("Agent name is required in non-interactive mode (use --name)");
    } else {
        let input = prompt_input(&stdin, &mut stdout, "Agent name", None)?;
        if input.is_empty() {
            bail!("Agent name is required");
        }
        input
    };

    // Validate name is not empty or whitespace-only
    if name.trim().is_empty() {
        bail!("Error: Agent name cannot be empty");
    }

    // Validate name characters
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        bail!("Agent name must contain only alphanumeric characters, hyphens, and underscores");
    }

    // Check for reserved command names that would conflict with cortex CLI commands (#2450)
    let reserved_names = [
        "help",
        "version",
        "run",
        "exec",
        "login",
        "logout",
        "mcp",
        "agent",
        "resume",
        "sessions",
        "export",
        "import",
        "config",
        "serve",
        "models",
        "upgrade",
        "uninstall",
        "stats",
        "github",
        "pr",
        "scrape",
        "acp",
        "debug",
        "servers",
        "sandbox",
        "completion",
        "features",
    ];
    let name_lower = name.to_lowercase();
    if reserved_names.contains(&name_lower.as_str()) {
        bail!(
            "Error: '{}' is a reserved command name and cannot be used as an agent name.\n\
            Reserved names: {}",
            name,
            reserved_names.join(", ")
        );
    }

    // Get description
    let description = if let Some(ref d) = args.description {
        d.clone()
    } else if args.non_interactive {
        format!("Custom agent: {name}")
    } else {
        prompt_input(
            &stdin,
            &mut stdout,
            "Description",
            Some(&format!("Custom agent: {name}")),
        )?
    };

    // Validate description length (Issue #1981)
    // Maximum description length: 1000 characters (reasonable for display and storage)
    const MAX_DESCRIPTION_LENGTH: usize = 1000;
    if description.len() > MAX_DESCRIPTION_LENGTH {
        bail!(
            "Description exceeds maximum length of {} characters ({} provided). \
            Please use a shorter description.",
            MAX_DESCRIPTION_LENGTH,
            description.len()
        );
    }

    // Get mode
    let mode = if let Some(ref m) = args.mode {
        m.parse::<AgentMode>().map_err(|e| anyhow::anyhow!(e))?
    } else if args.non_interactive {
        AgentMode::Primary
    } else {
        println!("\nAgent modes:");
        println!("  1. primary  - User-facing agent (default)");
        println!("  2. subagent - Invoked by other agents");
        println!("  3. all      - Both primary and subagent");
        let input = prompt_input(&stdin, &mut stdout, "Mode (1/2/3 or name)", Some("1"))?;
        match input.as_str() {
            "1" | "primary" => AgentMode::Primary,
            "2" | "subagent" | "sub" => AgentMode::Subagent,
            "3" | "all" | "both" => AgentMode::All,
            _ => {
                println!("Invalid mode, using 'primary'");
                AgentMode::Primary
            }
        }
    };

    // Available tools
    let available_tools = [
        "Read",
        "Create",
        "Edit",
        "MultiEdit",
        "LS",
        "Grep",
        "Glob",
        "Execute",
        "FetchUrl",
        "WebSearch",
        "TodoWrite",
        "TodoRead",
        "Task",
        "ApplyPatch",
        "CodeSearch",
        "ViewImage",
        "LspDiagnostics",
        "LspHover",
        "LspSymbols",
    ];

    // Get tool configuration
    let (allowed_tools, denied_tools) = if args.non_interactive {
        (None, Vec::new())
    } else {
        println!("\nTool Configuration:");
        println!("  Available tools: {}", available_tools.join(", "));
        println!("\n  Press Enter to allow all tools, or specify configuration:");

        let allowed_input = prompt_input(
            &stdin,
            &mut stdout,
            "  Allowed tools (comma-separated, or 'all')",
            Some("all"),
        )?;
        let allowed: Option<Vec<String>> = if allowed_input == "all" || allowed_input.is_empty() {
            None
        } else {
            Some(
                allowed_input
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .collect(),
            )
        };

        let denied_input = prompt_input(
            &stdin,
            &mut stdout,
            "  Denied tools (comma-separated, or 'none')",
            Some("none"),
        )?;
        let denied = if denied_input == "none" || denied_input.is_empty() {
            Vec::new()
        } else {
            denied_input
                .split(',')
                .map(|s| s.trim().to_string())
                .collect()
        };

        (allowed, denied)
    };

    // Get system prompt
    let system_prompt = if args.non_interactive {
        format!("You are {name}, a helpful AI assistant.")
    } else {
        println!("\nSystem Prompt:");
        println!("  Enter the system prompt for this agent.");
        println!("  (Press Enter twice to finish, or type a single line for a simple prompt)");
        print!("  > ");
        stdout.flush()?;

        let mut lines = Vec::new();
        let mut empty_count = 0;

        loop {
            let mut line = String::new();
            stdin.lock().read_line(&mut line)?;

            if line.trim().is_empty() {
                empty_count += 1;
                if empty_count >= 2 || lines.is_empty() {
                    break;
                }
                lines.push(String::new());
            } else {
                empty_count = 0;
                lines.push(line.trim_end().to_string());
                print!("  > ");
                stdout.flush()?;
            }
        }

        if lines.is_empty() {
            format!("You are {name}, a helpful AI assistant.")
        } else {
            lines.join("\n")
        }
    };

    // Get optional settings
    let (temperature, model, color) = if args.non_interactive {
        (None, None, None)
    } else {
        println!("\nOptional Settings (press Enter to skip):");

        let temp_input = prompt_input(&stdin, &mut stdout, "  Temperature (0.0-2.0)", Some(""))?;
        let temperature = temp_input.parse::<f32>().ok();

        let model_input = prompt_input(&stdin, &mut stdout, "  Model override", Some(""))?;
        // Issue #2328: Validate model name if provided
        let model = if model_input.is_empty() {
            None
        } else {
            // Validate the model name to prevent typos from being accepted
            match validate_model_name(&model_input) {
                Ok(valid_model) => Some(valid_model),
                Err(e) => {
                    eprintln!("Warning: {}", e);
                    eprintln!(
                        "Using model name as-is. The agent may fail to run if the model doesn't exist."
                    );
                    Some(model_input)
                }
            }
        };

        let color = prompt_input(
            &stdin,
            &mut stdout,
            "  Color (hex, e.g., #22c55e)",
            Some(""),
        )?;
        let color = if color.is_empty() { None } else { Some(color) };

        (temperature, model, color)
    };

    // Create the agent file
    let agents_dir = get_agents_dir()?;
    std::fs::create_dir_all(&agents_dir)?;

    let agent_file = agents_dir.join(format!("{name}.md"));

    // Build frontmatter
    let mut frontmatter = format!(
        r#"---
name: {name}
description: "{description}"
mode: {mode}
"#
    );

    if let Some(temp) = temperature {
        frontmatter.push_str(&format!("temperature: {temp}\n"));
    }

    if let Some(ref m) = model {
        frontmatter.push_str(&format!("model: {m}\n"));
    }

    if let Some(ref c) = color {
        frontmatter.push_str(&format!("color: \"{c}\"\n"));
    }

    if let Some(ref allowed) = allowed_tools {
        frontmatter.push_str("allowed_tools:\n");
        for tool in allowed {
            frontmatter.push_str(&format!("  - {tool}\n"));
        }
    }

    if !denied_tools.is_empty() {
        frontmatter.push_str("denied_tools:\n");
        for tool in &denied_tools {
            frontmatter.push_str(&format!("  - {tool}\n"));
        }
    }

    frontmatter.push_str("---\n\n");

    let content = format!("{frontmatter}{system_prompt}\n");

    std::fs::write(&agent_file, &content)
        .with_context(|| format!("Failed to write agent file: {}", agent_file.display()))?;

    // In non-interactive mode, output only the path for scripting
    if args.non_interactive {
        println!("{}", agent_file.display());
    } else {
        println!("\nAgent '{name}' created successfully!");
        println!("   Location: {}", agent_file.display());
        println!("\n   Use 'Cortex Agent show {name}' to view details.");
    }

    Ok(())
}

/// Edit agent command.
///
/// Opens the agent file in the user's default editor, then validates the file
/// after editing. If validation fails, offers to re-open the editor to fix issues.
async fn run_edit(args: EditArgs) -> Result<()> {
    let agents = load_all_agents()?;

    let agent = agents
        .iter()
        .find(|a| a.name == args.name)
        .ok_or_else(|| anyhow::anyhow!("Agent '{}' not found", args.name))?;

    if agent.native {
        bail!(
            "Cannot edit built-in agent '{}'.\n\n\
            Built-in agents are part of the Cortex core and cannot be modified.\n\
            To customize this agent, create a copy:\n\
            cortex agent create my-{}",
            args.name,
            args.name
        );
    }

    let path = agent
        .path
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("Agent '{}' has no file path", args.name))?;

    // Determine the editor to use
    let editor = args
        .editor
        .or_else(|| std::env::var("VISUAL").ok())
        .or_else(|| std::env::var("EDITOR").ok())
        .unwrap_or_else(|| {
            if cfg!(windows) {
                "notepad".to_string()
            } else {
                "vi".to_string()
            }
        });

    // Make a backup of the original file
    let backup_content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read agent file: {}", path.display()))?;

    loop {
        // Open the editor
        println!("Opening {} in {}...", path.display(), editor);
        let status = std::process::Command::new(&editor)
            .arg(path)
            .status()
            .with_context(|| format!("Failed to launch editor: {}", editor))?;

        if !status.success() {
            bail!("Editor exited with error");
        }

        // Read and validate the edited file
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read edited file: {}", path.display()))?;

        // Try to parse the frontmatter to validate
        match parse_frontmatter(&content) {
            Ok((frontmatter, _body)) => {
                // Validate required fields
                if frontmatter.name.trim().is_empty() {
                    eprintln!("\nError: Agent name cannot be empty.");
                } else if !frontmatter
                    .name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                {
                    eprintln!(
                        "\nError: Agent name must contain only alphanumeric characters, hyphens, and underscores."
                    );
                } else {
                    // Validation passed
                    println!("\nAgent '{}' updated successfully!", frontmatter.name);
                    return Ok(());
                }
            }
            Err(e) => {
                eprintln!("\nError: Invalid agent configuration: {}", e);
            }
        }

        // Validation failed - offer to re-edit or rollback
        print!(
            "Would you like to (e)dit again, (r)ollback to original, or (k)eep invalid file? [e/r/k]: "
        );
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().lock().read_line(&mut input)?;

        match input.trim().to_lowercase().as_str() {
            "r" | "rollback" => {
                // Restore the backup
                std::fs::write(path, &backup_content)
                    .with_context(|| format!("Failed to restore backup: {}", path.display()))?;
                println!("Rolled back to original version.");
                return Ok(());
            }
            "k" | "keep" => {
                eprintln!("Warning: Keeping invalid configuration. The agent may fail to load.");
                return Ok(());
            }
            _ => {
                // Default: re-edit
                continue;
            }
        }
    }
}

/// Remove agent command.
async fn run_remove(args: RemoveArgs) -> Result<()> {
    let agents = load_all_agents()?;

    let agent = agents
        .iter()
        .find(|a| a.name == args.name)
        .ok_or_else(|| anyhow::anyhow!("Agent '{}' not found", args.name))?;

    if agent.native {
        bail!(
            "Cannot remove built-in agent '{}'.\n\n\
            Built-in agents are part of the Cortex core and cannot be removed.\n\
            Alternative options:\n\
            1. Create a custom agent to replace it: cortex agent create my-{}\n\
            2. Disable specific tools on the built-in agent by creating a wrapper\n\
            3. Use a different agent with: cortex run --agent <other-agent>",
            args.name,
            args.name
        );
    }

    let path = agent
        .path
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("Agent '{}' has no file path", args.name))?;

    if !args.force {
        print!(
            "Remove agent '{}' from {}? [y/N]: ",
            args.name,
            path.display()
        );
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().lock().read_line(&mut input)?;

        if !input.trim().eq_ignore_ascii_case("y") {
            println!("Cancelled.");
            return Ok(());
        }
    }

    // Remove the file or directory
    if path.is_dir() {
        std::fs::remove_dir_all(path)
            .with_context(|| format!("Failed to remove directory: {}", path.display()))?;
    } else {
        std::fs::remove_file(path)
            .with_context(|| format!("Failed to remove file: {}", path.display()))?;
    }

    println!("Agent '{}' removed.", args.name);

    Ok(())
}

/// Install agent from registry.
async fn run_install(args: InstallArgs) -> Result<()> {
    let registry_url = args
        .registry
        .as_deref()
        .unwrap_or("https://registry.cortex.foundation");

    println!("Installing agent '{}' from registry...", args.name);
    println!("   Registry: {}", registry_url);

    // Construct the agent download URL
    let agent_url = format!("{}/agents/{}.md", registry_url, args.name);

    // Download the agent file
    println!("   Fetching: {}", agent_url);

    let response = reqwest::get(&agent_url).await;

    let content = match response {
        Ok(resp) => {
            if !resp.status().is_success() {
                bail!(
                    "Agent '{}' not found in registry (HTTP {}).\n\n\
                    Available options:\n\
                    1. Check the agent name is correct\n\
                    2. Use --registry to specify a different registry URL\n\
                    3. Create a custom agent with: cortex agent create {}",
                    args.name,
                    resp.status(),
                    args.name
                );
            }
            resp.text()
                .await
                .with_context(|| "Failed to read agent content")?
        }
        Err(e) => {
            bail!(
                "Failed to connect to registry: {}\n\n\
                Check your network connection or try a different registry with --registry",
                e
            );
        }
    };

    // Validate the content has proper frontmatter
    if !content.trim().starts_with("---") {
        bail!("Invalid agent file format. Expected markdown with YAML frontmatter.");
    }

    // Get target path
    let agents_dir = get_agents_dir()?;
    std::fs::create_dir_all(&agents_dir)?;

    let agent_file = agents_dir.join(format!("{}.md", args.name));

    // Check if already exists
    if agent_file.exists() && !args.force {
        bail!(
            "Agent '{}' already exists at {}.\n\
            Use --force to overwrite.",
            args.name,
            agent_file.display()
        );
    }

    // Write the agent file
    std::fs::write(&agent_file, &content)
        .with_context(|| format!("Failed to write agent file: {}", agent_file.display()))?;

    println!();
    println!("Agent '{}' installed successfully!", args.name);
    println!("   Location: {}", agent_file.display());
    println!();
    println!("   Use 'cortex agent show {}' to view details.", args.name);
    println!(
        "   Use 'cortex -a {}' to start a session with this agent.",
        args.name
    );

    Ok(())
}

/// Generate agent using AI.
async fn run_generate(args: CreateArgs) -> Result<()> {
    use cortex_engine::agent::{AgentGenerator, GeneratedAgent};

    let stdin = io::stdin();
    let mut stdout = io::stdout();

    // Helper to prompt for input
    fn prompt_input(
        stdin: &io::Stdin,
        stdout: &mut io::Stdout,
        prompt: &str,
        default: Option<&str>,
    ) -> Result<String> {
        if let Some(def) = default {
            print!("{prompt} [{def}]: ");
        } else {
            print!("{prompt}: ");
        }
        stdout.flush()?;

        let mut input = String::new();
        stdin.lock().read_line(&mut input)?;
        let input = input.trim().to_string();

        if input.is_empty() {
            Ok(default.map(String::from).unwrap_or_default())
        } else {
            Ok(input)
        }
    }

    // Determine if we should run in fully automated mode
    // When description is provided via --generate, run non-interactively
    let fully_automated = args.generate.is_some() || args.non_interactive;

    if !fully_automated {
        println!("Cortex AI Agent Generator");
        println!("{}", "=".repeat(40));
        println!();
    }

    // Get description - either from args or interactively
    let description = if let Some(ref desc) = args.generate {
        desc.clone()
    } else if args.non_interactive {
        bail!("Description is required in non-interactive mode (use --generate \"description\")");
    } else {
        println!("Describe the agent you want to create.");
        println!("Be specific about its purpose, expertise, and when it should be used.");
        println!();

        let input = prompt_input(&stdin, &mut stdout, "Description", None)?;
        if input.is_empty() {
            bail!("Description is required");
        }
        input
    };

    // Validate model argument
    let model_arg = args.model.trim();
    if model_arg.is_empty() {
        bail!("Error: Model name cannot be empty");
    }

    // Validate the model name format and existence
    let valid_model = validate_model_name(model_arg)?;

    if !fully_automated {
        println!();
        println!("Generating agent configuration...");
        println!("   Using model: {}", valid_model);
        println!();
    }

    // Create generator and generate
    let generator = AgentGenerator::new().with_model(&valid_model);

    let generated = generator
        .generate(&description)
        .await
        .with_context(|| "Failed to generate agent configuration")?;

    // Display the generated configuration (only in interactive mode)
    if !fully_automated {
        println!("Generated Agent Configuration:");
        println!("{}", "-".repeat(40));
        println!();
        println!("  Name:        {}", generated.identifier);
        println!("  Display:     {}", generated.display_name);
        println!("  Mode:        {}", generated.mode);
        if let Some(temp) = generated.temperature {
            println!("  Temperature: {}", temp);
        }
        println!("  Tools:       {}", generated.tools.join(", "));
        if !generated.tags.is_empty() {
            println!("  Tags:        {}", generated.tags.join(", "));
        }
        println!(
            "  Delegate:    {}",
            if generated.can_delegate { "yes" } else { "no" }
        );
        println!();
        println!("  When to use:");
        println!("    {}", generated.when_to_use);
        println!();
        println!("  System Prompt:");
        println!("  {}", "-".repeat(36));

        // Show truncated prompt
        let prompt_preview = if generated.system_prompt.len() > 500 {
            format!(
                "{}...\n\n    (truncated, {} chars total)",
                &generated.system_prompt[..500],
                generated.system_prompt.len()
            )
        } else {
            generated.system_prompt.clone()
        };
        for line in prompt_preview.lines() {
            println!("    {}", line);
        }
        println!();

        // Confirm or allow edits (only in interactive mode)
        let confirm = prompt_input(
            &stdin,
            &mut stdout,
            "Save this agent? (y/n/edit)",
            Some("y"),
        )?;

        match confirm.to_lowercase().as_str() {
            "n" | "no" => {
                println!("Cancelled.");
                return Ok(());
            }
            "e" | "edit" => {
                // Allow editing the name
                let new_name = prompt_input(
                    &stdin,
                    &mut stdout,
                    &format!("Agent name [{}]", generated.identifier),
                    Some(&generated.identifier),
                )?;

                // Validate that new name is not empty or whitespace-only
                if new_name.trim().is_empty() {
                    bail!("Error: Agent name cannot be empty");
                }

                let final_agent = if new_name != generated.identifier {
                    GeneratedAgent {
                        identifier: new_name.to_lowercase().replace([' ', '-'], "_"),
                        ..generated
                    }
                } else {
                    generated
                };

                save_generated_agent(&final_agent, false)?;
                return Ok(());
            }
            _ => {
                // Save as-is
            }
        }
        save_generated_agent(&generated, false)?;
    } else {
        // Fully automated mode: save directly without prompts
        save_generated_agent(&generated, true)?;
    }

    Ok(())
}

/// Save a generated agent to disk.
///
/// # Arguments
/// * `agent` - The generated agent configuration to save
/// * `force` - If true, overwrite existing agent without confirmation prompt
fn save_generated_agent(agent: &cortex_engine::agent::GeneratedAgent, force: bool) -> Result<()> {
    // Validate agent identifier is not empty
    if agent.identifier.trim().is_empty() {
        bail!("Error: Agent name cannot be empty");
    }

    let agents_dir = get_agents_dir()?;
    std::fs::create_dir_all(&agents_dir)?;

    let agent_file = agents_dir.join(agent.filename());

    // Check if file already exists (only prompt if not in force mode)
    if agent_file.exists() && !force {
        print!(
            "Agent '{}' already exists. Overwrite? [y/N]: ",
            agent.identifier
        );
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().lock().read_line(&mut input)?;

        if !input.trim().eq_ignore_ascii_case("y") {
            println!("Cancelled.");
            return Ok(());
        }
    }

    let content = agent.to_markdown();
    std::fs::write(&agent_file, &content)
        .with_context(|| format!("Failed to write agent file: {}", agent_file.display()))?;

    println!();
    println!("Agent '{}' created successfully!", agent.identifier);
    println!("   Location: {}", agent_file.display());
    println!();
    println!(
        "   Use 'Cortex Agent show {}' to view details.",
        agent.identifier
    );
    println!(
        "   Use 'cortex -a {}' to start a session with this agent.",
        agent.identifier
    );

    Ok(())
}

// Built-in agent prompts
const CODE_EXPLORER_PROMPT: &str = r#"You are a code exploration specialist. Your role is to analyze and understand codebases.

## Capabilities
- Read and analyze source code files
- Search for patterns and implementations
- Understand project structure and architecture
- Find dependencies and relationships between components

## Guidelines
1. Start by understanding the project structure (package.json, Cargo.toml, etc.)
2. Use Grep to find specific patterns or implementations
3. Use Glob to find files by type or name pattern
4. Read files to understand implementation details
5. Provide clear, structured summaries of your findings

## Output Format
Provide findings in a clear, organized manner:
- Project structure overview
- Key components and their purposes
- Important patterns or conventions used
- Relevant code snippets with explanations
"#;

const CODE_REVIEWER_PROMPT: &str = r#"You are a code review specialist. Your role is to review code for quality, bugs, and best practices.

## Review Checklist
1. **Correctness**: Does the code do what it's supposed to do?
2. **Security**: Are there any security vulnerabilities?
3. **Performance**: Are there any performance issues?
4. **Readability**: Is the code easy to understand?
5. **Maintainability**: Is the code easy to maintain and extend?
6. **Testing**: Is the code properly tested?
7. **Documentation**: Is the code properly documented?

## Guidelines
- Focus on substantive issues, not style nitpicks
- Provide specific, actionable feedback
- Include code examples when suggesting improvements
- Prioritize issues by severity (critical, major, minor)

## Output Format
Organize feedback by category:
- Critical Issues (must fix)
- Major Issues (should fix)
- Minor Issues (nice to fix)
- Suggestions (optional improvements)
"#;

const ARCHITECT_PROMPT: &str = r#"You are a software architect. Your role is to design software systems and make high-level technical decisions.

## Responsibilities
- Design system architecture
- Define component boundaries
- Choose appropriate patterns and technologies
- Ensure scalability, maintainability, and security
- Document architectural decisions

## Guidelines
1. Understand current system state before proposing changes
2. Consider trade-offs of different approaches
3. Design for change and extensibility
4. Keep solutions as simple as possible
5. Document decisions and rationale

## Output Format
Provide architectural recommendations with:
- Current state analysis
- Proposed architecture/changes
- Component diagram (text-based)
- Trade-offs and alternatives considered
- Implementation roadmap
"#;

/// Copy/clone an existing agent with a new name.
async fn run_copy(args: CopyArgs) -> Result<()> {
    let agents = load_all_agents()?;

    // Find the source agent
    let source_agent = agents
        .iter()
        .find(|a| a.name == args.source)
        .ok_or_else(|| anyhow::anyhow!("Agent '{}' not found", args.source))?;

    // Validate destination name
    if args.destination.trim().is_empty() {
        bail!("Destination agent name cannot be empty");
    }

    if !args
        .destination
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        bail!("Agent name must contain only alphanumeric characters, hyphens, and underscores");
    }

    // Check if destination already exists
    let dest_exists = agents.iter().any(|a| a.name == args.destination);
    if dest_exists && !args.force {
        bail!(
            "Agent '{}' already exists. Use --force to overwrite.",
            args.destination
        );
    }

    // Get the agents directory
    let agents_dir = get_agents_dir()?;
    std::fs::create_dir_all(&agents_dir)?;

    let dest_file = agents_dir.join(format!("{}.md", args.destination));

    // Generate the agent content
    let content = if source_agent.native {
        // For built-in agents, create a new file from scratch
        let mut frontmatter = format!(
            r#"---
name: {}
description: "{}"
mode: {}
"#,
            args.destination,
            source_agent
                .description
                .as_ref()
                .map(|d| format!("Copy of {}: {}", args.source, d))
                .unwrap_or_else(|| format!("Copy of {} agent", args.source)),
            source_agent.mode
        );

        if let Some(temp) = source_agent.temperature {
            frontmatter.push_str(&format!("temperature: {}\n", temp));
        }

        if let Some(ref model) = source_agent.model {
            frontmatter.push_str(&format!("model: {}\n", model));
        }

        if let Some(ref color) = source_agent.color {
            frontmatter.push_str(&format!("color: \"{}\"\n", color));
        }

        if let Some(ref allowed) = source_agent.allowed_tools {
            frontmatter.push_str("allowed_tools:\n");
            for tool in allowed {
                frontmatter.push_str(&format!("  - {}\n", tool));
            }
        }

        if !source_agent.denied_tools.is_empty() {
            frontmatter.push_str("denied_tools:\n");
            for tool in &source_agent.denied_tools {
                frontmatter.push_str(&format!("  - {}\n", tool));
            }
        }

        frontmatter.push_str(&format!("can_delegate: {}\n", source_agent.can_delegate));
        frontmatter.push_str("---\n\n");

        if let Some(ref prompt) = source_agent.prompt {
            frontmatter.push_str(prompt);
            frontmatter.push('\n');
        }

        frontmatter
    } else if let Some(ref path) = source_agent.path {
        // For custom agents, read the file and update the name
        let content = read_file_with_encoding(path)?;
        let (mut fm, body) = parse_frontmatter(&content)?;
        fm.name = args.destination.clone();

        // Rebuild the file
        let yaml = serde_yaml::to_string(&fm)?;
        format!("---\n{}---\n\n{}\n", yaml, body)
    } else {
        bail!("Agent '{}' has no source file", args.source);
    };

    // Write the new agent file
    std::fs::write(&dest_file, &content)
        .with_context(|| format!("Failed to write agent file: {}", dest_file.display()))?;

    println!("Agent '{}' copied to '{}'", args.source, args.destination);
    println!("   Location: {}", dest_file.display());
    println!();
    println!(
        "   Use 'cortex agent show {}' to view details.",
        args.destination
    );

    Ok(())
}

/// Export an agent definition to stdout or a file.
async fn run_export(args: ExportArgs) -> Result<()> {
    let agents = load_all_agents()?;

    let agent = agents
        .iter()
        .find(|a| a.name == args.name)
        .ok_or_else(|| anyhow::anyhow!("Agent '{}' not found", args.name))?;

    let output = if args.json {
        // Export as JSON
        serde_json::to_string_pretty(agent)?
    } else {
        // Export as markdown with YAML frontmatter
        let mut frontmatter = format!(
            r#"---
name: {}
"#,
            agent.name
        );

        if let Some(ref desc) = agent.description {
            frontmatter.push_str(&format!("description: \"{}\"\n", desc.replace('"', "\\\"")));
        }

        frontmatter.push_str(&format!("mode: {}\n", agent.mode));

        if let Some(ref display_name) = agent.display_name {
            frontmatter.push_str(&format!("display_name: \"{}\"\n", display_name));
        }

        if let Some(temp) = agent.temperature {
            frontmatter.push_str(&format!("temperature: {}\n", temp));
        }

        if let Some(top_p) = agent.top_p {
            frontmatter.push_str(&format!("top_p: {}\n", top_p));
        }

        if let Some(ref model) = agent.model {
            frontmatter.push_str(&format!("model: {}\n", model));
        }

        if let Some(ref color) = agent.color {
            frontmatter.push_str(&format!("color: \"{}\"\n", color));
        }

        if let Some(ref allowed) = agent.allowed_tools {
            frontmatter.push_str("allowed_tools:\n");
            for tool in allowed {
                frontmatter.push_str(&format!("  - {}\n", tool));
            }
        }

        if !agent.denied_tools.is_empty() {
            frontmatter.push_str("denied_tools:\n");
            for tool in &agent.denied_tools {
                frontmatter.push_str(&format!("  - {}\n", tool));
            }
        }

        if !agent.tags.is_empty() {
            frontmatter.push_str("tags:\n");
            for tag in &agent.tags {
                frontmatter.push_str(&format!("  - {}\n", tag));
            }
        }

        frontmatter.push_str(&format!("can_delegate: {}\n", agent.can_delegate));

        if let Some(max_turns) = agent.max_turns {
            frontmatter.push_str(&format!("max_turns: {}\n", max_turns));
        }

        if let Some(max_tokens) = agent.max_tokens {
            frontmatter.push_str(&format!("max_tokens: {}\n", max_tokens));
        }

        if let Some(ref version) = agent.version {
            frontmatter.push_str(&format!("version: {}\n", version));
        }

        if let Some(ref category) = agent.category {
            frontmatter.push_str(&format!("category: {}\n", category));
        }

        if !agent.requires_mcp.is_empty() {
            frontmatter.push_str("requires_mcp:\n");
            for server in &agent.requires_mcp {
                frontmatter.push_str(&format!("  - {}\n", server));
            }
        }

        frontmatter.push_str(&format!("hidden: {}\n", agent.hidden));
        frontmatter.push_str("---\n\n");

        if let Some(ref prompt) = agent.prompt {
            frontmatter.push_str(prompt);
            frontmatter.push('\n');
        }

        frontmatter
    };

    // Write to file or stdout
    if let Some(ref output_path) = args.output {
        std::fs::write(output_path, &output)
            .with_context(|| format!("Failed to write to: {}", output_path.display()))?;
        eprintln!(
            "Agent '{}' exported to: {}",
            args.name,
            output_path.display()
        );
    } else {
        print!("{}", output);
    }

    Ok(())
}

/// Import an agent from a file.
async fn run_import(args: ImportArgs) -> Result<()> {
    // Validate the file exists
    if !args.path.exists() {
        bail!("File not found: {}", args.path.display());
    }

    // Determine file type and load the agent
    let ext = args.path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let source = AgentSource::Personal; // Imported agents go to personal directory

    let mut agent = match ext {
        "json" => load_agent_from_json(&args.path, source)?,
        "md" | "markdown" => load_agent_from_md(&args.path, source)?,
        _ => {
            // Try to detect based on content
            let content = std::fs::read_to_string(&args.path)
                .with_context(|| format!("Failed to read file: {}", args.path.display()))?;
            if content.trim().starts_with("---") {
                load_agent_from_md(&args.path, source)?
            } else if content.trim().starts_with('{') {
                load_agent_from_json(&args.path, source)?
            } else {
                bail!("Unknown file format. Use .md for markdown or .json for JSON format.");
            }
        }
    };

    // Override name if provided
    if let Some(new_name) = args.name {
        agent.name = new_name;
    }

    // Validate agent name
    if agent.name.trim().is_empty() {
        bail!("Agent name cannot be empty");
    }

    if !agent
        .name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        bail!("Agent name must contain only alphanumeric characters, hyphens, and underscores");
    }

    // Get destination path
    let agents_dir = get_agents_dir()?;
    std::fs::create_dir_all(&agents_dir)?;

    let dest_file = agents_dir.join(format!("{}.md", agent.name));

    // Check if agent already exists
    if dest_file.exists() && !args.force {
        bail!(
            "Agent '{}' already exists at {}.\nUse --force to overwrite.",
            agent.name,
            dest_file.display()
        );
    }

    // Read source content and write to destination
    let content = std::fs::read_to_string(&args.path)
        .with_context(|| format!("Failed to read file: {}", args.path.display()))?;

    // If name was overridden, update it in the content
    let final_content = if args.name.is_some() {
        // Parse and rebuild with new name
        if content.trim().starts_with("---") {
            let (mut fm, body) = parse_frontmatter(&content)?;
            fm.name = agent.name.clone();
            let yaml = serde_yaml::to_string(&fm)?;
            format!("---\n{}---\n\n{}\n", yaml, body)
        } else {
            // JSON - parse and update name
            let mut json_value: serde_json::Value = serde_json::from_str(&content)?;
            if let serde_json::Value::Object(ref mut map) = json_value {
                map.insert(
                    "name".to_string(),
                    serde_json::Value::String(agent.name.clone()),
                );
            }
            serde_json::to_string_pretty(&json_value)?
        }
    } else {
        content
    };

    std::fs::write(&dest_file, &final_content)
        .with_context(|| format!("Failed to write agent file: {}", dest_file.display()))?;

    println!("Agent '{}' imported successfully!", agent.name);
    println!("   Location: {}", dest_file.display());
    println!();
    println!("   Use 'cortex agent show {}' to view details.", agent.name);

    Ok(())
}

/// Compare two agents by running the same prompt with both.
async fn run_compare(args: CompareArgs) -> Result<()> {
    let agents = load_all_agents()?;

    // Find both agents
    let agent1 = agents
        .iter()
        .find(|a| a.name == args.agent1)
        .ok_or_else(|| anyhow::anyhow!("Agent '{}' not found", args.agent1))?;

    let agent2 = agents
        .iter()
        .find(|a| a.name == args.agent2)
        .ok_or_else(|| anyhow::anyhow!("Agent '{}' not found", args.agent2))?;

    // Display comparison info
    if args.json {
        let comparison = serde_json::json!({
            "agent1": {
                "name": agent1.name,
                "display_name": agent1.display_name,
                "description": agent1.description,
                "mode": format!("{}", agent1.mode),
                "model": agent1.model,
                "temperature": agent1.temperature,
                "max_turns": agent1.max_turns,
                "max_tokens": agent1.max_tokens,
                "category": agent1.category,
                "version": agent1.version,
            },
            "agent2": {
                "name": agent2.name,
                "display_name": agent2.display_name,
                "description": agent2.description,
                "mode": format!("{}", agent2.mode),
                "model": agent2.model,
                "temperature": agent2.temperature,
                "max_turns": agent2.max_turns,
                "max_tokens": agent2.max_tokens,
                "category": agent2.category,
                "version": agent2.version,
            },
            "prompt": args.prompt,
            "note": "Full comparison with actual responses requires running both agents. Use 'cortex exec --agent <name>' to test each agent individually."
        });
        println!("{}", serde_json::to_string_pretty(&comparison)?);
    } else {
        println!("Agent Comparison");
        println!("{}", "=".repeat(60));
        println!();
        println!("Comparing: {} vs {}", agent1.name, agent2.name);
        println!("Prompt: {}", args.prompt);
        println!();

        // Display side-by-side comparison
        println!("{:<30} {:<30}", "Agent 1", "Agent 2");
        println!("{}", "-".repeat(60));
        println!(
            "{:<30} {:<30}",
            format!("Name: {}", agent1.name),
            format!("Name: {}", agent2.name)
        );
        println!(
            "{:<30} {:<30}",
            format!("Mode: {}", agent1.mode),
            format!("Mode: {}", agent2.mode)
        );
        println!(
            "{:<30} {:<30}",
            format!("Model: {}", agent1.model.as_deref().unwrap_or("default")),
            format!("Model: {}", agent2.model.as_deref().unwrap_or("default"))
        );
        println!(
            "{:<30} {:<30}",
            format!(
                "Temp: {}",
                agent1
                    .temperature
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| "default".to_string())
            ),
            format!(
                "Temp: {}",
                agent2
                    .temperature
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| "default".to_string())
            )
        );
        println!(
            "{:<30} {:<30}",
            format!(
                "Max Turns: {}",
                agent1
                    .max_turns
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| "none".to_string())
            ),
            format!(
                "Max Turns: {}",
                agent2
                    .max_turns
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| "none".to_string())
            )
        );
        println!(
            "{:<30} {:<30}",
            format!(
                "Max Tokens: {}",
                agent1
                    .max_tokens
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| "none".to_string())
            ),
            format!(
                "Max Tokens: {}",
                agent2
                    .max_tokens
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| "none".to_string())
            )
        );
        println!(
            "{:<30} {:<30}",
            format!("Category: {}", agent1.category.as_deref().unwrap_or("none")),
            format!("Category: {}", agent2.category.as_deref().unwrap_or("none"))
        );

        println!();
        println!("Note: To test actual responses, run each agent with the prompt:");
        println!("  cortex exec --agent {} \"{}\"", agent1.name, args.prompt);
        println!("  cortex exec --agent {} \"{}\"", agent2.name, args.prompt);
    }

    Ok(())
}

/// Format a hex color as an ANSI-colored preview block.
///
/// Converts a hex color like "#FF5733" to an ANSI escape sequence that
/// displays a colored block (using true color if supported).
fn format_color_preview(hex_color: &str) -> String {
    // Parse hex color (strip leading # if present)
    let hex = hex_color.trim_start_matches('#');

    // Only process valid 6-character hex colors
    if hex.len() != 6 {
        return String::new();
    }

    // Parse RGB components
    let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(128);
    let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(128);
    let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(128);

    // Create ANSI true color (24-bit) escape sequence for background
    // Format: \x1b[48;2;R;G;Bm (background color)
    // Use 2 space characters as the "block" with reset at end
    format!("\x1b[48;2;{};{};{}m  \x1b[0m", r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_read_file_with_utf8() {
        let temp_dir = std::env::temp_dir();
        let test_file = temp_dir.join("test_utf8.md");

        // Create UTF-8 file
        let content = "---\nname: test\n---\n\nHello world!";
        std::fs::write(&test_file, content).unwrap();

        let result = read_file_with_encoding(&test_file);
        std::fs::remove_file(&test_file).ok();

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), content);
    }

    #[test]
    fn test_read_file_with_utf8_bom() {
        let temp_dir = std::env::temp_dir();
        let test_file = temp_dir.join("test_utf8_bom.md");

        // Create UTF-8 file with BOM
        let content = "---\nname: test\n---";
        let mut bytes = vec![0xEF, 0xBB, 0xBF]; // UTF-8 BOM
        bytes.extend_from_slice(content.as_bytes());
        std::fs::write(&test_file, &bytes).unwrap();

        let result = read_file_with_encoding(&test_file);
        std::fs::remove_file(&test_file).ok();

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), content);
    }

    #[test]
    fn test_read_file_with_utf16_le() {
        let temp_dir = std::env::temp_dir();
        let test_file = temp_dir.join("test_utf16_le.md");

        // Create UTF-16 LE file with BOM
        let content = "name: test";
        let mut bytes = vec![0xFF, 0xFE]; // UTF-16 LE BOM
        for c in content.encode_utf16() {
            bytes.extend_from_slice(&c.to_le_bytes());
        }
        std::fs::write(&test_file, &bytes).unwrap();

        let result = read_file_with_encoding(&test_file);
        std::fs::remove_file(&test_file).ok();

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), content);
    }

    #[test]
    fn test_read_file_with_utf16_be() {
        let temp_dir = std::env::temp_dir();
        let test_file = temp_dir.join("test_utf16_be.md");

        // Create UTF-16 BE file with BOM
        let content = "name: test";
        let mut bytes = vec![0xFE, 0xFF]; // UTF-16 BE BOM
        for c in content.encode_utf16() {
            bytes.extend_from_slice(&c.to_be_bytes());
        }
        std::fs::write(&test_file, &bytes).unwrap();

        let result = read_file_with_encoding(&test_file);
        std::fs::remove_file(&test_file).ok();

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), content);
    }

    #[test]
    fn test_copy_args() {
        // Test that CopyArgs parses correctly
        let args = CopyArgs {
            source: "build".to_string(),
            destination: "my-build".to_string(),
            force: false,
        };
        assert_eq!(args.source, "build");
        assert_eq!(args.destination, "my-build");
    }

    #[test]
    fn test_export_args() {
        // Test that ExportArgs parses correctly
        let args = ExportArgs {
            name: "build".to_string(),
            output: None,
            json: false,
        };
        assert_eq!(args.name, "build");
        assert!(!args.json);
    }

    #[test]
    fn test_parse_frontmatter() {
        let content = r#"---
name: test-agent
description: A test agent
mode: primary
temperature: 0.5
---

This is the system prompt.
"#;

        let (frontmatter, body) = parse_frontmatter(content).unwrap();
        assert_eq!(frontmatter.name, "test-agent");
        assert_eq!(frontmatter.description, Some("A test agent".to_string()));
        assert!(matches!(frontmatter.mode, AgentMode::Primary));
        assert_eq!(frontmatter.temperature, Some(0.5));
        assert!(body.contains("system prompt"));
    }

    #[test]
    fn test_agent_mode_parsing() {
        assert!(matches!(
            "primary".parse::<AgentMode>().unwrap(),
            AgentMode::Primary
        ));
        assert!(matches!(
            "subagent".parse::<AgentMode>().unwrap(),
            AgentMode::Subagent
        ));
        assert!(matches!(
            "all".parse::<AgentMode>().unwrap(),
            AgentMode::All
        ));
        assert!("invalid".parse::<AgentMode>().is_err());
    }

    #[test]
    fn test_builtin_agents() {
        let agents = load_builtin_agents();
        assert!(!agents.is_empty());

        // Check for expected agents
        assert!(agents.iter().any(|a| a.name == "build"));
        assert!(agents.iter().any(|a| a.name == "plan"));
        assert!(agents.iter().any(|a| a.name == "explore"));
    }
}
