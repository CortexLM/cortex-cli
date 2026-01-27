//! Slash commands system for Cortex CLI.
//!
//! Slash commands are user-invoked actions that can be triggered by typing
//! /command in the chat. They provide quick access to common operations
//! and can be extended through plugins.
//!
//! Built-in commands:
//! - /help - Show available commands
//! - /skills - List available skills
//! - /plugins - List installed plugins  
//! - /bug - Report a bug
//! - /clear - Clear conversation history
//! - /compact - Compact conversation context
//! - /undo - Undo last action
//! - /config - Show/edit configuration
//! - /model - Change model
//! - /cost - Show token usage and cost

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

use crate::error::Result;

/// Command argument definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandArg {
    /// Argument name.
    pub name: String,
    /// Description.
    pub description: String,
    /// Whether the argument is required.
    #[serde(default)]
    pub required: bool,
    /// Default value.
    pub default: Option<String>,
    /// Argument type.
    #[serde(default)]
    pub arg_type: ArgType,
}

/// Argument types.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArgType {
    #[default]
    String,
    Number,
    Boolean,
    Path,
    Choice,
}

/// Command metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandMeta {
    /// Command name (without leading /).
    pub name: String,
    /// Aliases for the command.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Brief description.
    pub description: String,
    /// Detailed help text.
    pub help: Option<String>,
    /// Command arguments.
    #[serde(default)]
    pub args: Vec<CommandArg>,
    /// Whether command is hidden from help.
    #[serde(default)]
    pub hidden: bool,
    /// Category for grouping in help.
    pub category: Option<String>,
}

impl CommandMeta {
    /// Create a new command metadata.
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            aliases: Vec::new(),
            description: description.into(),
            help: None,
            args: Vec::new(),
            hidden: false,
            category: None,
        }
    }

    /// Add an alias.
    pub fn alias(mut self, alias: impl Into<String>) -> Self {
        self.aliases.push(alias.into());
        self
    }

    /// Set detailed help.
    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Add a required argument.
    pub fn required_arg(mut self, name: impl Into<String>, desc: impl Into<String>) -> Self {
        self.args.push(CommandArg {
            name: name.into(),
            description: desc.into(),
            required: true,
            default: None,
            arg_type: ArgType::String,
        });
        self
    }

    /// Add an optional argument.
    pub fn optional_arg(mut self, name: impl Into<String>, desc: impl Into<String>) -> Self {
        self.args.push(CommandArg {
            name: name.into(),
            description: desc.into(),
            required: false,
            default: None,
            arg_type: ArgType::String,
        });
        self
    }

    /// Set category.
    pub fn category(mut self, cat: impl Into<String>) -> Self {
        self.category = Some(cat.into());
        self
    }

    /// Mark as hidden.
    pub fn hidden(mut self) -> Self {
        self.hidden = true;
        self
    }
}

/// Parsed command invocation.
#[derive(Debug, Clone)]
pub struct CommandInvocation {
    /// Command name.
    pub name: String,
    /// Positional arguments.
    pub args: Vec<String>,
    /// Named arguments.
    pub named_args: HashMap<String, String>,
    /// Raw input string.
    pub raw: String,
}

impl CommandInvocation {
    /// Parse a command string.
    pub fn parse(input: &str) -> Option<Self> {
        let input = input.trim();

        if !input.starts_with('/') {
            return None;
        }

        let input = &input[1..]; // Remove leading /
        let mut parts = input.split_whitespace();

        let name = parts.next()?.to_string();
        let mut args = Vec::new();
        let mut named_args = HashMap::new();

        for part in parts {
            if let Some(arg) = part.strip_prefix("--") {
                // Named argument: --key=value or --flag
                if let Some((key, value)) = arg.split_once('=') {
                    named_args.insert(key.to_string(), value.to_string());
                } else {
                    named_args.insert(arg.to_string(), "true".to_string());
                }
            } else if part.starts_with('-') && part.len() == 2 {
                // Short flag: -f
                named_args.insert(part[1..].to_string(), "true".to_string());
            } else {
                args.push(part.to_string());
            }
        }

        Some(Self {
            name,
            args,
            named_args,
            raw: input.to_string(),
        })
    }

    /// Get a positional argument.
    pub fn arg(&self, index: usize) -> Option<&str> {
        self.args.get(index).map(std::string::String::as_str)
    }

    /// Get a named argument.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.named_args.get(name).map(std::string::String::as_str)
    }

    /// Check if a flag is set.
    pub fn has_flag(&self, name: &str) -> bool {
        self.named_args.contains_key(name)
    }

    /// Get all arguments as a single string.
    pub fn rest(&self) -> String {
        self.args.join(" ")
    }
}

/// Result of executing a command.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandResult {
    /// Whether the command succeeded.
    pub success: bool,
    /// Output message.
    pub message: Option<String>,
    /// Data output (for structured results).
    pub data: Option<serde_json::Value>,
    /// Whether to continue with normal processing.
    pub continue_processing: bool,
    /// Error message if failed.
    pub error: Option<String>,
}

impl CommandResult {
    /// Create a success result.
    pub fn success(message: impl Into<String>) -> Self {
        Self {
            success: true,
            message: Some(message.into()),
            data: None,
            continue_processing: false,
            error: None,
        }
    }

    /// Create a success result with data.
    pub fn with_data(data: serde_json::Value) -> Self {
        Self {
            success: true,
            message: None,
            data: Some(data),
            continue_processing: false,
            error: None,
        }
    }

    /// Create an error result.
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            success: false,
            message: None,
            data: None,
            continue_processing: false,
            error: Some(message.into()),
        }
    }

    /// Create a result that continues with AI processing.
    pub fn continue_with(message: impl Into<String>) -> Self {
        Self {
            success: true,
            message: Some(message.into()),
            data: None,
            continue_processing: true,
            error: None,
        }
    }

    /// Empty success result.
    pub fn ok() -> Self {
        Self {
            success: true,
            message: None,
            data: None,
            continue_processing: false,
            error: None,
        }
    }
}

/// Command context passed to handlers.
pub struct CommandContext {
    /// Current working directory.
    pub cwd: PathBuf,
    /// Session ID.
    pub session_id: String,
    /// Cortex home directory.
    pub cortex_home: PathBuf,
    /// Current model.
    pub model: String,
    /// Token usage.
    pub token_usage: Option<TokenUsage>,
    /// Skills registry reference.
    pub skills: Option<Arc<crate::skills::SkillRegistry>>,
    /// Plugins registry reference.
    pub plugins: Option<Arc<crate::plugin::PluginRegistry>>,
}

/// Token usage info.
#[derive(Debug, Clone, Default)]
pub struct TokenUsage {
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub total_tokens: i64,
}

/// Command handler trait.
#[async_trait]
pub trait CommandHandler: Send + Sync {
    /// Execute the command.
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        ctx: &CommandContext,
    ) -> Result<CommandResult>;

    /// Get command metadata.
    fn metadata(&self) -> &CommandMeta;
}

/// Command registry.
pub struct CommandRegistry {
    /// Registered commands.
    commands: RwLock<HashMap<String, Arc<dyn CommandHandler>>>,
    /// Alias mappings.
    aliases: RwLock<HashMap<String, String>>,
}

impl CommandRegistry {
    /// Create a new command registry.
    pub fn new() -> Self {
        Self {
            commands: RwLock::new(HashMap::new()),
            aliases: RwLock::new(HashMap::new()),
        }
    }

    /// Create a registry with built-in commands.
    pub fn with_builtins() -> Self {
        let registry = Self::new();

        // Register built-in commands synchronously during construction
        // We'll use a blocking approach since this is initialization
        let commands = registry.commands.blocking_write();
        let aliases = registry.aliases.blocking_write();

        let builtins: Vec<Arc<dyn CommandHandler>> = vec![
            Arc::new(HelpCommand),
            Arc::new(SkillsCommand),
            Arc::new(PluginsCommand),
            Arc::new(DelegatesCommand),
            Arc::new(AgentsCommand),
            Arc::new(AutoCommand),
            Arc::new(SpecCommand),
            Arc::new(ClearCommand),
            Arc::new(CompactCommand),
            Arc::new(UndoCommand),
            Arc::new(ConfigCommand),
            Arc::new(ModelCommand),
            Arc::new(CostCommand),
            Arc::new(BugCommand),
            Arc::new(ExitCommand),
            Arc::new(SessionsCommand),
            Arc::new(ResumeCommand),
            Arc::new(BgProcessCommand),
            Arc::new(IdeCommand),
            Arc::new(RewindCommand),
            Arc::new(InstallGithubAppCommand),
            Arc::new(FavoriteCommand),
            // Phase 2 commands
            Arc::new(ReviewCommand),
            Arc::new(ShareCommand),
            Arc::new(ExperimentalCommand),
            Arc::new(RateLimitsCommand),
            Arc::new(GhostCommand),
            Arc::new(MultiEditCommand),
            Arc::new(DiagnosticsCommand),
            Arc::new(HooksCommand),
            // Custom commands
            Arc::new(CustomCommandsCommand),
        ];

        drop(commands);
        drop(aliases);

        // Re-acquire locks properly for mutation
        for handler in builtins {
            let meta = handler.metadata();
            let name = meta.name.clone();

            registry
                .commands
                .blocking_write()
                .insert(name.clone(), handler.clone());

            for alias in &meta.aliases {
                registry
                    .aliases
                    .blocking_write()
                    .insert(alias.clone(), name.clone());
            }
        }

        registry
    }

    /// Register a command handler.
    pub async fn register(&self, handler: Arc<dyn CommandHandler>) {
        let meta = handler.metadata().clone();
        let name = meta.name.clone();
        let aliases_to_register: Vec<String> = meta.aliases.clone();

        self.commands.write().await.insert(name.clone(), handler);

        for alias in aliases_to_register {
            self.aliases.write().await.insert(alias, name.clone());
        }
    }

    /// Load and register custom commands from the CustomCommandRegistry.
    pub async fn load_custom_commands(
        &self,
        custom_registry: &crate::custom_command::CustomCommandRegistry,
    ) {
        let commands = custom_registry.list().await;

        for cmd in commands {
            let handler: Arc<dyn CommandHandler> = Arc::new(DynamicCustomCommand::new(cmd));
            self.register(handler).await;
        }
    }

    /// Execute a command.
    pub async fn execute(
        &self,
        invocation: &CommandInvocation,
        ctx: &CommandContext,
    ) -> Result<CommandResult> {
        // Resolve alias
        let name = {
            let aliases = self.aliases.read().await;
            aliases
                .get(&invocation.name)
                .cloned()
                .unwrap_or_else(|| invocation.name.clone())
        };

        // Get handler
        let handler = {
            let commands = self.commands.read().await;
            commands.get(&name).cloned()
        };

        match handler {
            Some(h) => h.execute(invocation, ctx).await,
            None => Ok(CommandResult::error(format!(
                "Unknown command: /{}",
                invocation.name
            ))),
        }
    }

    /// Check if input is a command.
    pub fn is_command(input: &str) -> bool {
        input.trim().starts_with('/')
    }

    /// List all commands.
    pub async fn list(&self) -> Vec<CommandMeta> {
        self.commands
            .read()
            .await
            .values()
            .map(|h| h.metadata().clone())
            .filter(|m| !m.hidden)
            .collect()
    }

    /// Get command by name.
    pub async fn get(&self, name: &str) -> Option<Arc<dyn CommandHandler>> {
        let name = {
            let aliases = self.aliases.read().await;
            aliases
                .get(name)
                .cloned()
                .unwrap_or_else(|| name.to_string())
        };

        self.commands.read().await.get(&name).cloned()
    }
}

impl Default for CommandRegistry {
    fn default() -> Self {
        Self::with_builtins()
    }
}

// === Built-in Commands ===

/// Help command.
struct HelpCommand;

#[async_trait]
impl CommandHandler for HelpCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        if let Some(cmd_name) = invocation.arg(0) {
            // Show help for specific command
            Ok(CommandResult::success(format!(
                "Help for /{cmd_name} - Use /help for all commands"
            )))
        } else {
            // Show all commands
            let help = r#"Available Commands:

Navigation & Control:
  /help [command]    - Show help for commands
  /clear            - Clear conversation history
  /compact          - Compact context to save tokens
  /undo             - Undo last action
  /exit, /quit      - Exit Cortex

Information:
  /skills           - List available skills
  /plugins          - List installed plugins
  /model [name]     - Show or change current model
  /cost             - Show token usage and estimated cost
  /config           - Show configuration

Feedback:
  /bug              - Report a bug

Type /help <command> for detailed help on a specific command."#;

            Ok(CommandResult::success(help))
        }
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("help", "Show available commands")
                .alias("h")
                .alias("?")
                .optional_arg("command", "Command to get help for")
                .category("Navigation")
        })
    }
}

/// Skills command.
struct SkillsCommand;

#[async_trait]
impl CommandHandler for SkillsCommand {
    async fn execute(
        &self,
        _invocation: &CommandInvocation,
        ctx: &CommandContext,
    ) -> Result<CommandResult> {
        if let Some(ref skills_registry) = ctx.skills {
            let skills = skills_registry.list().await;

            if skills.is_empty() {
                return Ok(CommandResult::success(
                    "No skills installed.\n\nTo add skills:\n\
                     - .agents/<skill-name>/SKILL.md (project, agent.md format)\n\
                     - .agent/<skill-name>/SKILL.md (project, agent.md format)\n\
                     - .cortex/skills/<skill-name>/SKILL.md (project)\n\
                     - ~/.cortex/skills/<skill-name>/SKILL.md (personal)",
                ));
            }

            let mut output = String::from("Available Skills:\n\n");

            // Group by source
            let mut by_source: HashMap<String, Vec<_>> = HashMap::new();
            for skill in &skills {
                by_source
                    .entry(skill.source.to_string())
                    .or_default()
                    .push(skill);
            }

            for (source, skills) in by_source {
                output.push_str(&format!("{}:\n", source.to_uppercase()));
                for skill in skills {
                    output.push_str(&format!(
                        "  {} - {}\n",
                        skill.metadata.name, skill.metadata.description
                    ));
                }
                output.push('\n');
            }

            Ok(CommandResult::success(output))
        } else {
            Ok(CommandResult::success("Skills system not initialized"))
        }
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("skills", "List available skills").category("Information")
        })
    }
}

/// Plugins command.
struct PluginsCommand;

#[async_trait]
impl CommandHandler for PluginsCommand {
    async fn execute(
        &self,
        _invocation: &CommandInvocation,
        ctx: &CommandContext,
    ) -> Result<CommandResult> {
        if let Some(ref plugins_registry) = ctx.plugins {
            let plugins = plugins_registry.list().await;

            if plugins.is_empty() {
                return Ok(CommandResult::success(
                    "No plugins installed.\n\nTo install plugins, add them to ~/.cortex/plugins/ or .cortex/plugins/",
                ));
            }

            let mut output = String::from("Installed Plugins:\n\n");

            for plugin in plugins {
                let status = if plugin.is_active() {
                    "active"
                } else {
                    "disabled"
                };
                output.push_str(&format!(
                    "  {} v{} [{}] - {}\n",
                    plugin.info.name, plugin.info.version, status, plugin.info.description
                ));
            }

            Ok(CommandResult::success(output))
        } else {
            Ok(CommandResult::success("Plugin system not initialized"))
        }
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("plugins", "List installed plugins")
                .alias("plugin")
                .category("Information")
        })
    }
}

/// Clear command.
struct ClearCommand;

#[async_trait]
impl CommandHandler for ClearCommand {
    async fn execute(
        &self,
        _invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        // This will be handled by the session to clear history
        Ok(CommandResult::with_data(serde_json::json!({
            "action": "clear_history"
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("clear", "Clear conversation history").category("Navigation")
        })
    }
}

/// Compact command.
struct CompactCommand;

#[async_trait]
impl CommandHandler for CompactCommand {
    async fn execute(
        &self,
        _invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        Ok(CommandResult::with_data(serde_json::json!({
            "action": "compact_context"
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("compact", "Compact conversation context to save tokens")
                .category("Navigation")
        })
    }
}

/// Undo command.
struct UndoCommand;

#[async_trait]
impl CommandHandler for UndoCommand {
    async fn execute(
        &self,
        _invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        Ok(CommandResult::with_data(serde_json::json!({
            "action": "undo"
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("undo", "Undo the last action")
                .alias("u")
                .category("Navigation")
        })
    }
}

/// Config command.
struct ConfigCommand;

#[async_trait]
impl CommandHandler for ConfigCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        ctx: &CommandContext,
    ) -> Result<CommandResult> {
        let config_path = ctx.cortex_home.join("config.toml");

        match invocation.arg(0) {
            Some("edit") => Ok(CommandResult::with_data(serde_json::json!({
                "action": "edit_config",
                "path": config_path.to_string_lossy()
            }))),
            Some("permissions") | Some("perms") => {
                Ok(CommandResult::with_data(serde_json::json!({
                    "action": "show_permissions"
                })))
            }
            _ => {
                let output = format!(
                    "Configuration:\n\
                     Model: {}\n\
                     CWD: {}\n\
                     Cortex Home: {}\n\
                     Config File: {}\n\n\
                     Subcommands:\n\
                     /config edit        - Edit configuration file\n\
                     /config permissions - Show permission configuration\n\n\
                     Permission Configuration Example:\n\
                     [permission]\n\
                     edit = \"ask\"            # ask, allow, deny\n\
                     webfetch = \"allow\"\n\
                     doom_loop = \"ask\"\n\
                     external_directory = \"ask\"\n\n\
                     [permission.bash]\n\
                     \"git *\" = \"allow\"       # Pattern-based bash permissions\n\
                     \"npm *\" = \"allow\"\n\
                     \"rm -rf *\" = \"deny\"\n\
                     \"*\" = \"ask\"             # Default for unmatched\n\n\
                     [permission.skill]\n\
                     \"*\" = \"ask\"\n\
                     \"trusted-skill\" = \"allow\"",
                    ctx.model,
                    ctx.cwd.display(),
                    ctx.cortex_home.display(),
                    config_path.display()
                );
                Ok(CommandResult::success(output))
            }
        }
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("config", "Show or edit configuration")
                .optional_arg("action", "Action: edit, permissions")
                .help(
                    "Manage configuration.\n\n\
                     Usage:\n\
                     /config             - Show configuration overview\n\
                     /config edit        - Open config file in editor\n\
                     /config permissions - Show permission settings\n\n\
                     Permission settings control what actions require approval.",
                )
                .category("Information")
        })
    }
}

/// Model command.
struct ModelCommand;

#[async_trait]
impl CommandHandler for ModelCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        ctx: &CommandContext,
    ) -> Result<CommandResult> {
        if let Some(model_name) = invocation.arg(0) {
            Ok(CommandResult::with_data(serde_json::json!({
                "action": "change_model",
                "model": model_name
            })))
        } else {
            Ok(CommandResult::success(format!(
                "Current model: {}",
                ctx.model
            )))
        }
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("model", "Show or change the current model")
                .optional_arg("name", "Model name to switch to")
                .category("Information")
        })
    }
}

/// Cost command.
struct CostCommand;

#[async_trait]
impl CommandHandler for CostCommand {
    async fn execute(
        &self,
        _invocation: &CommandInvocation,
        ctx: &CommandContext,
    ) -> Result<CommandResult> {
        if let Some(ref usage) = ctx.token_usage {
            let output = format!(
                "Token Usage:\n\
                 Input tokens: {}\n\
                 Output tokens: {}\n\
                 Total tokens: {}",
                usage.input_tokens, usage.output_tokens, usage.total_tokens
            );
            Ok(CommandResult::success(output))
        } else {
            Ok(CommandResult::success("No token usage data available"))
        }
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("cost", "Show token usage and estimated cost")
                .alias("tokens")
                .alias("usage")
                .category("Information")
        })
    }
}

/// Bug command.
struct BugCommand;

#[async_trait]
impl CommandHandler for BugCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        let description = invocation.rest();

        if description.is_empty() {
            Ok(CommandResult::success(
                "To report a bug, use: /bug <description>\n\n\
                 Please describe the issue you encountered, including:\n\
                 - What you were trying to do\n\
                 - What happened instead\n\
                 - Any error messages",
            ))
        } else {
            // In a real implementation, this would submit the bug report
            Ok(CommandResult::with_data(serde_json::json!({
                "action": "submit_bug",
                "description": description
            })))
        }
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("bug", "Report a bug")
                .optional_arg("description", "Bug description")
                .category("Feedback")
        })
    }
}

/// Exit command.
struct ExitCommand;

#[async_trait]
impl CommandHandler for ExitCommand {
    async fn execute(
        &self,
        _invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        Ok(CommandResult::with_data(serde_json::json!({
            "action": "exit"
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("exit", "Exit Cortex")
                .alias("quit")
                .alias("q")
                .category("Navigation")
        })
    }
}

/// Delegates command.
struct DelegatesCommand;

#[async_trait]
impl CommandHandler for DelegatesCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        match invocation.arg(0) {
            Some("create") => Ok(CommandResult::with_data(serde_json::json!({
                "action": "create_delegate"
            }))),
            Some("list") | None => Ok(CommandResult::with_data(serde_json::json!({
                "action": "list_delegates"
            }))),
            Some("reload") => Ok(CommandResult::with_data(serde_json::json!({
                "action": "reload_delegates"
            }))),
            _ => Ok(CommandResult::error(
                "Unknown subcommand. Use: create, list, reload",
            )),
        }
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("delegates", "Manage custom delegates (subagents)")
                .optional_arg("action", "Action: create, list, reload")
                .category("Configuration")
        })
    }
}

/// Agents command.
struct AgentsCommand;

#[async_trait]
impl CommandHandler for AgentsCommand {
    async fn execute(
        &self,
        _invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        Ok(CommandResult::with_data(serde_json::json!({
            "action": "list_agents"
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("agents", "List available agents").category("Information")
        })
    }
}

/// Auto command - control autonomy level.
struct AutoCommand;

#[async_trait]
impl CommandHandler for AutoCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        match invocation.arg(0) {
            Some("off") | Some("manual") => Ok(CommandResult::with_data(serde_json::json!({
                "action": "set_autonomy",
                "level": "manual"
            }))),
            Some("low") => Ok(CommandResult::with_data(serde_json::json!({
                "action": "set_autonomy",
                "level": "low"
            }))),
            Some("medium") | Some("med") => Ok(CommandResult::with_data(serde_json::json!({
                "action": "set_autonomy",
                "level": "medium"
            }))),
            Some("high") => Ok(CommandResult::with_data(serde_json::json!({
                "action": "set_autonomy",
                "level": "high"
            }))),
            None => {
                let help = r#"Autonomy Levels:

  /auto off      - Manual mode: approve all actions
  /auto low      - Auto-approve: file edits, read-only commands
  /auto medium   - + package installs, builds, git commits
  /auto high     - + all commands except dangerous patterns

Current level shown in status bar. Press Shift+Tab to cycle."#;
                Ok(CommandResult::success(help))
            }
            _ => Ok(CommandResult::error(
                "Unknown level. Use: off, low, medium, high",
            )),
        }
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("auto", "Set autonomy level")
                .optional_arg("level", "Level: off, low, medium, high")
                .category("Configuration")
        })
    }
}

/// Spec command - specification mode.
struct SpecCommand;

#[async_trait]
impl CommandHandler for SpecCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        if invocation.has_flag("off") || invocation.arg(0) == Some("off") {
            Ok(CommandResult::with_data(serde_json::json!({
                "action": "spec_mode",
                "enabled": false
            })))
        } else {
            Ok(CommandResult::with_data(serde_json::json!({
                "action": "spec_mode",
                "enabled": true
            })))
        }
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("spec", "Toggle specification mode (plan before executing)")
                .optional_arg("state", "off to disable")
                .category("Configuration")
        })
    }
}

/// Sessions command.
struct SessionsCommand;

#[async_trait]
impl CommandHandler for SessionsCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        let show_all = invocation.has_flag("all") || invocation.has_flag("a");
        Ok(CommandResult::with_data(serde_json::json!({
            "action": "list_sessions",
            "show_all": show_all
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("sessions", "List previous sessions").category("Navigation")
        })
    }
}

/// Resume command.
struct ResumeCommand;

#[async_trait]
impl CommandHandler for ResumeCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        let session_id = invocation.arg(0).map(std::string::ToString::to_string);
        let last = invocation.has_flag("last") || invocation.has_flag("l");

        Ok(CommandResult::with_data(serde_json::json!({
            "action": "resume_session",
            "session_id": session_id,
            "last": last
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("resume", "Resume a previous session")
                .optional_arg("session_id", "Session ID or 'last'")
                .category("Navigation")
        })
    }
}

/// Background Process command.
struct BgProcessCommand;

#[async_trait]
impl CommandHandler for BgProcessCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        let action = invocation.arg(0).unwrap_or("list");
        let target = invocation.arg(1).map(std::string::ToString::to_string);

        Ok(CommandResult::with_data(serde_json::json!({
            "action": "bg_process",
            "subcommand": action,
            "target": target
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("bg-process", "Manage background processes")
                .alias("bg")
                .optional_arg("action", "list, start, stop, kill")
                .optional_arg("target", "Process ID or command")
                .category("Tools")
        })
    }
}

/// IDE Integration command.
struct IdeCommand;

#[async_trait]
impl CommandHandler for IdeCommand {
    async fn execute(
        &self,
        _invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        Ok(CommandResult::with_data(serde_json::json!({
            "action": "ide_integration"
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("ide", "Manage IDE integration (VS Code, Cursor)").category("Tools")
        })
    }
}

/// Rewind command.
struct RewindCommand;

#[async_trait]
impl CommandHandler for RewindCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        let target = invocation.arg(0).map(std::string::ToString::to_string);

        Ok(CommandResult::with_data(serde_json::json!({
            "action": "rewind",
            "target": target
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("rewind", "Rewind conversation to a previous point")
                .optional_arg("target", "Message ID or 'last'")
                .category("Navigation")
        })
    }
}

/// GitHub App command.
struct InstallGithubAppCommand;

#[async_trait]
impl CommandHandler for InstallGithubAppCommand {
    async fn execute(
        &self,
        _invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        Ok(CommandResult::with_data(serde_json::json!({
            "action": "install_github_app"
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("install-github-app", "Install the Cortex GitHub App")
                .category("Configuration")
        })
    }
}

/// Favorite command.
struct FavoriteCommand;

#[async_trait]
impl CommandHandler for FavoriteCommand {
    async fn execute(
        &self,
        _invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        Ok(CommandResult::with_data(serde_json::json!({
            "action": "toggle_favorite"
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("favorite", "Toggle favorite status for current session")
                .alias("pin")
                .category("Navigation")
        })
    }
}

// === NEW PHASE 2 COMMANDS ===

/// Review command - triggers code review.
struct ReviewCommand;

#[async_trait]
impl CommandHandler for ReviewCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        let target = invocation.arg(0).unwrap_or("uncommitted");
        let base_branch = invocation.get("base");

        Ok(CommandResult::with_data(serde_json::json!({
            "action": "review",
            "target": target,
            "base_branch": base_branch
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("review", "Review code changes")
                .help("Review uncommitted changes, a branch, or a specific commit.\n\nUsage:\n  /review          - Review uncommitted changes\n  /review branch   - Review changes in current branch vs main\n  /review <sha>    - Review a specific commit\n  /review --base=develop  - Review against develop branch")
                .optional_arg("target", "What to review: uncommitted, branch name, or commit SHA")
                .category("Development")
        })
    }
}

/// Share command - share session via URL.
struct ShareCommand;

#[async_trait]
impl CommandHandler for ShareCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        let public = invocation.has_flag("public");
        let expires = invocation.get("expires");

        Ok(CommandResult::with_data(serde_json::json!({
            "action": "share_session",
            "public": public,
            "expires": expires
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("share", "Share this session via URL")
                .help("Create a shareable link for this conversation.\n\nUsage:\n  /share           - Create private share link\n  /share --public  - Create public share link\n  /share --expires=24h - Link expires in 24 hours")
                .category("Collaboration")
        })
    }
}

/// Experimental features command.
struct ExperimentalCommand;

#[async_trait]
impl CommandHandler for ExperimentalCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        let feature = invocation.arg(0);
        let action = if invocation.has_flag("enable") {
            "enable"
        } else if invocation.has_flag("disable") {
            "disable"
        } else {
            "list"
        };

        Ok(CommandResult::with_data(serde_json::json!({
            "action": "experimental_features",
            "feature": feature,
            "operation": action
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("experimental", "Manage experimental features")
                .alias("exp")
                .alias("features")
                .help("Enable or disable experimental features.\n\nUsage:\n  /experimental                    - Show all features\n  /experimental --enable ghost     - Enable ghost commits\n  /experimental --disable lsp      - Disable LSP integration")
                .optional_arg("feature", "Feature ID to toggle")
                .category("Configuration")
        })
    }
}

/// Rate limits command.
struct RateLimitsCommand;

#[async_trait]
impl CommandHandler for RateLimitsCommand {
    async fn execute(
        &self,
        _invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        Ok(CommandResult::with_data(serde_json::json!({
            "action": "show_rate_limits"
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("ratelimits", "Show API rate limits and usage")
                .alias("limits")
                .alias("quota")
                .category("Information")
        })
    }
}

/// Ghost commits command.
struct GhostCommand;

#[async_trait]
impl CommandHandler for GhostCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        let action = invocation.arg(0).unwrap_or("status");

        Ok(CommandResult::with_data(serde_json::json!({
            "action": "ghost_commits",
            "operation": action
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("ghost", "Manage ghost commits for undo")
                .help("Ghost commits allow you to undo changes made during a session.\n\nUsage:\n  /ghost           - Show ghost commit status\n  /ghost list      - List all ghost commits\n  /ghost cleanup   - Clean up old ghost commits")
                .optional_arg("action", "Action: status, list, cleanup")
                .category("Development")
        })
    }
}

/// Multi-edit batch command.
struct MultiEditCommand;

#[async_trait]
impl CommandHandler for MultiEditCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        let pattern = invocation.arg(0);
        let replacement = invocation.arg(1);
        let glob = invocation.get("glob");

        Ok(CommandResult::with_data(serde_json::json!({
            "action": "multi_edit",
            "pattern": pattern,
            "replacement": replacement,
            "glob": glob
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("multiedit", "Search and replace across multiple files")
                .alias("sed")
                .alias("replace")
                .help("Perform search and replace across files.\n\nUsage:\n  /multiedit oldName newName --glob='*.ts'")
                .required_arg("pattern", "Pattern to search for")
                .required_arg("replacement", "Replacement text")
                .category("Development")
        })
    }
}

/// LSP diagnostics command.
struct DiagnosticsCommand;

#[async_trait]
impl CommandHandler for DiagnosticsCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        let file = invocation.arg(0);

        Ok(CommandResult::with_data(serde_json::json!({
            "action": "lsp_diagnostics",
            "file": file
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("diagnostics", "Show LSP diagnostics for a file")
                .alias("diag")
                .alias("lint")
                .help("Show LSP diagnostics (errors, warnings) for a file.\n\nUsage:\n  /diagnostics src/main.rs")
                .optional_arg("file", "File to check")
                .category("Development")
        })
    }
}

/// Hooks command.
struct HooksCommand;

#[async_trait]
impl CommandHandler for HooksCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        let action = invocation.arg(0).unwrap_or("list");

        Ok(CommandResult::with_data(serde_json::json!({
            "action": "hooks",
            "operation": action
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("hooks", "Manage file hooks (formatters, linters)")
                .help("Manage hooks that run on file changes.\n\nUsage:\n  /hooks           - List configured hooks\n  /hooks run       - Run hooks on current files")
                .optional_arg("action", "Action: list, run, enable, disable")
                .category("Development")
        })
    }
}

/// Custom commands management command.
struct CustomCommandsCommand;

#[async_trait]
impl CommandHandler for CustomCommandsCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        let action = invocation.arg(0).unwrap_or("list");

        match action {
            "list" => Ok(CommandResult::with_data(serde_json::json!({
                "action": "custom_commands",
                "operation": "list"
            }))),
            "create" => Ok(CommandResult::with_data(serde_json::json!({
                "action": "custom_commands",
                "operation": "create"
            }))),
            "reload" => Ok(CommandResult::with_data(serde_json::json!({
                "action": "custom_commands",
                "operation": "reload"
            }))),
            _ => Ok(CommandResult::error(
                "Unknown action. Use: list, create, reload",
            )),
        }
    }

    fn metadata(&self) -> &CommandMeta {
        static META: std::sync::OnceLock<CommandMeta> = std::sync::OnceLock::new();
        META.get_or_init(|| {
            CommandMeta::new("custom-commands", "Manage custom commands")
                .alias("cc")
                .help("Manage custom prompt commands.\n\nUsage:\n  /custom-commands           - List all custom commands\n  /custom-commands create    - Create a new command\n  /custom-commands reload    - Reload commands from disk\n\nCustom commands are loaded from:\n  - Personal: ~/.cortex/commands/*.md\n  - Project: .cortex/commands/*.md\n  - Config: [[commands]] in config.toml")
                .optional_arg("action", "Action: list, create, reload")
                .category("Configuration")
        })
    }
}

/// Dynamic custom command handler.
/// This wraps a CustomCommand and makes it executable as a slash command.
pub struct DynamicCustomCommand {
    command: crate::custom_command::CustomCommand,
}

impl DynamicCustomCommand {
    /// Create a new dynamic custom command handler.
    pub fn new(command: crate::custom_command::CustomCommand) -> Self {
        Self { command }
    }
}

#[async_trait]
impl CommandHandler for DynamicCustomCommand {
    async fn execute(
        &self,
        invocation: &CommandInvocation,
        _ctx: &CommandContext,
    ) -> Result<CommandResult> {
        // Get the user input (all arguments joined)
        let input = invocation.rest();

        // Create template context
        let template_ctx = crate::custom_command::TemplateContext::new(&input)
            .with_cwd(_ctx.cwd.to_string_lossy().to_string());

        // Expand the template
        let prompt = crate::custom_command::expand_template(&self.command.template, &template_ctx);

        // Return the result with action data
        Ok(CommandResult::with_data(serde_json::json!({
            "action": "execute_custom_command",
            "command_name": self.command.name,
            "prompt": prompt,
            "agent": self.command.agent,
            "model": self.command.model,
            "subtask": self.command.subtask
        })))
    }

    fn metadata(&self) -> &CommandMeta {
        // We need to leak the metadata to get a static reference
        // This is safe because custom commands are loaded once and live for the program duration
        let meta = Box::new(CommandMeta {
            name: self.command.name.clone(),
            aliases: self.command.aliases.clone(),
            description: self.command.description.clone(),
            help: Some(format!(
                "Custom command: {}\n\nTemplate:\n{}\n\nSource: {}",
                self.command.description, self.command.template, self.command.source
            )),
            args: vec![CommandArg {
                name: "input".to_string(),
                description: "Input to pass to the command template".to_string(),
                required: false,
                default: None,
                arg_type: ArgType::String,
            }],
            hidden: false,
            category: self.command.category.clone(),
        });
        Box::leak(meta)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_parsing() {
        let inv = CommandInvocation::parse("/help").unwrap();
        assert_eq!(inv.name, "help");
        assert!(inv.args.is_empty());

        let inv = CommandInvocation::parse("/model gpt-4").unwrap();
        assert_eq!(inv.name, "model");
        assert_eq!(inv.arg(0), Some("gpt-4"));

        let inv = CommandInvocation::parse("/config --edit").unwrap();
        assert_eq!(inv.name, "config");
        assert!(inv.has_flag("edit"));

        let inv = CommandInvocation::parse("/bug --priority=high This is a bug").unwrap();
        assert_eq!(inv.name, "bug");
        assert_eq!(inv.get("priority"), Some("high"));
        assert!(inv.rest().contains("This is a bug"));
    }

    #[test]
    fn test_not_a_command() {
        assert!(CommandInvocation::parse("hello").is_none());
        assert!(CommandInvocation::parse("").is_none());
        assert!(CommandInvocation::parse("  no slash  ").is_none());
    }

    #[test]
    fn test_command_result() {
        let result = CommandResult::success("Done");
        assert!(result.success);
        assert_eq!(result.message, Some("Done".to_string()));

        let result = CommandResult::error("Failed");
        assert!(!result.success);
        assert_eq!(result.error, Some("Failed".to_string()));
    }
}
