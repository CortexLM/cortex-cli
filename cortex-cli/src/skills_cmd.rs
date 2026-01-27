//! Skills management commands for Cortex CLI.
//!
//! Provides functionality to list, show, and create skills.
//! Skills are modular extensions that add capabilities to the agent.
//!
//! Issue #2978: Add Skills Management Commands

use anyhow::{Context, Result, bail};
use clap::Parser;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Skills CLI.
#[derive(Debug, Parser)]
pub struct SkillsCli {
    #[command(subcommand)]
    pub subcommand: Option<SkillsSubcommand>,
}

/// Skills subcommands.
#[derive(Debug, clap::Subcommand)]
pub enum SkillsSubcommand {
    /// List all available skills
    List(ListSkillsArgs),

    /// Show details of a specific skill
    Show(ShowSkillArgs),

    /// Create a new skill from a template
    Create(CreateSkillArgs),
}

/// Arguments for list command.
#[derive(Debug, Parser)]
pub struct ListSkillsArgs {
    /// Output as JSON
    #[arg(long)]
    pub json: bool,

    /// Show skills from a specific location (personal, project, or all)
    #[arg(long, default_value = "all")]
    pub location: String,
}

/// Arguments for show command.
#[derive(Debug, Parser)]
pub struct ShowSkillArgs {
    /// Name of the skill to show
    pub name: String,

    /// Output as JSON
    #[arg(long)]
    pub json: bool,
}

/// Arguments for create command.
#[derive(Debug, Parser)]
pub struct CreateSkillArgs {
    /// Name of the skill to create
    pub name: String,

    /// Description of the skill
    #[arg(long, short)]
    pub description: Option<String>,

    /// Create in project directory instead of personal
    #[arg(long)]
    pub project: bool,

    /// Force overwrite if skill exists
    #[arg(long, short)]
    pub force: bool,
}

/// Skill definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillDefinition {
    /// Name of the skill
    pub name: String,

    /// Description of the skill
    #[serde(default)]
    pub description: String,

    /// Version of the skill
    #[serde(default)]
    pub version: Option<String>,

    /// Author of the skill
    #[serde(default)]
    pub author: Option<String>,

    /// Commands provided by this skill
    #[serde(default)]
    pub commands: Vec<SkillCommand>,

    /// Prompts provided by this skill
    #[serde(default)]
    pub prompts: Vec<SkillPrompt>,
}

/// Skill command definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillCommand {
    /// Name of the command
    pub name: String,

    /// Description of the command
    #[serde(default)]
    pub description: Option<String>,

    /// Shell command to execute
    #[serde(default)]
    pub command: Option<String>,

    /// Arguments for the command
    #[serde(default)]
    pub args: Vec<String>,
}

/// Skill prompt definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillPrompt {
    /// Name of the prompt
    pub name: String,

    /// Prompt template content
    #[serde(default)]
    pub content: String,
}

/// Skill info for listing.
#[derive(Debug, Clone, Serialize)]
pub struct SkillInfo {
    pub name: String,
    pub description: String,
    pub location: String,
    pub path: PathBuf,
    pub version: Option<String>,
    pub commands_count: usize,
}

impl SkillsCli {
    /// Run the skills command.
    pub async fn run(self) -> Result<()> {
        match self.subcommand {
            Some(SkillsSubcommand::List(args)) => run_list(args).await,
            Some(SkillsSubcommand::Show(args)) => run_show(args).await,
            Some(SkillsSubcommand::Create(args)) => run_create(args).await,
            None => {
                // Default: list all skills
                run_list(ListSkillsArgs {
                    json: false,
                    location: "all".to_string(),
                })
                .await
            }
        }
    }
}

/// Get the cortex home directory.
fn get_cortex_home() -> PathBuf {
    cortex_common::get_cortex_home().unwrap_or_else(|| {
        dirs::home_dir()
            .map(|h| h.join(".cortex"))
            .unwrap_or_else(|| PathBuf::from(".cortex"))
    })
}

/// Get the skills directory paths.
fn get_skills_dirs() -> (PathBuf, Option<PathBuf>) {
    let cortex_home = get_cortex_home();
    let personal_dir = cortex_home.join("skills");

    // Project skills directory
    let project_dir = std::env::current_dir()
        .ok()
        .map(|d| d.join(".cortex").join("skills"));

    (personal_dir, project_dir)
}

/// Find all skills in a directory.
fn find_skills_in_dir(dir: &PathBuf, location: &str) -> Vec<SkillInfo> {
    let mut skills = Vec::new();

    if !dir.exists() {
        return skills;
    }

    // Look for skill files (yaml, yml, toml)
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();

            if ext == "yaml" || ext == "yml" || ext == "toml" {
                if let Ok(content) = std::fs::read_to_string(&path) {
                    let def: Result<SkillDefinition, _> = match ext.as_str() {
                        "yaml" | "yml" => serde_yaml::from_str(&content).map_err(|e| e.to_string()),
                        "toml" => toml::from_str(&content).map_err(|e| e.to_string()),
                        _ => continue,
                    };

                    if let Ok(def) = def {
                        skills.push(SkillInfo {
                            name: def.name.clone(),
                            description: def.description.clone(),
                            location: location.to_string(),
                            path: path.clone(),
                            version: def.version,
                            commands_count: def.commands.len(),
                        });
                    }
                }
            }
        }
    }

    skills
}

/// List skills command.
async fn run_list(args: ListSkillsArgs) -> Result<()> {
    let (personal_dir, project_dir) = get_skills_dirs();
    let mut all_skills = Vec::new();

    // Collect personal skills
    if args.location == "all" || args.location == "personal" {
        let skills = find_skills_in_dir(&personal_dir, "personal");
        all_skills.extend(skills);
    }

    // Collect project skills
    if args.location == "all" || args.location == "project" {
        if let Some(ref project_dir) = project_dir {
            let skills = find_skills_in_dir(project_dir, "project");
            all_skills.extend(skills);
        }
    }

    if args.json {
        let output = serde_json::json!({
            "skills": all_skills,
            "personal_dir": personal_dir,
            "project_dir": project_dir,
        });
        println!("{}", serde_json::to_string_pretty(&output)?);
        return Ok(());
    }

    if all_skills.is_empty() {
        println!("No skills found.");
        println!();
        println!("Skill locations:");
        println!("  Personal: {}", personal_dir.display());
        if let Some(ref project_dir) = project_dir {
            println!("  Project:  {}", project_dir.display());
        }
        println!();
        println!("Use `cortex skills create <name>` to create a new skill.");
        return Ok(());
    }

    println!("Available Skills:");
    println!("{}", "=".repeat(70));
    println!(
        "{:<20} {:<10} {:<8} {}",
        "Name", "Location", "Commands", "Description"
    );
    println!("{}", "-".repeat(70));

    for skill in &all_skills {
        let desc = if skill.description.len() > 30 {
            format!("{}...", &skill.description[..27])
        } else {
            skill.description.clone()
        };
        println!(
            "{:<20} {:<10} {:<8} {}",
            skill.name, skill.location, skill.commands_count, desc
        );
    }

    println!();
    println!(
        "Found {} skill(s). Use `cortex skills show <name>` for details.",
        all_skills.len()
    );

    Ok(())
}

/// Show skill details command.
async fn run_show(args: ShowSkillArgs) -> Result<()> {
    let (personal_dir, project_dir) = get_skills_dirs();

    // Try to find the skill
    let mut skill_path: Option<PathBuf> = None;
    let mut location = "";

    // Check if it's a path
    if PathBuf::from(&args.name).exists() {
        skill_path = Some(PathBuf::from(&args.name));
        location = "file";
    }

    // Check project directory first
    if skill_path.is_none() {
        if let Some(ref project_dir) = project_dir {
            for ext in &["yaml", "yml", "toml"] {
                let path = project_dir.join(format!("{}.{}", &args.name, ext));
                if path.exists() {
                    skill_path = Some(path);
                    location = "project";
                    break;
                }
            }
            // Also check without extension
            if skill_path.is_none() {
                let path = project_dir.join(&args.name);
                if path.exists() {
                    skill_path = Some(path);
                    location = "project";
                }
            }
        }
    }

    // Check personal directory
    if skill_path.is_none() {
        for ext in &["yaml", "yml", "toml"] {
            let path = personal_dir.join(format!("{}.{}", &args.name, ext));
            if path.exists() {
                skill_path = Some(path);
                location = "personal";
                break;
            }
        }
        // Also check without extension
        if skill_path.is_none() {
            let path = personal_dir.join(&args.name);
            if path.exists() {
                skill_path = Some(path);
                location = "personal";
            }
        }
    }

    let skill_path = skill_path.ok_or_else(|| {
        anyhow::anyhow!(
            "Skill '{}' not found. Use `cortex skills list` to see available skills.",
            args.name
        )
    })?;

    let content = std::fs::read_to_string(&skill_path)
        .with_context(|| format!("Failed to read skill file: {}", skill_path.display()))?;

    let ext = skill_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    let def: SkillDefinition = match ext.as_str() {
        "yaml" | "yml" => serde_yaml::from_str(&content)?,
        "toml" => toml::from_str(&content)?,
        _ => bail!("Unknown skill file format. Supported: yaml, yml, toml"),
    };

    if args.json {
        let output = serde_json::json!({
            "skill": def,
            "path": skill_path,
            "location": location,
        });
        println!("{}", serde_json::to_string_pretty(&output)?);
        return Ok(());
    }

    println!("Skill: {}", def.name);
    println!("{}", "=".repeat(50));
    println!("  Description: {}", def.description);
    if let Some(ref version) = def.version {
        println!("  Version:     {}", version);
    }
    if let Some(ref author) = def.author {
        println!("  Author:      {}", author);
    }
    println!("  Location:    {}", location);
    println!("  Path:        {}", skill_path.display());

    if !def.commands.is_empty() {
        println!();
        println!("Commands ({}):", def.commands.len());
        println!("{}", "-".repeat(40));
        for cmd in &def.commands {
            println!("  {}", cmd.name);
            if let Some(ref desc) = cmd.description {
                println!("    {}", desc);
            }
            if let Some(ref command) = cmd.command {
                println!("    Command: {}", command);
            }
        }
    }

    if !def.prompts.is_empty() {
        println!();
        println!("Prompts ({}):", def.prompts.len());
        println!("{}", "-".repeat(40));
        for prompt in &def.prompts {
            println!("  {}", prompt.name);
        }
    }

    Ok(())
}

/// Create a new skill command.
async fn run_create(args: CreateSkillArgs) -> Result<()> {
    let (personal_dir, project_dir) = get_skills_dirs();

    let target_dir = if args.project {
        project_dir.ok_or_else(|| anyhow::anyhow!("Could not determine project directory"))?
    } else {
        personal_dir
    };

    // Create directory if it doesn't exist
    std::fs::create_dir_all(&target_dir).with_context(|| {
        format!(
            "Failed to create skills directory: {}",
            target_dir.display()
        )
    })?;

    let skill_path = target_dir.join(format!("{}.yaml", &args.name));

    if skill_path.exists() && !args.force {
        bail!(
            "Skill '{}' already exists at {}. Use --force to overwrite.",
            args.name,
            skill_path.display()
        );
    }

    let description = args
        .description
        .unwrap_or_else(|| format!("A custom skill: {}", args.name));

    let skill = SkillDefinition {
        name: args.name.clone(),
        description,
        version: Some("0.1.0".to_string()),
        author: None,
        commands: vec![SkillCommand {
            name: "example".to_string(),
            description: Some("An example command".to_string()),
            command: Some("echo 'Hello from skill!'".to_string()),
            args: vec![],
        }],
        prompts: vec![SkillPrompt {
            name: "example-prompt".to_string(),
            content: "This is an example prompt template.".to_string(),
        }],
    };

    let content = serde_yaml::to_string(&skill)?;
    std::fs::write(&skill_path, content)
        .with_context(|| format!("Failed to write skill file: {}", skill_path.display()))?;

    println!("Created skill '{}' at:", args.name);
    println!("  {}", skill_path.display());
    println!();
    println!("Skill file format (YAML):");
    println!("  name: Skill name");
    println!("  description: What the skill does");
    println!("  version: Semantic version (optional)");
    println!("  author: Author name (optional)");
    println!("  commands: List of commands the skill provides");
    println!("  prompts: List of prompt templates");
    println!();
    println!("Edit the file to customize your skill, then use it with:");
    println!("  cortex skills show {}", args.name);

    Ok(())
}
