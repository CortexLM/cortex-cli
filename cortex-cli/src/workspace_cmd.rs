//! Workspace/Project management command for Cortex CLI.
//!
//! Provides workspace management functionality:
//! - Show workspace information
//! - Initialize workspace configuration
//! - Manage workspace settings

use anyhow::{Result, bail};
use clap::Parser;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Workspace CLI command.
#[derive(Debug, Parser)]
pub struct WorkspaceCli {
    #[command(subcommand)]
    pub subcommand: Option<WorkspaceSubcommand>,
}

/// Workspace subcommands.
#[derive(Debug, clap::Subcommand)]
pub enum WorkspaceSubcommand {
    /// Show workspace information
    #[command(visible_alias = "info")]
    Show(WorkspaceShowArgs),

    /// Initialize workspace configuration
    Init(WorkspaceInitArgs),

    /// Set workspace settings
    Set(WorkspaceSetArgs),

    /// Open workspace configuration in editor
    Edit(WorkspaceEditArgs),
}

/// Arguments for workspace show command.
#[derive(Debug, Parser)]
pub struct WorkspaceShowArgs {
    /// Output as JSON
    #[arg(long)]
    pub json: bool,
}

/// Arguments for workspace init command.
#[derive(Debug, Parser)]
pub struct WorkspaceInitArgs {
    /// Force overwrite if config already exists
    #[arg(long, short = 'f')]
    pub force: bool,

    /// Template to use (minimal, default, full)
    #[arg(long, short = 't', default_value = "default")]
    pub template: String,
}

/// Arguments for workspace set command.
#[derive(Debug, Parser)]
pub struct WorkspaceSetArgs {
    /// Configuration key to set
    pub key: String,

    /// Value to set
    pub value: String,
}

/// Arguments for workspace edit command.
#[derive(Debug, Parser)]
pub struct WorkspaceEditArgs {
    /// Editor to use (defaults to $EDITOR or $VISUAL)
    #[arg(long, short = 'e')]
    pub editor: Option<String>,
}

/// Workspace information.
#[derive(Debug, Serialize)]
struct WorkspaceInfo {
    root: PathBuf,
    has_cortex_config: bool,
    has_agents_md: bool,
    has_git: bool,
    config_path: Option<PathBuf>,
    agents_path: Option<PathBuf>,
    project_name: Option<String>,
    settings: Option<WorkspaceSettings>,
}

/// Workspace settings from .cortex/config.toml
#[derive(Debug, Serialize, Deserialize, Default)]
struct WorkspaceSettings {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    sandbox_mode: Option<String>,
    #[serde(default)]
    approval_mode: Option<String>,
}

impl WorkspaceCli {
    /// Run the workspace command.
    pub async fn run(self) -> Result<()> {
        match self.subcommand {
            None => run_show(WorkspaceShowArgs { json: false }).await,
            Some(WorkspaceSubcommand::Show(args)) => run_show(args).await,
            Some(WorkspaceSubcommand::Init(args)) => run_init(args).await,
            Some(WorkspaceSubcommand::Set(args)) => run_set(args).await,
            Some(WorkspaceSubcommand::Edit(args)) => run_edit(args).await,
        }
    }
}

/// Find workspace root by looking for .cortex directory or .git
fn find_workspace_root() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

    let mut current = cwd.clone();
    loop {
        // Check for .cortex directory
        if current.join(".cortex").exists() {
            return current;
        }
        // Check for .git directory (fallback root indicator)
        if current.join(".git").exists() {
            return current;
        }
        // Go up one level
        if let Some(parent) = current.parent() {
            current = parent.to_path_buf();
        } else {
            // Reached filesystem root, return cwd
            return cwd;
        }
    }
}

async fn run_show(args: WorkspaceShowArgs) -> Result<()> {
    let root = find_workspace_root();
    let cortex_dir = root.join(".cortex");
    let config_path = cortex_dir.join("config.toml");
    let agents_path = root.join("AGENTS.md");
    let git_dir = root.join(".git");

    let has_cortex_config = config_path.exists();
    let has_agents_md = agents_path.exists();
    let has_git = git_dir.exists();

    // Get project name from directory name or git remote
    let project_name = root
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_string());

    // Load settings if config exists
    let settings = if has_cortex_config {
        std::fs::read_to_string(&config_path)
            .ok()
            .and_then(|content| toml::from_str(&content).ok())
    } else {
        None
    };

    let info = WorkspaceInfo {
        root: root.clone(),
        has_cortex_config,
        has_agents_md,
        has_git,
        config_path: if has_cortex_config {
            Some(config_path)
        } else {
            None
        },
        agents_path: if has_agents_md {
            Some(agents_path)
        } else {
            None
        },
        project_name,
        settings,
    };

    if args.json {
        println!("{}", serde_json::to_string_pretty(&info)?);
        return Ok(());
    }

    println!("Workspace Information");
    println!("{}", "=".repeat(50));
    println!("  Root:        {}", info.root.display());
    if let Some(ref name) = info.project_name {
        println!("  Project:     {}", name);
    }
    println!();

    println!("Configuration:");
    println!("{}", "-".repeat(40));
    println!(
        "  .cortex/config.toml: {}",
        if info.has_cortex_config {
            "present"
        } else {
            "not found"
        }
    );
    println!(
        "  AGENTS.md:           {}",
        if info.has_agents_md {
            "present"
        } else {
            "not found"
        }
    );
    println!(
        "  Git repository:      {}",
        if info.has_git { "yes" } else { "no" }
    );

    if let Some(ref settings) = info.settings {
        println!();
        println!("Workspace Settings:");
        println!("{}", "-".repeat(40));
        if let Some(ref model) = settings.model {
            println!("  Model:         {}", model);
        }
        if let Some(ref sandbox) = settings.sandbox_mode {
            println!("  Sandbox:       {}", sandbox);
        }
        if let Some(ref approval) = settings.approval_mode {
            println!("  Approval:      {}", approval);
        }
    }

    if !info.has_cortex_config {
        println!();
        println!("Tip: Run 'cortex workspace init' to create workspace configuration.");
    }

    Ok(())
}

async fn run_init(args: WorkspaceInitArgs) -> Result<()> {
    let root = find_workspace_root();
    let cortex_dir = root.join(".cortex");
    let config_path = cortex_dir.join("config.toml");

    if config_path.exists() && !args.force {
        bail!(
            "Workspace configuration already exists at {}.\n\
             Use --force to overwrite.",
            config_path.display()
        );
    }

    // Create .cortex directory
    std::fs::create_dir_all(&cortex_dir)?;

    // Generate config based on template
    let config_content = match args.template.as_str() {
        "minimal" => {
            r#"# Cortex Workspace Configuration (minimal)
# See https://docs.cortex.foundation/config for all options
"#
        }
        "full" => {
            r#"# Cortex Workspace Configuration (full)
# See https://docs.cortex.foundation/config for all options

[model]
# Default model for this workspace
# default = "claude-sonnet-4-20250514"

# Context window configuration
# model_context_window = 128000
# model_auto_compact_token_limit = 100000

[sandbox]
# Sandbox mode for command execution
# mode = "workspace-write"  # Options: read-only, workspace-write, full-access

[approval]
# Approval policy for tool executions
# mode = "on-request"  # Options: ask, medium, low, yolo

[features]
# Feature flags
# web_search = false
# mcp_servers = true

[tools]
# Tool configuration
# enabled = ["read", "write", "execute", "glob", "grep"]
# disabled = []
"#
        }
        _ => {
            // default template
            r#"# Cortex Workspace Configuration
# See https://docs.cortex.foundation/config for all options

[model]
# Default model for this workspace
# default = "claude-sonnet-4-20250514"

[sandbox]
# Sandbox mode: read-only, workspace-write, full-access
# mode = "workspace-write"

[approval]
# Approval policy: ask, medium, low, yolo
# mode = "on-request"
"#
        }
    };

    std::fs::write(&config_path, config_content)?;

    println!("Workspace initialized!");
    println!("  Created: {}", config_path.display());
    println!();
    println!("Edit the config file to customize workspace settings.");
    println!("Run 'cortex workspace edit' to open in your editor.");

    Ok(())
}

async fn run_set(args: WorkspaceSetArgs) -> Result<()> {
    let root = find_workspace_root();
    let cortex_dir = root.join(".cortex");
    let config_path = cortex_dir.join("config.toml");

    // Create .cortex directory if needed
    if !cortex_dir.exists() {
        std::fs::create_dir_all(&cortex_dir)?;
    }

    // Read existing config or create empty
    let content = if config_path.exists() {
        std::fs::read_to_string(&config_path)?
    } else {
        String::new()
    };

    // Parse as TOML
    let mut doc = content
        .parse::<toml_edit::DocumentMut>()
        .unwrap_or_else(|_| toml_edit::DocumentMut::new());

    // Map common keys to their TOML sections
    let (section, actual_key) = match args.key.as_str() {
        "model" | "default_model" => ("model", "default"),
        "sandbox" | "sandbox_mode" => ("sandbox", "mode"),
        "approval" | "approval_mode" => ("approval", "mode"),
        k if k.contains('.') => {
            let parts: Vec<&str> = k.splitn(2, '.').collect();
            (parts[0], parts[1])
        }
        _ => ("", args.key.as_str()),
    };

    if section.is_empty() {
        doc[actual_key] = toml_edit::value(&args.value);
    } else {
        if doc.get(section).is_none() {
            doc[section] = toml_edit::Item::Table(toml_edit::Table::new());
        }
        doc[section][actual_key] = toml_edit::value(&args.value);
    }

    std::fs::write(&config_path, doc.to_string())?;

    println!("Set {} = {}", args.key, args.value);
    println!("Config saved to: {}", config_path.display());

    Ok(())
}

async fn run_edit(args: WorkspaceEditArgs) -> Result<()> {
    let root = find_workspace_root();
    let cortex_dir = root.join(".cortex");
    let config_path = cortex_dir.join("config.toml");

    // Create config if it doesn't exist
    if !config_path.exists() {
        // Initialize with default template
        run_init(WorkspaceInitArgs {
            force: false,
            template: "default".to_string(),
        })
        .await?;
    }

    // Get editor
    let editor = args
        .editor
        .or_else(|| std::env::var("EDITOR").ok())
        .or_else(|| std::env::var("VISUAL").ok())
        .unwrap_or_else(|| {
            if cfg!(windows) {
                "notepad".to_string()
            } else {
                "nano".to_string()
            }
        });

    let status = std::process::Command::new(&editor)
        .arg(&config_path)
        .status()?;

    if !status.success() {
        bail!("Editor exited with an error.");
    }

    println!("Configuration saved.");

    Ok(())
}
