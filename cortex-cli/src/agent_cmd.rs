//! Agent management CLI commands.
//!
//! Provides commands for managing Cortex Agents:
//! - `Cortex Agent list` - List all available agents
//! - `Cortex Agent create` - Interactive wizard to create a new agent
//! - `Cortex Agent show <name>` - Show agent details

use anyhow::{Context, Result, bail};
use clap::Parser;
use cortex_engine::text_encoding::{Encoding, decode};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

/// Read a file's contents, automatically detecting and handling various text encodings.
///
/// This function reads raw bytes from the file, detects the encoding (including UTF-16),
/// and decodes it to a UTF-8 string. This is more robust than `std::fs::read_to_string`
/// which only handles UTF-8.
fn read_file_with_encoding(path: &Path) -> Result<String> {
    let bytes =
        std::fs::read(path).with_context(|| format!("Failed to read {}", path.display()))?;
    let encoding = Encoding::detect(&bytes);
    decode(&bytes, encoding)
        .map(|cow| cow.into_owned())
        .with_context(|| {
            format!(
                "Failed to decode file '{}' with encoding {}",
                path.display(),
                encoding.name()
            )
        })
}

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
    #[command(
        long_about = "Create a new agent interactively.\n\n\
            This command launches an interactive wizard that guides you through creating \
            a custom agent. You can also use command-line flags to pre-fill values or \
            skip the interactive prompts entirely with --non-interactive.\n\n\
            REQUIRED FIELDS:\n  \
            - name: Unique identifier for the agent (alphanumeric, hyphens, underscores)\n\n\
            OPTIONAL FIELDS (prompted in interactive mode):\n  \
            - description: What this agent does\n  \
            - mode: primary (user-facing), subagent (invoked by others), or all (both)\n  \
            - system_prompt: Instructions that define the agent's behavior\n  \
            - allowed_tools: Which tools the agent can use (default: all)\n  \
            - denied_tools: Which tools the agent cannot use\n  \
            - temperature: Creativity level 0.0-2.0 (lower = more focused)\n  \
            - model: Override the default language model\n  \
            - color: Hex color code for UI display (e.g., #22c55e)",
        after_help = "EXAMPLES:\n    \
            # Interactive mode (recommended for first-time users)\n    \
            cortex agent create\n\n    \
            # Create with name pre-filled\n    \
            cortex agent create --name my-helper\n\n    \
            # Non-interactive with minimal required fields\n    \
            cortex agent create --name my-agent --non-interactive\n\n    \
            # AI-generated agent from description\n    \
            cortex agent create --generate \"A Rust expert focused on memory safety\"\n\n\
            AGENT FILE LOCATION:\n    \
            Agents are saved to ~/.fabric/agents/<name>.md\n\n\
            For more information, see: cortex agent show <name>"
    )]
    Create(CreateArgs),

    /// Remove a user-defined agent.
    Remove(RemoveArgs),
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
}

/// Arguments for show command.
#[derive(Debug, Parser)]
pub struct ShowArgs {
    /// Name of the agent to display.
    pub name: String,

    /// Output as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for create command.
#[derive(Debug, Parser)]
pub struct CreateArgs {
    /// Agent name [REQUIRED in non-interactive mode].
    ///
    /// Unique identifier for the agent. Must contain only alphanumeric
    /// characters, hyphens, and underscores. If not provided, interactive
    /// mode will prompt for it.
    #[arg(short, long)]
    pub name: Option<String>,

    /// Brief description of what this agent does.
    ///
    /// Used in agent listings and help text. Defaults to "Custom agent: <name>".
    #[arg(short, long)]
    pub description: Option<String>,

    /// Agent mode: primary, subagent, or all.
    ///
    /// - primary: User-facing agent, appears in main agent selection
    /// - subagent: Can only be invoked by other agents
    /// - all: Available as both primary and subagent
    #[arg(short, long, value_name = "MODE")]
    pub mode: Option<String>,

    /// Skip interactive prompts and use defaults for optional fields.
    ///
    /// Requires --name to be specified. Uses default values for description,
    /// mode (primary), and system prompt.
    #[arg(long)]
    pub non_interactive: bool,

    /// Generate agent using AI from a natural language description.
    ///
    /// Example: --generate "A Rust expert that helps with memory safety and performance"
    #[arg(short, long, value_name = "DESCRIPTION")]
    pub generate: Option<String>,

    /// Model to use for AI generation.
    #[arg(long, default_value = "gpt-4o")]
    pub model: String,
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

fn default_can_delegate() -> bool {
    true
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
    /// Tools configuration.
    pub tools: HashMap<String, bool>,
    /// Allowed tools.
    pub allowed_tools: Option<Vec<String>>,
    /// Denied tools.
    pub denied_tools: Vec<String>,
    /// Maximum turns.
    pub max_turns: Option<u32>,
    /// Can delegate to sub-agents.
    pub can_delegate: bool,
    /// Tags.
    pub tags: Vec<String>,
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
            AgentSubcommand::Remove(args) => run_remove(args).await,
        }
    }
}

/// Get the agents directory path.
fn get_agents_dir() -> Result<PathBuf> {
    let cortex_home = dirs::home_dir()
        .map(|h| h.join(".cortex"))
        .ok_or_else(|| anyhow::anyhow!("Could not determine home directory"))?;
    Ok(cortex_home.join("agents"))
}

/// Get the project agents directory path.
fn get_project_agents_dir() -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok()?;
    let project_dir = cwd.join(".cortex").join("agents");
    if project_dir.exists() {
        Some(project_dir)
    } else {
        None
    }
}

/// Load all agents from various sources.
///
/// Agents are loaded in order: builtin -> personal -> project.
/// When an agent with the same name exists in multiple sources,
/// the later source takes precedence (project > personal > builtin).
fn load_all_agents() -> Result<Vec<AgentInfo>> {
    let mut agents_map: HashMap<String, AgentInfo> = HashMap::new();

    // Load built-in agents first (lowest priority)
    for agent in load_builtin_agents() {
        agents_map.insert(agent.name.clone(), agent);
    }

    // Load personal agents from ~/.cortex/agents/ (overrides builtin)
    let personal_dir = get_agents_dir()?;
    if personal_dir.exists() {
        for agent in load_agents_from_dir(&personal_dir, AgentSource::Personal)? {
            agents_map.insert(agent.name.clone(), agent);
        }
    }

    // Load project agents from .cortex/agents/ (highest priority, overrides all)
    if let Some(project_dir) = get_project_agents_dir() {
        for agent in load_agents_from_dir(&project_dir, AgentSource::Project)? {
            agents_map.insert(agent.name.clone(), agent);
        }
    }

    Ok(agents_map.into_values().collect())
}

/// Load built-in agents.
fn load_builtin_agents() -> Vec<AgentInfo> {
    vec![
        AgentInfo {
            name: "build".to_string(),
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
            can_delegate: true,
            tags: vec!["development".to_string()],
            source: AgentSource::Builtin,
            path: None,
        },
        AgentInfo {
            name: "plan".to_string(),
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
            can_delegate: false,
            tags: vec!["analysis".to_string(), "read-only".to_string()],
            source: AgentSource::Builtin,
            path: None,
        },
        AgentInfo {
            name: "explore".to_string(),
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
            can_delegate: false,
            tags: vec!["code".to_string(), "analysis".to_string()],
            source: AgentSource::Builtin,
            path: None,
        },
        AgentInfo {
            name: "general".to_string(),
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
            can_delegate: true,
            tags: vec!["general".to_string()],
            source: AgentSource::Builtin,
            path: None,
        },
        AgentInfo {
            name: "code-explorer".to_string(),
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
            can_delegate: false,
            tags: vec!["code".to_string(), "analysis".to_string()],
            source: AgentSource::Builtin,
            path: None,
        },
        AgentInfo {
            name: "code-reviewer".to_string(),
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
            can_delegate: false,
            tags: vec!["review".to_string(), "quality".to_string()],
            source: AgentSource::Builtin,
            path: None,
        },
        AgentInfo {
            name: "architect".to_string(),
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
            can_delegate: true,
            tags: vec!["architecture".to_string(), "design".to_string()],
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

/// Load an agent from a markdown file with YAML frontmatter.
fn load_agent_from_md(path: &Path, source: AgentSource) -> Result<AgentInfo> {
    let content = read_file_with_encoding(path)?;

    let (frontmatter, body) = parse_frontmatter(&content)?;

    Ok(AgentInfo {
        name: frontmatter.name,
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
        can_delegate: frontmatter.can_delegate,
        tags: frontmatter.tags,
        source,
        path: Some(path.to_path_buf()),
    })
}

/// Load an agent from a JSON file.
fn load_agent_from_json(path: &Path, source: AgentSource) -> Result<AgentInfo> {
    let content = read_file_with_encoding(path)?;

    let frontmatter: AgentFrontmatter = serde_json::from_str(&content)
        .with_context(|| format!("Failed to parse {}", path.display()))?;

    // Check for a separate prompt file
    let prompt = if let Some(parent) = path.parent() {
        let prompt_file = parent.join("prompt.md");
        if prompt_file.exists() {
            Some(read_file_with_encoding(&prompt_file)?)
        } else {
            None
        }
    } else {
        None
    };

    Ok(AgentInfo {
        name: frontmatter.name,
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
        can_delegate: frontmatter.can_delegate,
        tags: frontmatter.tags,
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

/// List agents command.
async fn run_list(args: ListArgs) -> Result<()> {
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
            true
        })
        .collect();

    // Sort agents alphabetically by name for deterministic output
    filtered.sort_by(|a, b| a.name.cmp(&b.name));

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

    println!(
        "\nTotal: {} agents ({} primary, {} subagents)",
        filtered.len(),
        primary_count,
        subagent_count
    );
    println!("\nUse 'Cortex Agent show <name>' for details.");

    Ok(())
}

/// Parse a hex color string (e.g., "#22c55e") into RGB components.
fn parse_hex_color(hex: &str) -> Option<(u8, u8, u8)> {
    let hex = hex.trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
}

/// Get a human-readable approximate color name from RGB values.
fn approximate_color_name(r: u8, g: u8, b: u8) -> &'static str {
    // Convert to HSL-like heuristics for color naming
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let lightness = (max as u16 + min as u16) / 2;

    // Check for grayscale colors
    if max - min < 20 {
        return if lightness < 50 {
            "black"
        } else if lightness > 200 {
            "white"
        } else {
            "gray"
        };
    }

    // Determine dominant color
    if r >= g && r >= b {
        if r > 200 && g < 100 && b < 100 {
            "red"
        } else if g > 100 {
            "orange"
        } else if b > 100 {
            "pink"
        } else {
            "red"
        }
    } else if g >= r && g >= b {
        if b > 150 {
            "cyan"
        } else if r > 150 {
            "yellow"
        } else {
            "green"
        }
    } else {
        // Blue dominant
        if r > 150 {
            "purple"
        } else if g > 150 {
            "cyan"
        } else {
            "blue"
        }
    }
}

/// Format a hex color with a visual preview and approximate color name.
fn format_color_with_preview(hex: &str) -> String {
    if let Some((r, g, b)) = parse_hex_color(hex) {
        let color_name = approximate_color_name(r, g, b);
        // Use ANSI true color escape codes: \x1b[48;2;R;G;Bm for background
        // Display a colored block followed by the hex code and color name
        format!("\x1b[48;2;{r};{g};{b}m  \x1b[0m {hex} ({color_name})")
    } else {
        // If parsing fails, just return the hex string
        hex.to_string()
    }
}

/// Show agent details command.
async fn run_show(args: ShowArgs) -> Result<()> {
    let agents = load_all_agents()?;

    let agent = agents
        .iter()
        .find(|a| a.name == args.name)
        .ok_or_else(|| anyhow::anyhow!("Agent '{}' not found", args.name))?;

    if args.json {
        let json = serde_json::to_string_pretty(&agent)?;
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
    println!("Native: {}", agent.native);
    println!("Hidden: {}", agent.hidden);
    println!(
        "Can Delegate: {} (allows spawning sub-agents)",
        if agent.can_delegate { "yes" } else { "no" }
    );

    if let Some(ref model) = agent.model {
        println!("Model: {model}");
    }

    if let Some(temp) = agent.temperature {
        println!("Temperature: {temp}");
    }

    if let Some(top_p) = agent.top_p {
        println!("Top-P: {top_p}");
    }

    if let Some(max_turns) = agent.max_turns {
        println!("Max Turns: {max_turns}");
    }

    if let Some(ref color) = agent.color {
        println!("Color: {}", format_color_with_preview(color));
    }

    if !agent.tags.is_empty() {
        println!("Tags: {}", agent.tags.join(", "));
    }

    if let Some(ref allowed) = agent.allowed_tools {
        println!("Allowed Tools: {}", allowed.join(", "));
    }

    if !agent.denied_tools.is_empty() {
        println!("Denied Tools: {}", agent.denied_tools.join(", "));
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

    if let Some(ref path) = agent.path {
        println!("Path: {}", path.display());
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
        println!("{preview}");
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

    println!("🤖 Cortex Agent Creator");
    println!("{}", "=".repeat(40));
    println!();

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

    // Validate name
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        bail!("Agent name must contain only alphanumeric characters, hyphens, and underscores");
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

        let model = prompt_input(&stdin, &mut stdout, "  Model override", Some(""))?;
        let model = if model.is_empty() { None } else { Some(model) };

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

    println!("\n✅ Agent '{name}' created successfully!");
    println!("   Location: {}", agent_file.display());
    println!("\n   Use 'Cortex Agent show {name}' to view details.");

    Ok(())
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
            "Cannot remove built-in agent '{}'. \
            Tip: You can create a custom version of this agent using \
            'cortex agent create' with similar settings, or copy it to \
            ~/.cortex/agents/ and modify it there.",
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

    println!("✅ Agent '{}' removed.", args.name);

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

    println!("🤖 Cortex AI Agent Generator");
    println!("{}", "=".repeat(40));
    println!();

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

    println!();
    println!("🔄 Generating agent configuration...");
    println!("   Using model: {}", args.model);
    println!();

    // Create generator and generate
    let generator = AgentGenerator::new().with_model(&args.model);

    let generated = generator
        .generate(&description)
        .await
        .with_context(|| "Failed to generate agent configuration")?;

    // Display the generated configuration
    println!("✨ Generated Agent Configuration:");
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

    // Confirm or allow edits
    if !args.non_interactive {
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

                let final_agent = if new_name != generated.identifier {
                    GeneratedAgent {
                        identifier: new_name.to_lowercase().replace([' ', '-'], "_"),
                        ..generated
                    }
                } else {
                    generated
                };

                save_generated_agent(&final_agent)?;
                return Ok(());
            }
            _ => {
                // Save as-is
            }
        }
    }

    save_generated_agent(&generated)?;

    Ok(())
}

/// Save a generated agent to disk.
fn save_generated_agent(agent: &cortex_engine::agent::GeneratedAgent) -> Result<()> {
    let agents_dir = get_agents_dir()?;
    std::fs::create_dir_all(&agents_dir)?;

    let agent_file = agents_dir.join(agent.filename());

    // Check if file already exists
    if agent_file.exists() {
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
    println!("✅ Agent '{}' created successfully!", agent.identifier);
    println!("   Location: {}", agent_file.display());
    println!();
    println!(
        "   Use 'Cortex Agent show {}' to view details.",
        agent.identifier
    );
    println!(
        "   Use 'Cortex -a {}' to start a session with this agent.",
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

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn test_parse_hex_color() {
        // Valid hex colors
        assert_eq!(parse_hex_color("#22c55e"), Some((0x22, 0xc5, 0x5e)));
        assert_eq!(parse_hex_color("#3b82f6"), Some((0x3b, 0x82, 0xf6)));
        assert_eq!(parse_hex_color("#ffffff"), Some((255, 255, 255)));
        assert_eq!(parse_hex_color("#000000"), Some((0, 0, 0)));
        assert_eq!(parse_hex_color("ff0000"), Some((255, 0, 0))); // Without #

        // Invalid hex colors
        assert_eq!(parse_hex_color("#fff"), None); // Too short
        assert_eq!(parse_hex_color("#fffffff"), None); // Too long
        assert_eq!(parse_hex_color(""), None);
    }

    #[test]
    fn test_approximate_color_name() {
        // Green color (#22c55e -> rgb(34, 197, 94))
        assert_eq!(approximate_color_name(34, 197, 94), "green");
        // Blue color (#3b82f6 -> rgb(59, 130, 246))
        assert_eq!(approximate_color_name(59, 130, 246), "blue");
        // Red color
        assert_eq!(approximate_color_name(255, 50, 50), "red");
        // White
        assert_eq!(approximate_color_name(255, 255, 255), "white");
        // Black
        assert_eq!(approximate_color_name(10, 10, 10), "black");
        // Gray
        assert_eq!(approximate_color_name(128, 128, 128), "gray");
    }

    #[test]
    fn test_format_color_with_preview() {
        // Test with valid color
        let result = format_color_with_preview("#22c55e");
        assert!(result.contains("#22c55e"));
        assert!(result.contains("green"));
        assert!(result.contains("\x1b[")); // Contains ANSI escape codes

        // Test with invalid color (should return as-is)
        let result = format_color_with_preview("invalid");
        assert_eq!(result, "invalid");
    }

    #[test]
    fn test_agent_deduplication_by_name() {
        // Simulate the deduplication logic used in load_all_agents()
        let builtin_agent = AgentInfo {
            name: "build".to_string(),
            display_name: Some("Build".to_string()),
            description: Some("Builtin build agent".to_string()),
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
            can_delegate: true,
            tags: vec!["development".to_string()],
            source: AgentSource::Builtin,
            path: None,
        };

        let personal_agent = AgentInfo {
            name: "build".to_string(), // Same name as builtin
            display_name: Some("Custom Build".to_string()),
            description: Some("Personal build agent override".to_string()),
            mode: AgentMode::Primary,
            native: false,
            hidden: false,
            prompt: Some("Custom prompt".to_string()),
            temperature: Some(0.5),
            top_p: None,
            color: Some("#ff0000".to_string()),
            model: None,
            tools: HashMap::new(),
            allowed_tools: None,
            denied_tools: Vec::new(),
            max_turns: None,
            can_delegate: true,
            tags: vec!["custom".to_string()],
            source: AgentSource::Personal,
            path: Some(PathBuf::from("/home/user/.cortex/agents/build.md")),
        };

        // Test deduplication: later source should override earlier
        let mut agents_map: HashMap<String, AgentInfo> = HashMap::new();
        agents_map.insert(builtin_agent.name.clone(), builtin_agent);
        agents_map.insert(personal_agent.name.clone(), personal_agent);

        let agents: Vec<_> = agents_map.into_values().collect();

        // Should have only one agent named "build"
        let build_agents: Vec<_> = agents.iter().filter(|a| a.name == "build").collect();
        assert_eq!(build_agents.len(), 1);

        // The personal agent should have overridden the builtin
        let build = build_agents[0];
        assert_eq!(build.source, AgentSource::Personal);
        assert_eq!(
            build.description,
            Some("Personal build agent override".to_string())
        );
        assert!(!build.native);
    }
}
