//! Cortex CLI - Main entry point.
//!
//! This is the main entry point for the Cortex CLI, providing:
//! - Interactive TUI mode (default)
//! - Non-interactive exec mode
//! - Session management (resume, list)
//! - Login/logout authentication
//! - MCP server management
//! - Debug sandbox commands
//! - Shell completions

use anyhow::{Result, bail};
use clap::{Args, CommandFactory, Parser, Subcommand};
use clap_complete::{Shell, generate};
use std::io;
use std::path::PathBuf;

use cortex_cli::acp_cmd::AcpCli;
use cortex_cli::agent_cmd::AgentCli;
use cortex_cli::debug_cmd::DebugCli;
use cortex_cli::exec_cmd::ExecCli;
use cortex_cli::export_cmd::ExportCommand;
use cortex_cli::github_cmd::GitHubCli;
use cortex_cli::import_cmd::ImportCommand;
use cortex_cli::login::{
    read_api_key_from_stdin, run_login_status, run_login_with_api_key, run_login_with_device_code,
    run_logout,
};
use cortex_cli::mcp_cmd::McpCli;
use cortex_cli::models_cmd::ModelsCli;
use cortex_cli::pr_cmd::PrCli;
use cortex_cli::run_cmd::RunCli;
use cortex_cli::scrape_cmd::ScrapeCommand;
use cortex_cli::stats_cmd::StatsCli;
use cortex_cli::uninstall_cmd::UninstallCli;
use cortex_cli::upgrade_cmd::UpgradeCli;
use cortex_cli::{LandlockCommand, SeatbeltCommand, WindowsCommand};
use cortex_common::CliConfigOverrides;

/// Log verbosity level for CLI output.
///
/// Controls the amount of logging detail shown. Can also be set via
/// the CORTEX_LOG_LEVEL environment variable.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum LogLevel {
    /// Only show errors
    Error,
    /// Show warnings and errors
    Warn,
    /// Show informational messages, warnings, and errors (default)
    #[default]
    Info,
    /// Show debug messages and above
    Debug,
    /// Show all messages including trace-level details
    Trace,
}

impl LogLevel {
    /// Convert to tracing filter string
    fn as_filter_str(&self) -> &'static str {
        match self {
            LogLevel::Error => "error",
            LogLevel::Warn => "warn",
            LogLevel::Info => "info",
            LogLevel::Debug => "debug",
            LogLevel::Trace => "trace",
        }
    }

    /// Parse from string (case-insensitive)
    fn from_str_loose(s: &str) -> Option<LogLevel> {
        match s.to_lowercase().as_str() {
            "error" => Some(LogLevel::Error),
            "warn" | "warning" => Some(LogLevel::Warn),
            "info" => Some(LogLevel::Info),
            "debug" => Some(LogLevel::Debug),
            "trace" => Some(LogLevel::Trace),
            _ => None,
        }
    }
}

/// After-help section with environment variables documentation.
const AFTER_HELP: &str = "\
ENVIRONMENT VARIABLES:
    CORTEX_HOME          Override config directory (default: ~/.config/cortex)
    CORTEX_API_KEY       API key (alternative to --with-api-key)
    CORTEX_MODEL         Default model (alternative to --model)
    CORTEX_LOG_LEVEL     Log verbosity (error, warn, info, debug, trace)
    NO_COLOR             Disable colored output (set to '1' or 'true')
    VISUAL               Editor for /edit command (fallback: EDITOR)
    EDITOR               Fallback editor if VISUAL is not set

CONFIGURATION:
    Config file: ~/.config/cortex/config.toml
    Sessions:    ~/.local/share/cortex/sessions/
    Logs:        ~/.cache/cortex/logs/
    Agents:      ~/.cortex/agents/ (personal), .cortex/agents/ (project)

EXAMPLES:
    cortex                         Start interactive TUI
    cortex \"fix the bug\"          Start TUI with initial prompt
    cortex run \"explain this\"     Non-interactive single request
    cortex exec \"run tests\"       Headless execution for CI/CD
    cortex resume --last           Continue most recent session
";

/// Cortex CLI - AI Coding Agent
///
/// If no subcommand is specified, starts the interactive TUI.
#[derive(Parser)]
#[command(name = "cortex")]
#[command(author, version)]
#[command(about = "Cortex - AI Coding Agent", long_about = None)]
#[command(
    subcommand_negates_reqs = true,
    override_usage = "cortex [OPTIONS] [PROMPT]\n       cortex [OPTIONS] <COMMAND> [ARGS]",
    after_help = AFTER_HELP
)]
struct Cli {
    #[clap(flatten)]
    pub config_overrides: CliConfigOverrides,

    #[clap(flatten)]
    interactive: InteractiveArgs,

    #[command(subcommand)]
    command: Option<Commands>,
}

/// Arguments for interactive mode.
#[derive(Args, Debug, Default)]
struct InteractiveArgs {
    /// Model to use
    #[arg(short, long)]
    model: Option<String>,

    /// Use open-source/local LLM providers instead of cloud APIs.
    /// Supported providers:
    ///   ollama     - Ollama local LLM server (default port: 11434)
    ///   lmstudio   - LM Studio local server
    ///   llamacpp   - llama.cpp server
    ///   vllm       - vLLM inference server
    ///   openrouter - OpenRouter API (cloud, supports many OSS models)
    #[arg(long = "oss", default_value_t = false)]
    oss: bool,

    /// Configuration profile from config.toml
    #[arg(long = "profile", short = 'p')]
    config_profile: Option<String>,

    /// Select the sandbox policy for shell commands
    #[arg(long = "sandbox", short = 's')]
    sandbox_mode: Option<String>,

    /// Set the approval policy for tool executions.
    /// Valid values:
    ///   ask    - Always ask for approval before executing tools
    ///   medium - Ask for approval only for risky operations
    ///   low    - Rarely ask for approval (only for dangerous operations)
    ///   yolo   - Never ask for approval (DANGEROUS: use with caution)
    #[arg(long = "ask-for-approval", short = 'a', value_name = "POLICY")]
    approval_policy: Option<String>,

    /// Enable fully automatic mode with sandboxed execution.
    /// Combines approval_policy=yolo with workspace-write sandbox restrictions.
    /// The sandbox ensures operations are confined to the workspace directory.
    /// Best suited for automated CI/CD pipelines and non-destructive scripted workflows.
    /// For interactive use, consider --ask-for-approval=medium instead.
    #[arg(long = "full-auto", default_value_t = false)]
    full_auto: bool,

    /// Skip all confirmation prompts and execute commands without sandboxing. DANGEROUS!
    #[arg(
        long = "dangerously-bypass-approvals-and-sandbox",
        alias = "yolo",
        default_value_t = false,
        conflicts_with_all = ["approval_policy", "full_auto"]
    )]
    dangerously_bypass_approvals_and_sandbox: bool,

    /// Tell the agent to use the specified directory as its working root
    #[arg(long = "cd", short = 'C', value_name = "DIR")]
    cwd: Option<PathBuf>,

    /// Enable web search capability for the agent.
    /// When enabled, the agent can:
    ///   - Search the web for up-to-date information and documentation
    ///   - Find code examples and best practices
    ///   - Look up library/API documentation
    ///   - Research error messages and solutions
    /// Requires network access. Search results are automatically filtered for relevance.
    #[arg(long = "search", default_value_t = false)]
    web_search: bool,

    /// Additional directories that should be writable
    #[arg(long = "add-dir", value_name = "DIR")]
    add_dir: Vec<PathBuf>,

    /// Image files to attach to the initial prompt
    #[arg(long = "image", short = 'i', value_delimiter = ',', num_args = 1..)]
    images: Vec<PathBuf>,

    /// Set log verbosity level (error, warn, info, debug, trace)
    /// Can also be set via CORTEX_LOG_LEVEL environment variable
    #[arg(long = "log-level", short = 'L', value_enum, default_value = "info")]
    log_level: LogLevel,

    /// Enable debug logging (deprecated: use --log-level debug instead)
    #[arg(long, hide = true)]
    debug: bool,

    /// Initial prompt (if no subcommand)
    #[arg(trailing_var_arg = true)]
    prompt: Vec<String>,
}

#[derive(Subcommand)]
enum Commands {
    /// Run Cortex non-interactively with advanced options
    #[command(visible_alias = "r")]
    Run(RunCli),

    /// Execute a single command in non-interactive (headless) mode.
    /// Designed for CI/CD pipelines, shell scripts, and batch processing.
    /// Supports autonomy levels (--auto), output formats, and multi-turn conversations.
    #[command(visible_alias = "e")]
    Exec(ExecCli),

    /// Manage login
    Login(LoginCommand),

    /// Remove stored authentication credentials
    Logout(LogoutCommand),

    /// Manage MCP servers
    Mcp(McpCli),

    /// Manage agents (list, create, show)
    Agent(AgentCli),

    /// Run the MCP server (stdio transport)
    McpServer,

    /// Generate shell completion scripts
    Completion(CompletionCommand),

    /// Run commands within a Cortex-provided sandbox
    #[command(visible_alias = "sb")]
    Sandbox(SandboxArgs),

    /// Resume a previous interactive session
    Resume(ResumeCommand),

    /// List previous sessions
    Sessions(SessionsCommand),

    /// Export a session to JSON format
    Export(ExportCommand),

    /// Import a session from JSON file or URL
    Import(ImportCommand),

    /// Show configuration
    Config(ConfigCommand),

    /// Inspect feature flags
    Features(FeaturesCommand),

    /// Run the HTTP API server (for desktop/web integration)
    Serve(ServeCommand),

    /// List available models
    Models(ModelsCli),

    /// Check for and install updates
    Upgrade(UpgradeCli),

    /// Uninstall Cortex CLI
    Uninstall(UninstallCli),

    /// Show usage statistics
    Stats(StatsCli),

    /// GitHub Actions integration
    #[command(visible_alias = "gh")]
    Github(GitHubCli),

    /// Checkout a pull request
    Pr(PrCli),

    /// Scrape web content to markdown/text/html
    Scrape(ScrapeCommand),

    /// Start ACP server for IDE integration (e.g., Zed)
    Acp(AcpCli),

    /// Debug and diagnostic commands
    Debug(DebugCli),

    /// Discover Cortex servers on the local network
    Servers(ServersCommand),

    /// Quick question (alias for run command).
    /// Use for one-off questions without full interactive mode.
    #[command(visible_alias = "a")]
    Ask(RunCli),

    /// Query the AI (alias for run command).
    /// Use for one-off queries without full interactive mode.
    #[command(visible_alias = "q")]
    Query(RunCli),

    /// Manage saved prompts and templates.
    Prompts(PromptsCommand),

    /// Manage git hooks integration.
    #[command(visible_alias = "hooks")]
    Hook(HookCommand),
}

// Note: ExecCommand has been replaced by the comprehensive ExecCli from exec_cmd module.
// The new exec command supports:
// - Autonomy levels (--auto read-only|low|medium|high)
// - Output formats (text, json, stream-json, stream-jsonrpc)
// - Multi-turn conversations via stream-jsonrpc
// - Tool controls (--enabled-tools, --disabled-tools)
// - Fail-fast behavior on permission violations

/// Login command.
#[derive(Args)]
struct LoginCommand {
    #[clap(skip)]
    config_overrides: CliConfigOverrides,

    /// Read the API key from stdin
    #[arg(long = "with-api-key")]
    with_api_key: bool,

    /// Use device code authentication flow
    #[arg(long = "device-auth")]
    use_device_code: bool,

    /// Override the OAuth issuer base URL (advanced)
    #[arg(long = "experimental_issuer", value_name = "URL", hide = true)]
    issuer_base_url: Option<String>,

    /// Override the OAuth client ID (advanced)
    #[arg(long = "experimental_client-id", value_name = "CLIENT_ID", hide = true)]
    client_id: Option<String>,

    #[command(subcommand)]
    action: Option<LoginSubcommand>,
}

/// Login subcommands.
#[derive(Subcommand)]
enum LoginSubcommand {
    /// Show login status
    Status,
}

/// Logout command.
#[derive(Args)]
struct LogoutCommand {
    #[clap(skip)]
    config_overrides: CliConfigOverrides,

    /// Skip confirmation prompt and log out immediately.
    /// Useful for scripting and automation.
    #[arg(short = 'y', long = "yes")]
    yes: bool,
}

/// Completion command.
#[derive(Args)]
struct CompletionCommand {
    /// Shell to generate completions for
    #[arg(value_enum, default_value_t = Shell::Bash)]
    shell: Shell,
}

/// Resume command.
#[derive(Args)]
struct ResumeCommand {
    /// Session ID to resume (or "last" for most recent)
    #[arg(value_name = "SESSION_ID")]
    session_id: Option<String>,

    /// Continue the most recent session without showing the picker
    #[arg(long = "last", default_value_t = false, conflicts_with = "session_id")]
    last: bool,

    /// Show all sessions (disables cwd filtering)
    #[arg(long = "all", default_value_t = false)]
    all: bool,

    #[clap(flatten)]
    config_overrides: CliConfigOverrides,
}

/// Sessions command.
#[derive(Args)]
struct SessionsCommand {
    /// Show all sessions including from other directories
    #[arg(long)]
    all: bool,

    /// Show sessions from the last N days
    #[arg(long)]
    days: Option<u32>,

    /// Show sessions since this date (YYYY-MM-DD)
    #[arg(long)]
    since: Option<String>,

    /// Show sessions until this date (YYYY-MM-DD)
    #[arg(long)]
    until: Option<String>,

    /// Show only favorite sessions
    #[arg(long)]
    favorites: bool,

    /// Search sessions by title or ID
    #[arg(long, short)]
    search: Option<String>,

    /// Maximum number of sessions to show
    #[arg(long, short)]
    limit: Option<usize>,

    /// Output in JSON format
    #[arg(long)]
    json: bool,
}

/// Config command.
#[derive(Args)]
struct ConfigCommand {
    /// Show configuration in JSON format
    #[arg(long)]
    json: bool,

    /// Edit configuration interactively
    #[arg(long)]
    edit: bool,
}

/// Sandbox debug commands.
#[derive(Args)]
struct SandboxArgs {
    #[command(subcommand)]
    cmd: SandboxCommand,
}

/// Sandbox subcommands.
#[derive(Subcommand)]
enum SandboxCommand {
    /// Run a command under Seatbelt (macOS only)
    #[command(visible_alias = "seatbelt")]
    Macos(SeatbeltCommand),

    /// Run a command under Landlock+seccomp (Linux only)
    #[command(visible_alias = "landlock")]
    Linux(LandlockCommand),

    /// Run a command under Windows restricted token (Windows only)
    Windows(WindowsCommand),
}

/// Features command.
#[derive(Args)]
struct FeaturesCommand {
    #[command(subcommand)]
    sub: FeaturesSubcommand,
}

/// Features subcommands.
#[derive(Subcommand)]
enum FeaturesSubcommand {
    /// List known features with their stage and effective state
    List,
}

/// Serve command - runs HTTP API server.
#[derive(Args)]
struct ServeCommand {
    /// Port to listen on
    #[arg(short, long, default_value = "3000")]
    port: u16,

    /// Host address to bind the server to.
    /// Examples:
    ///   127.0.0.1  - Local only (default, most secure)
    ///   0.0.0.0    - All interfaces (accessible from network)
    ///   ::1        - IPv6 localhost
    ///   192.168.x.y - Specific network interface
    /// Warning: Binding to 0.0.0.0 exposes the server to the network.
    /// Invalid values like hostnames or malformed IPs will cause an error.
    #[arg(long, default_value = "127.0.0.1")]
    host: String,

    /// Enable mDNS service discovery (advertise on local network)
    #[arg(long = "mdns", default_value_t = false)]
    mdns: bool,

    /// Disable mDNS service discovery
    #[arg(long = "no-mdns", default_value_t = false, conflicts_with = "mdns")]
    no_mdns: bool,

    /// Custom service name for mDNS advertising
    #[arg(long = "mdns-name")]
    mdns_name: Option<String>,
}

/// Servers command - discover Cortex servers on the network.
#[derive(Args)]
struct ServersCommand {
    /// Timeout for discovery in seconds
    #[arg(short, long, default_value = "3")]
    timeout: u64,

    /// Output in JSON format
    #[arg(long)]
    json: bool,
}

/// Prompts command - manage saved prompts and templates.
#[derive(Args)]
struct PromptsCommand {
    #[command(subcommand)]
    action: PromptsSubcommand,
}

/// Prompts subcommands.
#[derive(Subcommand)]
enum PromptsSubcommand {
    /// List all saved prompts.
    List,
    /// Show a specific prompt by name.
    Show {
        /// Name of the prompt to show.
        name: String,
    },
    /// Add a new prompt.
    Add {
        /// Name for the new prompt.
        name: String,
        /// Prompt content (or read from stdin if not provided).
        #[arg(long)]
        content: Option<String>,
    },
    /// Remove a saved prompt.
    Remove {
        /// Name of the prompt to remove.
        name: String,
    },
}

/// Hook command - manage git hooks integration.
#[derive(Args)]
struct HookCommand {
    #[command(subcommand)]
    action: HookSubcommand,
}

/// Hook subcommands.
#[derive(Subcommand)]
enum HookSubcommand {
    /// List configured hooks.
    List,
    /// Install a git hook.
    Install {
        /// Hook type (pre-commit, commit-msg, pre-push, etc.).
        hook_type: String,
        /// Command or script to run.
        #[arg(long)]
        command: Option<String>,
    },
    /// Uninstall a git hook.
    Uninstall {
        /// Hook type to uninstall.
        hook_type: String,
    },
    /// Run a hook manually.
    Run {
        /// Hook type to run.
        hook_type: String,
    },
}

/// Apply process hardening measures early in startup.
#[cfg(not(debug_assertions))]
#[ctor::ctor]
fn pre_main_hardening() {
    cortex_process_hardening::pre_main_hardening();
}

#[tokio::main]
async fn main() -> Result<()> {
    // Install Ctrl+C handler to restore terminal state before exiting
    cortex_cli::install_cleanup_handler();

    let cli = Cli::parse();

    // Initialize logging only for non-TUI commands
    // TUI mode has its own file-based logging to avoid stdout pollution
    if cli.command.is_some() {
        // Determine log level with precedence: --debug flag > --log-level > CORTEX_LOG_LEVEL env > default (info)
        let log_level = if cli.interactive.debug {
            // Deprecated --debug flag takes precedence for backward compatibility
            LogLevel::Debug
        } else if let Ok(env_level) = std::env::var("CORTEX_LOG_LEVEL") {
            // Check environment variable
            LogLevel::from_str_loose(&env_level).unwrap_or(cli.interactive.log_level)
        } else {
            cli.interactive.log_level
        };
        tracing_subscriber::fmt()
            .with_env_filter(log_level.as_filter_str())
            .init();
    }

    // Background update check (non-blocking, runs in parallel with command execution)
    // Skip for upgrade command itself and TUI mode (TUI has its own check)
    let is_upgrade_cmd = matches!(&cli.command, Some(Commands::Upgrade(_)));
    let is_tui_mode = cli.command.is_none();
    if !is_upgrade_cmd && !is_tui_mode {
        tokio::spawn(async {
            check_for_updates_background().await;
        });
    }

    match cli.command {
        None => {
            let initial_prompt = if !cli.interactive.prompt.is_empty() {
                Some(cli.interactive.prompt.join(" "))
            } else {
                None
            };
            run_tui(initial_prompt, &cli.interactive).await
        }
        Some(Commands::Run(run_cli)) => run_cli.run().await,
        Some(Commands::Exec(exec_cli)) => exec_cli.run().await,
        Some(Commands::Login(login_cli)) => {
            match login_cli.action {
                Some(LoginSubcommand::Status) => {
                    run_login_status(login_cli.config_overrides).await;
                }
                None => {
                    if login_cli.use_device_code {
                        run_login_with_device_code(
                            login_cli.config_overrides,
                            login_cli.issuer_base_url,
                            login_cli.client_id,
                        )
                        .await;
                    } else if login_cli.with_api_key {
                        let api_key = read_api_key_from_stdin();
                        run_login_with_api_key(login_cli.config_overrides, api_key).await;
                    } else {
                        // Default: try device code auth
                        run_login_with_device_code(
                            login_cli.config_overrides,
                            login_cli.issuer_base_url,
                            login_cli.client_id,
                        )
                        .await;
                    }
                }
            }
            Ok(())
        }
        Some(Commands::Logout(logout_cli)) => {
            run_logout(logout_cli.config_overrides, logout_cli.yes).await;
            Ok(())
        }
        Some(Commands::Mcp(mcp_cli)) => mcp_cli.run().await,
        Some(Commands::Agent(agent_cli)) => agent_cli.run().await,
        Some(Commands::McpServer) => {
            bail!(
                "MCP server mode is not yet implemented. Use 'cortex mcp' for MCP server management."
            );
        }
        Some(Commands::Completion(completion_cli)) => {
            generate_completions(completion_cli.shell);
            Ok(())
        }
        Some(Commands::Sandbox(sandbox_args)) => match sandbox_args.cmd {
            SandboxCommand::Macos(cmd) => {
                cortex_cli::debug_sandbox::run_command_under_seatbelt(cmd, None).await
            }
            SandboxCommand::Linux(cmd) => {
                cortex_cli::debug_sandbox::run_command_under_landlock(cmd, None).await
            }
            SandboxCommand::Windows(cmd) => {
                cortex_cli::debug_sandbox::run_command_under_windows(cmd, None).await
            }
        },
        Some(Commands::Resume(resume_cli)) => run_resume(resume_cli).await,
        Some(Commands::Sessions(sessions_cli)) => {
            list_sessions(
                sessions_cli.all,
                sessions_cli.days,
                sessions_cli.since.as_deref(),
                sessions_cli.until.as_deref(),
                sessions_cli.favorites,
                sessions_cli.search.as_deref(),
                sessions_cli.limit,
                sessions_cli.json,
            )
            .await
        }
        Some(Commands::Export(export_cli)) => export_cli.run().await,
        Some(Commands::Import(import_cli)) => import_cli.run().await,
        Some(Commands::Config(config_cli)) => show_config(config_cli).await,
        Some(Commands::Features(features_cli)) => match features_cli.sub {
            FeaturesSubcommand::List => list_features().await,
        },
        Some(Commands::Serve(serve_cli)) => run_serve(serve_cli).await,
        Some(Commands::Models(models_cli)) => models_cli.run().await,
        Some(Commands::Upgrade(upgrade_cli)) => upgrade_cli.run().await,
        Some(Commands::Uninstall(uninstall_cli)) => uninstall_cli.run().await,
        Some(Commands::Stats(stats_cli)) => stats_cli.run().await,
        Some(Commands::Github(github_cli)) => github_cli.run().await,
        Some(Commands::Pr(pr_cli)) => pr_cli.run().await,
        Some(Commands::Scrape(scrape_cli)) => scrape_cli.run().await,
        Some(Commands::Acp(acp_cli)) => acp_cli.run().await,
        Some(Commands::Debug(debug_cli)) => debug_cli.run().await,
        Some(Commands::Servers(servers_cli)) => run_servers(servers_cli).await,
        Some(Commands::Ask(run_cli)) => run_cli.run().await,
        Some(Commands::Query(run_cli)) => run_cli.run().await,
        Some(Commands::Prompts(prompts_cli)) => run_prompts(prompts_cli).await,
        Some(Commands::Hook(hook_cli)) => run_hook(hook_cli).await,
    }
}

async fn run_tui(initial_prompt: Option<String>, args: &InteractiveArgs) -> Result<()> {
    use cortex_common::{resolve_model_alias, validate_model_format};

    let mut config = cortex_engine::Config::default();

    // Apply model override if specified, validating and resolving alias (e.g., "sonnet" -> "anthropic/claude-sonnet-4-20250514")
    if let Some(ref model) = args.model {
        // Validate model format before using it
        if let Err(e) = validate_model_format(model) {
            bail!("Invalid model format: {}", e);
        }
        config.model = resolve_model_alias(model).to_string();
    }

    // Apply working directory override if specified
    if let Some(ref cwd) = args.cwd {
        let cwd_path = if cwd.is_absolute() {
            cwd.clone()
        } else {
            std::env::current_dir()?.join(cwd)
        };
        // Change the actual process working directory
        std::env::set_current_dir(&cwd_path)?;
        config.cwd = cwd_path;
    }

    // Initialize custom command registry
    let project_root = std::env::current_dir().ok();
    let _custom_registry =
        cortex_engine::init_custom_command_registry(&config.cortex_home, project_root.as_deref());

    // Scan and load custom commands
    if let Err(e) = _custom_registry.scan().await {
        tracing::warn!("Failed to scan custom commands: {}", e);
    }

    // Load commands from config
    // Note: config.custom_commands would be available if ConfigToml was loaded properly

    // Use CortexTUI
    #[cfg(feature = "cortex-tui")]
    {
        cortex_tui::run(config, initial_prompt).await?;
    }

    #[cfg(not(feature = "cortex-tui"))]
    {
        compile_error!("The 'cortex-tui' feature must be enabled");
    }

    Ok(())
}

// Note: The run_exec function has been replaced by ExecCli::run() in exec_cmd module.
// The new implementation provides a comprehensive headless execution mode with:
// - Autonomy levels (--auto read-only|low|medium|high)
// - Fail-fast behavior on permission violations
// - Output formats (text, json, stream-json, stream-jsonrpc)
// - Multi-turn conversations via stream-jsonrpc input format
// - Tool controls (--enabled-tools, --disabled-tools)
// - Session continuation (--session-id)
// - Timeout and max-turns controls

fn generate_completions(shell: Shell) {
    use std::io::Write;

    /// Custom writer that silently ignores BrokenPipe errors to prevent SIGPIPE crashes
    /// when completion output is piped to commands like `head` that close early.
    struct BrokenPipeIgnorer<W: Write> {
        inner: W,
    }

    impl<W: Write> Write for BrokenPipeIgnorer<W> {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            match self.inner.write(buf) {
                Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(buf.len()),
                other => other,
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            match self.inner.flush() {
                Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
                other => other,
            }
        }
    }

    let mut cmd = Cli::command();
    let stdout = io::stdout();
    let mut writer = BrokenPipeIgnorer { inner: stdout };
    generate(shell, &mut cmd, "cortex", &mut writer);
}

async fn run_resume(resume_cli: ResumeCommand) -> Result<()> {
    use cortex_protocol::ConversationId;

    let config = cortex_engine::Config::default();

    let id_str = match (resume_cli.session_id, resume_cli.last) {
        (Some(id), _) => id,
        (None, true) | (None, false) => {
            let sessions = cortex_engine::list_sessions(&config.cortex_home)?;
            if sessions.is_empty() {
                println!("No sessions found to resume.");
                return Ok(());
            }
            println!("Resuming most recent session...");
            sessions[0].id.clone()
        }
    };

    // Parse conversation ID - accept both full UUID and short 8-char prefix
    let conversation_id: ConversationId = match id_str.parse() {
        Ok(id) => id,
        Err(_) => {
            // If parsing failed, check if it's a short ID (8 chars)
            if id_str.len() == 8 {
                // Try to find a session with matching prefix
                let sessions = cortex_engine::list_sessions(&config.cortex_home)?;
                let matching: Vec<_> = sessions
                    .iter()
                    .filter(|s| s.id.starts_with(&id_str))
                    .collect();

                match matching.len() {
                    0 => anyhow::bail!("No session found with ID prefix: {id_str}"),
                    1 => matching[0].id.parse().map_err(|_| {
                        anyhow::anyhow!("Internal error: invalid session ID format")
                    })?,
                    _ => anyhow::bail!(
                        "Ambiguous session ID prefix '{}' matches {} sessions. Please provide more characters.",
                        id_str,
                        matching.len()
                    ),
                }
            } else {
                anyhow::bail!(
                    "Invalid session ID: {id_str}. Expected full UUID or 8-character prefix."
                );
            }
        }
    };

    println!("Resuming session: {conversation_id}");

    #[cfg(feature = "cortex-tui")]
    {
        cortex_tui::resume(config, conversation_id).await?;
    }

    #[cfg(not(feature = "cortex-tui"))]
    {
        compile_error!("The 'cortex-tui' feature must be enabled");
    }

    Ok(())
}

/// Filter sessions by date range.
fn filter_sessions_by_date(
    sessions: Vec<cortex_engine::SessionInfo>,
    days: Option<u32>,
    since: Option<&str>,
    until: Option<&str>,
) -> Result<Vec<cortex_engine::SessionInfo>> {
    use chrono::{NaiveDate, Utc};

    let now = Utc::now().date_naive();

    let since_date = if let Some(d) = days {
        Some(now - chrono::Duration::days(d as i64))
    } else if let Some(s) = since {
        Some(
            NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .map_err(|_| anyhow::anyhow!("Invalid date format for --since. Use YYYY-MM-DD"))?,
        )
    } else {
        None
    };

    let until_date = until
        .map(|u| {
            NaiveDate::parse_from_str(u, "%Y-%m-%d")
                .map_err(|_| anyhow::anyhow!("Invalid date format for --until. Use YYYY-MM-DD"))
        })
        .transpose()?;

    Ok(sessions
        .into_iter()
        .filter(|s| {
            // Parse session timestamp to get date
            let session_date = chrono::DateTime::parse_from_rfc3339(&s.timestamp)
                .map(|dt| dt.date_naive())
                .unwrap_or(now);

            if let Some(since) = since_date {
                if session_date < since {
                    return false;
                }
            }

            if let Some(until) = until_date {
                if session_date > until {
                    return false;
                }
            }

            true
        })
        .collect())
}

async fn list_sessions(
    show_all: bool,
    days: Option<u32>,
    since: Option<&str>,
    until: Option<&str>,
    favorites_only: bool,
    search: Option<&str>,
    limit: Option<usize>,
    json_output: bool,
) -> Result<()> {
    let config = cortex_engine::Config::default();
    let sessions = cortex_engine::list_sessions(&config.cortex_home)?;

    if sessions.is_empty() {
        if json_output {
            println!("[]");
        } else {
            println!("No sessions found.");
            println!(
                "Sessions are stored in: {}",
                config.cortex_home.join("sessions").display()
            );
        }
        return Ok(());
    }

    // Apply date filtering if any date filters are specified
    let sessions = if days.is_some() || since.is_some() || until.is_some() {
        filter_sessions_by_date(sessions, days, since, until)?
    } else {
        sessions
    };

    // Apply search filter
    let sessions: Vec<_> = if let Some(query) = search {
        let query_lower = query.to_lowercase();
        sessions
            .into_iter()
            .filter(|s| {
                s.id.to_lowercase().contains(&query_lower)
                    || s.cwd
                        .to_string_lossy()
                        .to_lowercase()
                        .contains(&query_lower)
            })
            .collect()
    } else {
        sessions
    };

    // Note: favorites filter requires cortex-storage which tracks this info.
    // For now, log a message if favorites_only is requested but we can't filter.
    if favorites_only {
        // TODO: Integrate with cortex-storage SessionStorage to filter favorites
        // For now, this is a placeholder - favorites data is stored in cortex-storage
        // and would need to be cross-referenced with the rollout-based sessions.
        eprintln!("Note: --favorites filter requires session metadata from cortex-storage");
    }

    if sessions.is_empty() {
        if json_output {
            println!("[]");
        } else {
            println!("No sessions found matching the filters.");
        }
        return Ok(());
    }

    let current_dir = std::env::current_dir().ok();
    let filtered: Vec<_> = if show_all {
        sessions.iter().collect()
    } else {
        sessions
            .iter()
            .filter(|s| current_dir.as_ref().is_none_or(|cwd| s.cwd == *cwd))
            .collect()
    };

    let display_sessions = if filtered.is_empty() {
        &sessions
    } else {
        &filtered.iter().map(|s| (*s).clone()).collect()
    };

    // Apply limit
    let display_limit = limit.unwrap_or(15);

    // JSON output mode
    if json_output {
        let json_sessions: Vec<_> = display_sessions
            .iter()
            .take(display_limit)
            .map(|s| {
                serde_json::json!({
                    "id": s.id,
                    "timestamp": s.timestamp,
                    "model": s.model,
                    "cwd": s.cwd,
                    "message_count": s.message_count,
                    "git_branch": s.git_branch,
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&json_sessions)?);
        return Ok(());
    }

    let date_filter_desc = if days.is_some() || since.is_some() || until.is_some() {
        let mut parts = Vec::new();
        if let Some(d) = days {
            parts.push(format!("last {} days", d));
        }
        if let Some(s) = since {
            parts.push(format!("since {}", s));
        }
        if let Some(u) = until {
            parts.push(format!("until {}", u));
        }
        format!(" ({})", parts.join(", "))
    } else {
        String::new()
    };

    let search_desc = search
        .map(|s| format!(" [search: {}]", s))
        .unwrap_or_default();

    println!(
        "Recent Sessions{}{}{}:",
        if show_all { " (all)" } else { "" },
        date_filter_desc,
        search_desc
    );
    println!("{:-<80}", "");

    for session in display_sessions.iter().take(display_limit) {
        let model = session.model.as_deref().unwrap_or("unknown");
        // Display timestamp in ISO8601 format with UTC timezone suffix for clarity
        let date = if let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(&session.timestamp) {
            // Format as "YYYY-MM-DD HH:MM:SS UTC" for unambiguous timezone
            parsed
                .with_timezone(&chrono::Utc)
                .format("%Y-%m-%d %H:%M:%S UTC")
                .to_string()
        } else {
            // Fallback: use raw timestamp (already includes timezone info)
            session.timestamp.clone()
        };

        let branch_info = session
            .git_branch
            .as_ref()
            .map(|b| format!(" [{b}]"))
            .unwrap_or_default();

        println!(
            "{} | {} | {} msgs | {}{branch_info}",
            &session.id[..8.min(session.id.len())],
            date,
            session.message_count,
            model,
        );
        println!("  {}", session.cwd.display());
    }

    if display_sessions.len() > display_limit {
        println!(
            "\n... and {} more sessions",
            display_sessions.len() - display_limit
        );
    }

    println!("\nTo resume: cortex resume <session-id>");
    println!("          cortex resume --last");
    if !show_all {
        println!("          cortex sessions --all  (show all directories)");
    }
    println!("          cortex sessions --days 7  (show last 7 days)");
    println!("          cortex sessions --search <query>  (search sessions)");
    Ok(())
}

/// Returns the default text editor based on the operating system.
///
/// On Windows, defaults to `notepad` since Unix editors like `nano` are not available.
/// On Unix-like systems, checks `EDITOR` and `VISUAL` environment variables, then
/// falls back to `nano`.
fn get_default_editor() -> String {
    if cfg!(windows) {
        std::env::var("EDITOR")
            .or_else(|_| std::env::var("VISUAL"))
            .unwrap_or_else(|_| "notepad".to_string())
    } else {
        std::env::var("EDITOR")
            .or_else(|_| std::env::var("VISUAL"))
            .unwrap_or_else(|_| "nano".to_string())
    }
}

async fn show_config(config_cli: ConfigCommand) -> Result<()> {
    let config = cortex_engine::Config::default();

    if config_cli.json {
        let json = serde_json::json!({
            "model": config.model,
            "provider": config.model_provider_id,
            "cwd": config.cwd,
            "cortex_home": config.cortex_home,
        });
        println!("{}", serde_json::to_string_pretty(&json)?);
    } else if config_cli.edit {
        let config_path = config.cortex_home.join("config.toml");
        let editor = get_default_editor();

        if !config_path.exists() {
            // Create default config
            let default_config = r#"# Cortex CLI Configuration
# See https://docs.cortex.foundation/config for all options

[model]
# default = "claude-sonnet-4-20250514"
# provider = "anthropic"

# Context window configuration for cost control
# model_context_window: Maximum context window size in tokens (default: 128000)
# model_context_window = 128000

# model_auto_compact_token_limit: Token limit at which to trigger auto-compaction
# When the conversation reaches this limit, older messages will be compacted
# model_auto_compact_token_limit = 100000

[sandbox]
# mode = "workspace-write"

[approval]
# mode = "on-request"
"#;
            if let Some(parent) = config_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&config_path, default_config)?;
        }

        let status = std::process::Command::new(&editor)
            .arg(&config_path)
            .status()?;

        if !status.success() {
            eprintln!("Editor exited with error");
        }
    } else {
        println!("Cortex Configuration:");
        println!("  Model: {}", config.model);
        println!("  Provider: {}", config.model_provider_id);
        println!("  CWD: {}", config.cwd.display());
        println!("  Cortex Home: {}", config.cortex_home.display());

        // Also show TUI-specific settings (last selected model/provider)
        println!("\n  TUI Settings:");
        if let Some(config_dir) = dirs::config_dir() {
            let tui_config_path = config_dir.join("cortex").join("config.json");
            if tui_config_path.exists() {
                match std::fs::read_to_string(&tui_config_path) {
                    Ok(content) => match serde_json::from_str::<serde_json::Value>(&content) {
                        Ok(tui_config) => {
                            if let Some(last_model) =
                                tui_config.get("last_model").and_then(|v| v.as_str())
                            {
                                println!("    Last Model: {}", last_model);
                            }
                            if let Some(last_provider) =
                                tui_config.get("last_provider").and_then(|v| v.as_str())
                            {
                                println!("    Last Provider: {}", last_provider);
                            }
                        }
                        Err(_) => {
                            println!("    (unable to parse TUI config)");
                        }
                    },
                    Err(_) => {
                        println!("    (unable to read TUI config)");
                    }
                }
            } else {
                println!("    (no TUI config found)");
            }
        } else {
            println!("    (config directory not available)");
        }

        println!("\nUse --json for machine-readable output");
        println!("Use --edit to open config in your editor");
    }
    Ok(())
}

async fn list_features() -> Result<()> {
    println!("{:<30} {:<12} {:<8}", "Feature", "Stage", "Enabled");
    println!("{}", "-".repeat(52));

    // List known features - these would come from cortex_engine::features
    let features = [
        ("unified_exec", "stable", true),
        ("web_search", "beta", false),
        ("mcp_servers", "stable", true),
        ("rmcp_client", "experimental", false),
        ("plan_tool", "beta", true),
        ("ghost_snapshots", "experimental", false),
    ];

    for (name, stage, enabled) in features {
        println!("{name:<30} {stage:<12} {enabled:<8}");
    }

    Ok(())
}

/// Check for special IP addresses that may have security implications.
fn check_special_ip_address(host: &str) {
    let special_addresses = [
        (
            "0.0.0.0",
            "binds to all interfaces - accessible from network",
        ),
        (
            "255.255.255.255",
            "broadcast address - not recommended for servers",
        ),
        (
            "224.",
            "multicast address range - not recommended for servers",
        ),
        (
            "239.",
            "multicast address range - not recommended for servers",
        ),
    ];

    for (pattern, warning) in special_addresses {
        if host == pattern || host.starts_with(pattern) {
            eprintln!("Warning: {} - {}", host, warning);
            break;
        }
    }
}

/// Validate the host address format.
fn validate_host_address(host: &str) -> Result<()> {
    // Try parsing as IPv4
    if host.parse::<std::net::Ipv4Addr>().is_ok() {
        return Ok(());
    }
    // Try parsing as IPv6
    if host.parse::<std::net::Ipv6Addr>().is_ok() {
        return Ok(());
    }
    // Try parsing as a socket address (ip:port) and extract just the ip
    if let Ok(_) = format!("{}:0", host).parse::<std::net::SocketAddr>() {
        return Ok(());
    }

    // Provide helpful error message
    bail!(
        "Invalid host address: '{}'\n\n\
        The host must be a valid IP address. Examples:\n\
          127.0.0.1  - Listen on localhost only (most secure)\n\
          0.0.0.0    - Listen on all interfaces\n\
          ::1        - IPv6 localhost\n\
          192.168.1.100 - Specific network interface\n\n\
        Note: Hostnames (like 'localhost') are not supported. Use an IP address instead.",
        host
    );
}

async fn run_serve(serve_cli: ServeCommand) -> Result<()> {
    use cortex_engine::MdnsService;

    // Validate host address format
    validate_host_address(&serve_cli.host)?;

    // Check for special IP addresses
    check_special_ip_address(&serve_cli.host);

    let config = cortex_app_server::ServerConfig {
        listen_addr: format!("{}:{}", serve_cli.host, serve_cli.port),
        ..Default::default()
    };

    println!(
        "Starting Cortex server on {}:{}",
        serve_cli.host, serve_cli.port
    );

    // Setup mDNS advertising if enabled
    let mut mdns_service = if serve_cli.mdns && !serve_cli.no_mdns {
        let mut mdns = MdnsService::new();
        let service_name = serve_cli.mdns_name.unwrap_or_else(|| {
            hostname::get()
                .map(|h| h.to_string_lossy().to_string())
                .unwrap_or_else(|_| "cortex-server".to_string())
        });

        match mdns.advertise(serve_cli.port, &service_name).await {
            Ok(info) => {
                println!("mDNS: Advertising as '{}' on port {}", info.name, info.port);
                Some(mdns)
            }
            Err(e) => {
                eprintln!("Warning: Failed to start mDNS advertising: {e}");
                None
            }
        }
    } else {
        None
    };

    // Set up signal handlers for graceful shutdown (works with systemd)
    let shutdown = async {
        // Handle Ctrl+C
        let ctrl_c = async {
            tokio::signal::ctrl_c()
                .await
                .expect("Failed to install Ctrl+C handler");
        };

        // Handle SIGTERM (Unix only) - important for systemd
        #[cfg(unix)]
        let terminate = async {
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("Failed to install SIGTERM handler")
                .recv()
                .await;
        };

        #[cfg(not(unix))]
        let terminate = std::future::pending::<()>();

        tokio::select! {
            _ = ctrl_c => {
                println!("\nReceived Ctrl+C, shutting down gracefully...");
            }
            _ = terminate => {
                println!("\nReceived SIGTERM, shutting down gracefully...");
            }
        }
    };

    // Run the server with graceful shutdown
    let result = cortex_app_server::run_with_shutdown(config, shutdown).await;

    // Stop mDNS advertising on shutdown
    if let Some(ref mut mdns) = mdns_service {
        if let Err(e) = mdns.stop_advertising().await {
            eprintln!("Warning: Failed to stop mDNS advertising: {e}");
        }
    }

    println!("Server stopped");
    result.map_err(Into::into)
}

async fn run_servers(servers_cli: ServersCommand) -> Result<()> {
    use cortex_engine::MdnsBrowser;
    use std::time::Duration;

    println!("Discovering Cortex servers on local network...");
    println!();

    let browser = MdnsBrowser::with_timeout(Duration::from_secs(servers_cli.timeout)).await?;
    let services = browser.browse().await?;

    if services.is_empty() {
        println!("No Cortex servers found on the local network.");
        println!();
        println!("Tip: Start a server with mDNS advertising:");
        println!("  cortex serve --mdns");
        return Ok(());
    }

    if servers_cli.json {
        let json_services: Vec<_> = services
            .iter()
            .map(|s| {
                serde_json::json!({
                    "name": s.display_name(),
                    "host": s.host,
                    "port": s.port,
                    "addresses": s.addresses.iter().map(|a| a.to_string()).collect::<Vec<_>>(),
                    "url": s.url(),
                    "version": s.version(),
                    "user": s.user(),
                    "machine_hostname": s.machine_hostname(),
                    "server_id": s.server_id(),
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&json_services)?);
    } else {
        println!("Found {} Cortex server(s):", services.len());
        println!("{:-<70}", "");

        for service in &services {
            println!("  Name: {}", service.display_name());
            if let Some(url) = service.url() {
                println!("  URL:  {url}");
            }
            if let Some(version) = service.version() {
                println!("  Version: {version}");
            }
            if let Some(user) = service.user() {
                println!("  User: {user}");
            }
            if let Some(hostname) = service.machine_hostname() {
                println!("  Host: {hostname}");
            }
            println!();
        }
    }

    Ok(())
}

/// Check for updates in the background (non-blocking).
/// Prints a notice if an update is available (only once per version).
async fn check_for_updates_background() {
    use cortex_update::{CURRENT_VERSION, UpdateConfig, UpdateManager};

    // Load config to check if already notified for this version
    let mut config = UpdateConfig::load();

    // Skip if updates are disabled
    if !config.should_check_on_startup() {
        return;
    }

    // Create update manager
    let manager = match UpdateManager::with_config(config.clone()) {
        Ok(m) => m,
        Err(_) => return,
    };

    // Check for updates (uses cache if fresh, otherwise hits network)
    match manager.check_update().await {
        Ok(Some(info)) => {
            // Check if we already notified for this version
            if config.last_notified_version.as_deref() == Some(&info.latest_version) {
                return; // Already notified, don't spam
            }

            // Show notification
            eprintln!(
                "\n\x1b[33m┃\x1b[0m Update available: v{} → v{} (run `cortex upgrade`)\n",
                CURRENT_VERSION, info.latest_version
            );

            // Save that we notified for this version
            config.last_notified_version = Some(info.latest_version);
            let _ = config.save(); // Ignore save errors
        }
        Ok(None) => {
            // Already on latest, clear notification state
            if config.last_notified_version.is_some() {
                config.last_notified_version = None;
                let _ = config.save();
            }
        }
        Err(_) => {
            // Network error or other issue, silently ignore
        }
    }
}

/// Run the prompts command.
async fn run_prompts(prompts_cli: PromptsCommand) -> Result<()> {
    let cortex_home = dirs::config_dir()
        .map(|d| d.join("cortex"))
        .unwrap_or_else(|| PathBuf::from(".cortex"));
    let prompts_dir = cortex_home.join("prompts");

    match prompts_cli.action {
        PromptsSubcommand::List => {
            println!("Saved Prompts:");
            println!("{}", "-".repeat(40));

            if !prompts_dir.exists() {
                println!("  (no prompts saved)");
                println!();
                println!("To add a prompt: cortex prompts add <name> --content \"your prompt\"");
                return Ok(());
            }

            let mut found = false;
            for entry in std::fs::read_dir(&prompts_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.extension().is_some_and(|e| e == "txt" || e == "md") {
                    let name = path.file_stem().unwrap_or_default().to_string_lossy();
                    let metadata = std::fs::metadata(&path)?;
                    let size = metadata.len();
                    println!("  {} ({} bytes)", name, size);
                    found = true;
                }
            }

            if !found {
                println!("  (no prompts saved)");
            }

            println!();
            println!("Prompts are stored in: {}", prompts_dir.display());
        }
        PromptsSubcommand::Show { name } => {
            let prompt_path = prompts_dir.join(format!("{}.txt", name));
            if !prompt_path.exists() {
                let prompt_path_md = prompts_dir.join(format!("{}.md", name));
                if prompt_path_md.exists() {
                    let content = std::fs::read_to_string(&prompt_path_md)?;
                    println!("{}", content);
                } else {
                    bail!("Prompt '{}' not found", name);
                }
            } else {
                let content = std::fs::read_to_string(&prompt_path)?;
                println!("{}", content);
            }
        }
        PromptsSubcommand::Add { name, content } => {
            std::fs::create_dir_all(&prompts_dir)?;

            let content = if let Some(c) = content {
                c
            } else {
                // Read from stdin
                use std::io::Read;
                let mut buffer = String::new();
                std::io::stdin().read_to_string(&mut buffer)?;
                buffer
            };

            let prompt_path = prompts_dir.join(format!("{}.txt", name));
            std::fs::write(&prompt_path, &content)?;
            println!("Prompt '{}' saved to {}", name, prompt_path.display());
        }
        PromptsSubcommand::Remove { name } => {
            let prompt_path = prompts_dir.join(format!("{}.txt", name));
            let prompt_path_md = prompts_dir.join(format!("{}.md", name));

            if prompt_path.exists() {
                std::fs::remove_file(&prompt_path)?;
                println!("Prompt '{}' removed", name);
            } else if prompt_path_md.exists() {
                std::fs::remove_file(&prompt_path_md)?;
                println!("Prompt '{}' removed", name);
            } else {
                bail!("Prompt '{}' not found", name);
            }
        }
    }

    Ok(())
}

/// Run the hook command.
async fn run_hook(hook_cli: HookCommand) -> Result<()> {
    let git_dir = std::env::current_dir()?.join(".git");
    let hooks_dir = git_dir.join("hooks");

    if !git_dir.exists() {
        bail!("Not a git repository (or any of the parent directories)");
    }

    match hook_cli.action {
        HookSubcommand::List => {
            println!("Git Hooks:");
            println!("{}", "-".repeat(40));

            if !hooks_dir.exists() {
                println!("  (no hooks directory)");
                return Ok(());
            }

            let hook_types = [
                "pre-commit",
                "prepare-commit-msg",
                "commit-msg",
                "post-commit",
                "pre-push",
                "pre-rebase",
                "post-checkout",
                "post-merge",
            ];

            let mut found = false;
            for hook_type in hook_types {
                let hook_path = hooks_dir.join(hook_type);
                if hook_path.exists() {
                    let is_cortex = std::fs::read_to_string(&hook_path)
                        .map(|c| c.contains("cortex"))
                        .unwrap_or(false);
                    let status = if is_cortex {
                        "(cortex managed)"
                    } else {
                        "(custom)"
                    };
                    println!("  {} {}", hook_type, status);
                    found = true;
                }
            }

            if !found {
                println!("  (no hooks installed)");
            }

            println!();
            println!("Hooks directory: {}", hooks_dir.display());
        }
        HookSubcommand::Install { hook_type, command } => {
            std::fs::create_dir_all(&hooks_dir)?;

            let hook_path = hooks_dir.join(&hook_type);
            let cmd = command
                .unwrap_or_else(|| format!("cortex exec \"Review changes for {}\"", hook_type));

            let hook_content = format!(
                r#"#!/bin/sh
# Cortex CLI hook - {}
# Auto-generated by cortex hook install

{}
"#,
                hook_type, cmd
            );

            std::fs::write(&hook_path, &hook_content)?;

            // Make executable on Unix
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(&hook_path)?.permissions();
                perms.set_mode(0o755);
                std::fs::set_permissions(&hook_path, perms)?;
            }

            println!("Hook '{}' installed at {}", hook_type, hook_path.display());
        }
        HookSubcommand::Uninstall { hook_type } => {
            let hook_path = hooks_dir.join(&hook_type);

            if !hook_path.exists() {
                bail!("Hook '{}' is not installed", hook_type);
            }

            std::fs::remove_file(&hook_path)?;
            println!("Hook '{}' uninstalled", hook_type);
        }
        HookSubcommand::Run { hook_type } => {
            let hook_path = hooks_dir.join(&hook_type);

            if !hook_path.exists() {
                bail!("Hook '{}' is not installed", hook_type);
            }

            println!("Running hook '{}'...", hook_type);

            let status = std::process::Command::new(&hook_path)
                .current_dir(std::env::current_dir()?)
                .status()?;

            if status.success() {
                println!("Hook '{}' completed successfully", hook_type);
            } else {
                bail!(
                    "Hook '{}' failed with exit code: {:?}",
                    hook_type,
                    status.code()
                );
            }
        }
    }

    Ok(())
}
