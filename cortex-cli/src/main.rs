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
use clap::builder::styling::{AnsiColor, Effects, Styles};
use clap::{Args, CommandFactory, Parser, Subcommand};
use clap_complete::{Shell, generate};
use std::io;
use std::path::PathBuf;

/// Build-time version string with commit hash and build date.
fn get_long_version() -> &'static str {
    // Build-time environment variables from build.rs
    const VERSION: &str = env!("CARGO_PKG_VERSION");
    const GIT_HASH: &str = option_env!("CORTEX_GIT_HASH").unwrap_or("unknown");
    const BUILD_DATE: &str = option_env!("CORTEX_BUILD_DATE").unwrap_or("unknown");

    // Use a static to avoid allocations on every call
    static LONG_VERSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    LONG_VERSION.get_or_init(|| format!("{} ({} {})", VERSION, GIT_HASH, BUILD_DATE))
}

/// Cortex CLI styled help theme.
/// Uses a modern color scheme with cyan accents for a beautiful terminal experience.
fn get_styles() -> Styles {
    Styles::styled()
        // Headers (USAGE, COMMANDS, OPTIONS) - Bold cyan
        .header(AnsiColor::Cyan.on_default() | Effects::BOLD)
        // Usage line - Green
        .usage(AnsiColor::Green.on_default() | Effects::BOLD)
        // Literals (command names, flag names) - Bold green
        .literal(AnsiColor::Green.on_default() | Effects::BOLD)
        // Placeholders (<VALUE>, [ARGS]) - Yellow
        .placeholder(AnsiColor::Yellow.on_default())
        // Errors - Bold red
        .error(AnsiColor::Red.on_default() | Effects::BOLD)
        // Valid values - Cyan
        .valid(AnsiColor::Cyan.on_default())
        // Invalid values - Yellow
        .invalid(AnsiColor::Yellow.on_default())
}

use cortex_cli::acp_cmd::AcpCli;
use cortex_cli::agent_cmd::AgentCli;
use cortex_cli::debug_cmd::DebugCli;
use cortex_cli::exec_cmd::ExecCli;
use cortex_cli::export_cmd::ExportCommand;
use cortex_cli::feedback_cmd::FeedbackCli;
use cortex_cli::github_cmd::GitHubCli;
use cortex_cli::import_cmd::ImportCommand;
use cortex_cli::lock_cmd::LockCli;
use cortex_cli::login::{
    read_api_key_from_stdin, run_login_status, run_login_with_api_key, run_login_with_device_code,
    run_logout,
};
use cortex_cli::mcp_cmd::McpCli;
use cortex_cli::models_cmd::ModelsCli;
use cortex_cli::plugin_cmd::PluginCli;
use cortex_cli::pr_cmd::PrCli;
use cortex_cli::run_cmd::RunCli;
use cortex_cli::scrape_cmd::ScrapeCommand;
use cortex_cli::stats_cmd::StatsCli;
use cortex_cli::styled_output::{print_error, print_info, print_success, print_warning};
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
const AFTER_HELP: &str = color_print::cstr!(
    r#"
<cyan,bold>ENVIRONMENT VARIABLES:</>
    <green,bold>CORTEX_HOME</>          Override config directory (default: ~/.config/cortex)
    <green,bold>CORTEX_API_KEY</>       API key (alternative to --with-api-key)
    <green,bold>CORTEX_MODEL</>         Default model (alternative to --model)
    <green,bold>CORTEX_LOG_LEVEL</>     Log verbosity (error, warn, info, debug, trace)
    <green,bold>NO_COLOR</>             Disable colored output (set to '1' or 'true')
    <green,bold>VISUAL</>               Editor for /edit command (fallback: EDITOR)
    <green,bold>EDITOR</>               Fallback editor if VISUAL is not set

<cyan,bold>PATHS:</>
    <green,bold>Config file</>   ~/.config/cortex/config.toml
    <green,bold>Sessions</>      ~/.local/share/cortex/sessions/
    <green,bold>Logs</>          ~/.cache/cortex/logs/
    <green,bold>Agents</>        ~/.cortex/agents/ (personal), .cortex/agents/ (project)

<cyan,bold>QUICK START:</>
    <yellow>cortex</>                         Start interactive TUI
    <yellow>cortex</> <dim>"fix the bug"</>          Start TUI with initial prompt
    <yellow>cortex run</> <dim>"explain this"</>     Non-interactive single request
    <yellow>cortex exec</> <dim>"run tests"</>       Headless execution for CI/CD
    <yellow>cortex resume --last</>           Continue most recent session

<cyan,bold>LEARN MORE:</>
    Documentation:   <blue,underline>https://docs.cortex.foundation</>
    Report issues:   <blue,underline>https://github.com/CortexLM/cortex-cli/issues</>
"#
);

/// Before-help section with ASCII art banner.
const BEFORE_HELP: &str = color_print::cstr!(
    r#"
<cyan,bold>   ██████╗ ██████╗ ██████╗ ████████╗███████╗██╗  ██╗</>
<cyan,bold>  ██╔════╝██╔═══██╗██╔══██╗╚══██╔══╝██╔════╝╚██╗██╔╝</>
<cyan,bold>  ██║     ██║   ██║██████╔╝   ██║   █████╗   ╚███╔╝ </>
<cyan,bold>  ██║     ██║   ██║██╔══██╗   ██║   ██╔══╝   ██╔██╗ </>
<cyan,bold>  ╚██████╗╚██████╔╝██║  ██║   ██║   ███████╗██╔╝ ██╗</>
<cyan,bold>   ╚═════╝ ╚═════╝ ╚═╝  ╚═╝   ╚═╝   ╚══════╝╚═╝  ╚═╝</>
<dim>                 AI-Powered Coding Agent</>
"#
);

/// Color output mode for CLI.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum ColorMode {
    /// Automatically detect if output is a terminal
    #[default]
    Auto,
    /// Always output with colors
    Always,
    /// Never output with colors
    Never,
}

/// Cortex CLI - AI Coding Agent
///
/// If no subcommand is specified, starts the interactive TUI.
#[derive(Parser)]
#[command(name = "cortex")]
#[command(author, version, long_version = get_long_version())]
#[command(about = "Cortex - AI Coding Agent", long_about = None)]
#[command(
    styles = get_styles(),
    subcommand_negates_reqs = true,
    override_usage = "cortex [OPTIONS] [PROMPT]\n       cortex [OPTIONS] <COMMAND> [ARGS]",
    before_help = BEFORE_HELP,
    after_help = AFTER_HELP
)]
struct Cli {
    #[clap(flatten)]
    pub config_overrides: CliConfigOverrides,

    /// Enable verbose output (same as --log-level debug)
    #[arg(long = "verbose", short = 'v', global = true)]
    verbose: bool,

    /// Enable trace-level logging for debugging
    #[arg(long = "trace", global = true)]
    trace: bool,

    /// Control color output: auto (default), always, or never
    #[arg(long = "color", global = true, value_enum, default_value_t = ColorMode::Auto)]
    color: ColorMode,

    #[clap(flatten)]
    interactive: InteractiveArgs,

    #[command(subcommand)]
    command: Option<Commands>,
}

/// Arguments for interactive mode.
#[derive(Args, Debug, Default)]
struct InteractiveArgs {
    // ═══════════════════════════════════════════════════════════════════════════
    // Model Configuration
    // ═══════════════════════════════════════════════════════════════════════════
    /// Model to use (e.g., claude-sonnet-4-20250514, gpt-4o, gemini-2.0-flash)
    #[arg(short, long, help_heading = "Model Configuration")]
    model: Option<String>,

    /// Use open-source/local LLM providers instead of cloud APIs.
    /// Supported providers:
    ///   ollama     - Ollama local LLM server (default port: 11434)
    ///   lmstudio   - LM Studio local server
    ///   llamacpp   - llama.cpp server
    ///   vllm       - vLLM inference server
    ///   openrouter - OpenRouter API (cloud, supports many OSS models)
    #[arg(
        long = "oss",
        default_value_t = false,
        help_heading = "Model Configuration"
    )]
    oss: bool,

    /// Configuration profile from config.toml
    #[arg(long = "profile", short = 'p', help_heading = "Model Configuration")]
    config_profile: Option<String>,

    // ═══════════════════════════════════════════════════════════════════════════
    // Security & Sandbox
    // ═══════════════════════════════════════════════════════════════════════════
    /// Select the sandbox policy for shell commands
    #[arg(long = "sandbox", short = 's', help_heading = "Security")]
    sandbox_mode: Option<String>,

    /// Set the approval policy for tool executions.
    /// Valid values:
    ///   ask    - Always ask for approval before executing tools
    ///   medium - Ask for approval only for risky operations
    ///   low    - Rarely ask for approval (only for dangerous operations)
    ///   yolo   - Never ask for approval (DANGEROUS: use with caution)
    #[arg(
        long = "ask-for-approval",
        short = 'a',
        value_name = "POLICY",
        help_heading = "Security"
    )]
    approval_policy: Option<String>,

    /// Enable fully automatic mode with sandboxed execution.
    /// Combines approval_policy=yolo with workspace-write sandbox restrictions.
    /// The sandbox ensures operations are confined to the workspace directory.
    /// Best suited for automated CI/CD pipelines and non-destructive scripted workflows.
    /// For interactive use, consider --ask-for-approval=medium instead.
    #[arg(long = "full-auto", default_value_t = false, help_heading = "Security")]
    full_auto: bool,

    /// Skip all confirmation prompts and execute commands without sandboxing. DANGEROUS!
    #[arg(
        long = "dangerously-bypass-approvals-and-sandbox",
        alias = "yolo",
        default_value_t = false,
        conflicts_with_all = ["approval_policy", "full_auto"],
        help_heading = "Security"
    )]
    dangerously_bypass_approvals_and_sandbox: bool,

    // ═══════════════════════════════════════════════════════════════════════════
    // Workspace & Files
    // ═══════════════════════════════════════════════════════════════════════════
    /// Tell the agent to use the specified directory as its working root
    #[arg(
        long = "cd",
        short = 'C',
        value_name = "DIR",
        help_heading = "Workspace"
    )]
    cwd: Option<PathBuf>,

    /// Additional directories that should be writable
    #[arg(long = "add-dir", value_name = "DIR", help_heading = "Workspace")]
    add_dir: Vec<PathBuf>,

    /// Image files to attach to the initial prompt
    #[arg(long = "image", short = 'i', value_delimiter = ',', num_args = 1.., help_heading = "Workspace")]
    images: Vec<PathBuf>,

    // ═══════════════════════════════════════════════════════════════════════════
    // Features
    // ═══════════════════════════════════════════════════════════════════════════
    /// Enable web search capability for the agent.
    /// When enabled, the agent can:
    ///   - Search the web for up-to-date information and documentation
    ///   - Find code examples and best practices
    ///   - Look up library/API documentation
    ///   - Research error messages and solutions
    ///
    /// Search behavior:
    ///   - Uses multiple search engines (Bing, DuckDuckGo) for diverse results
    ///   - Results are automatically filtered for relevance and quality
    ///   - Summaries are extracted and integrated into the conversation context
    ///   - Safe search is enabled by default
    ///
    /// Requires network access. Results may be cached for performance.
    /// Use --search-limit to control the number of results.
    /// Use --search-domains to restrict search to specific domains.
    #[arg(long = "search", default_value_t = false, help_heading = "Features")]
    web_search: bool,

    /// Limit web search to specific domains (comma-separated).
    /// Example: --search-domains "docs.rs,crates.io,stackoverflow.com"
    /// Only effective when --search is enabled.
    #[arg(
        long = "search-domains",
        value_delimiter = ',',
        help_heading = "Features"
    )]
    search_domains: Vec<String>,

    /// Maximum number of search results to retrieve (default: 5).
    /// Higher values provide more context but increase latency and token usage.
    /// Only effective when --search is enabled.
    #[arg(long = "search-limit", default_value_t = 5, help_heading = "Features")]
    search_limit: u8,

    /// Filter search results to recent content.
    /// Useful for finding up-to-date documentation or recent discussions.
    /// Only effective when --search is enabled.
    #[arg(
        long = "search-recent",
        default_value_t = false,
        help_heading = "Features"
    )]
    search_recent: bool,

    /// Enable one or more experimental features for this session.
    /// Features can be specified multiple times: --enable-feature web_search --enable-feature plan_tool
    /// This overrides feature flags for the current run only (no persistent config change).
    /// Available features: web_search, plan_tool, ghost_snapshots, rmcp_client
    #[arg(long = "enable-feature", value_name = "FEATURE", action = clap::ArgAction::Append, help_heading = "Features")]
    enable_features: Vec<String>,

    // ═══════════════════════════════════════════════════════════════════════════
    // Debugging & Output
    // ═══════════════════════════════════════════════════════════════════════════
    /// Set log verbosity level (error, warn, info, debug, trace)
    /// Can also be set via CORTEX_LOG_LEVEL environment variable
    #[arg(
        long = "log-level",
        short = 'L',
        value_enum,
        default_value = "info",
        help_heading = "Debugging"
    )]
    log_level: LogLevel,

    /// Enable debug mode: writes ALL trace-level logs to ./debug.txt
    /// This captures all Rust logs, tracing events, and internal diagnostics
    /// to help troubleshoot issues when the agent doesn't return expected output.
    #[arg(long = "debug", help_heading = "Debugging")]
    debug: bool,

    /// Initial prompt (if no subcommand).
    /// Prompts starting with a dash (e.g., "--help explain this") are supported.
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    prompt: Vec<String>,
}

// Command category display names for styled help output
const CAT_EXECUTION: &str = "Execution Modes";
const CAT_SESSION: &str = "Session Management";
const CAT_AUTH: &str = "Authentication";
const CAT_EXTENSION: &str = "Extensibility";
const CAT_CONFIG: &str = "Configuration";
const CAT_UTILITIES: &str = "Utilities";
const CAT_ADVANCED: &str = "Advanced";

#[derive(Subcommand)]
enum Commands {
    /// Initialize AGENTS.md in the current directory.
    /// Creates a project-specific configuration file for AI agents.
    Init(InitCommand),

    // ═══════════════════════════════════════════════════════════════════════════
    // Execution Modes
    // ═══════════════════════════════════════════════════════════════════════════
    /// Run Cortex non-interactively with advanced options
    #[command(visible_alias = "r", display_order = 1)]
    #[command(next_help_heading = CAT_EXECUTION)]
    Run(RunCli),

    /// Execute in headless mode (for CI/CD, scripts, automation)
    #[command(visible_alias = "e", display_order = 2)]
    #[command(next_help_heading = CAT_EXECUTION)]
    Exec(ExecCli),

    // ═══════════════════════════════════════════════════════════════════════════
    // Session Management
    // ═══════════════════════════════════════════════════════════════════════════
    /// Resume a previous interactive session
    #[command(display_order = 10)]
    #[command(next_help_heading = CAT_SESSION)]
    Resume(ResumeCommand),

    /// List previous sessions
    #[command(display_order = 11)]
    #[command(next_help_heading = CAT_SESSION)]
    Sessions(SessionsCommand),

    /// Export a session to JSON format
    #[command(display_order = 12)]
    #[command(next_help_heading = CAT_SESSION)]
    Export(ExportCommand),

    /// Import a session from JSON file or URL
    #[command(display_order = 13)]
    #[command(next_help_heading = CAT_SESSION)]
    Import(ImportCommand),

    /// Delete a session
    #[command(display_order = 14)]
    #[command(next_help_heading = CAT_SESSION)]
    Delete(DeleteCommand),

    // ═══════════════════════════════════════════════════════════════════════════
    // Authentication
    // ═══════════════════════════════════════════════════════════════════════════
    /// Authenticate with Cortex API
    #[command(display_order = 20)]
    #[command(next_help_heading = CAT_AUTH)]
    Login(LoginCommand),

    /// Remove stored authentication credentials
    #[command(display_order = 21)]
    #[command(next_help_heading = CAT_AUTH)]
    Logout(LogoutCommand),

    /// Show currently authenticated user
    #[command(display_order = 22)]
    #[command(next_help_heading = CAT_AUTH)]
    Whoami,

    // ═══════════════════════════════════════════════════════════════════════════
    // Extensibility (Agents, MCP, Plugins)
    // ═══════════════════════════════════════════════════════════════════════════
    /// Manage agents (list, create, show)
    #[command(display_order = 30)]
    #[command(next_help_heading = CAT_EXTENSION)]
    Agent(AgentCli),

    /// Manage MCP (Model Context Protocol) servers
    #[command(display_order = 31)]
    #[command(next_help_heading = CAT_EXTENSION)]
    Mcp(McpCli),

    /// Run the MCP server (stdio transport)
    #[command(display_order = 32, hide = true)]
    #[command(next_help_heading = CAT_EXTENSION)]
    McpServer,

    /// Start ACP server for IDE integration (e.g., Zed)
    #[command(display_order = 33)]
    #[command(next_help_heading = CAT_EXTENSION)]
    Acp(AcpCli),

    // ═══════════════════════════════════════════════════════════════════════════
    // Configuration
    // ═══════════════════════════════════════════════════════════════════════════
    /// Show or edit configuration
    #[command(display_order = 40)]
    #[command(next_help_heading = CAT_CONFIG)]
    Config(ConfigCommand),

    /// List available models
    #[command(display_order = 41)]
    #[command(next_help_heading = CAT_CONFIG)]
    Models(ModelsCli),

    /// Inspect feature flags
    #[command(display_order = 42)]
    #[command(next_help_heading = CAT_CONFIG)]
    Features(FeaturesCommand),

    // ═══════════════════════════════════════════════════════════════════════════
    // Utilities
    // ═══════════════════════════════════════════════════════════════════════════
    /// GitHub integration (actions, workflows)
    #[command(visible_alias = "gh", display_order = 50)]
    #[command(next_help_heading = CAT_UTILITIES)]
    Github(GitHubCli),

    /// Checkout a pull request
    #[command(display_order = 51)]
    #[command(next_help_heading = CAT_UTILITIES)]
    Pr(PrCli),

    /// Scrape web content to markdown/text/html
    #[command(display_order = 52)]
    #[command(next_help_heading = CAT_UTILITIES)]
    Scrape(ScrapeCommand),

    /// Show usage statistics
    #[command(display_order = 53)]
    #[command(next_help_heading = CAT_UTILITIES)]
    Stats(StatsCli),

    /// Generate shell completion scripts
    #[command(display_order = 54)]
    #[command(next_help_heading = CAT_UTILITIES)]
    Completion(CompletionCommand),

    // ═══════════════════════════════════════════════════════════════════════════
    // Advanced
    // ═══════════════════════════════════════════════════════════════════════════
    /// Run commands within a Cortex-provided sandbox
    #[command(visible_alias = "sb", display_order = 60)]
    #[command(next_help_heading = CAT_ADVANCED)]
    Sandbox(SandboxArgs),

    /// Run the HTTP API server (for desktop/web integration)
    #[command(display_order = 61)]
    #[command(next_help_heading = CAT_ADVANCED)]
    Serve(ServeCommand),

    /// Discover Cortex servers on the local network
    #[command(display_order = 62)]
    #[command(next_help_heading = CAT_ADVANCED)]
    Servers(ServersCommand),

    /// View prompt history from past sessions
    #[command(display_order = 63)]
    #[command(next_help_heading = CAT_ADVANCED)]
    History(HistoryCommand),

    /// Check for and install updates
    #[command(display_order = 70)]
    #[command(next_help_heading = CAT_ADVANCED)]
    Upgrade(UpgradeCli),

    /// Uninstall Cortex CLI
    #[command(display_order = 71)]
    #[command(next_help_heading = CAT_ADVANCED)]
    Uninstall(UninstallCli),

    /// Debug and diagnostic commands
    #[command(display_order = 99)]
    #[command(next_help_heading = CAT_ADVANCED)]
    Debug(DebugCli),

    /// Manage plugins
    #[command(visible_alias = "plugins")]
    Plugin(PluginCli),

    /// Submit feedback and bug reports
    #[command(visible_alias = "report")]
    Feedback(FeedbackCli),

    /// Lock/protect sessions from deletion
    #[command(visible_alias = "protect")]
    Lock(LockCli),

    /// List and manage background tasks and running processes
    #[command(visible_alias = "tasks")]
    Jobs(JobsCommand),

    /// Queue prompts for batch processing
    Queue(QueueCommand),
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

    /// Provide API token directly (for CI/CD automation).
    /// Example: cortex login --token "my-api-token"
    #[arg(long = "token", value_name = "TOKEN", conflicts_with = "with_api_key")]
    token: Option<String>,

    /// Use device code authentication flow
    #[arg(long = "device-auth")]
    use_device_code: bool,

    /// Use enterprise SSO authentication.
    /// Opens browser for SSO login flow.
    #[arg(long = "sso")]
    use_sso: bool,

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

    /// Log out from all logged in accounts.
    /// Clears all stored credentials including keyring and encrypted files.
    #[arg(long = "all")]
    all: bool,
}

/// Completion command.
#[derive(Args)]
struct CompletionCommand {
    /// Shell to generate completions for.
    /// If not specified, attempts to detect from $SHELL environment variable.
    /// Falls back to bash if detection fails.
    #[arg(value_enum)]
    shell: Option<Shell>,

    /// Install completions to your shell configuration file.
    /// This will append an eval command to your shell's rc file
    /// (e.g., ~/.bashrc, ~/.zshrc) to enable tab completion.
    #[arg(long = "install")]
    install: bool,
}

/// Init command - initialize AGENTS.md.
#[derive(Args)]
struct InitCommand {
    /// Force overwrite if AGENTS.md already exists.
    #[arg(short = 'f', long = "force")]
    force: bool,

    /// Accept defaults without prompting (non-interactive mode).
    /// Useful for scripting and automation.
    #[arg(short = 'y', long = "yes")]
    yes: bool,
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

    /// Show interactive picker to select from recent sessions
    #[arg(long = "pick", default_value_t = false, conflicts_with_all = ["session_id", "last"])]
    pick: bool,

    /// Show all sessions (disables cwd filtering)
    #[arg(long = "all", default_value_t = false)]
    all: bool,

    /// Do not persist session changes (incompatible with resume, will error).
    /// This flag is invalid for `resume` command since resuming inherently
    /// requires session persistence (#2197).
    #[arg(long = "no-session", default_value_t = false)]
    no_session: bool,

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

/// Delete command - delete a session.
#[derive(Args)]
struct DeleteCommand {
    /// Session ID to delete (full UUID or 8-character prefix)
    #[arg(required = true)]
    session_id: String,

    /// Skip confirmation prompt
    #[arg(long, short = 'y')]
    yes: bool,

    /// Force deletion even if session is locked
    #[arg(long, short = 'f')]
    force: bool,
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

    #[command(subcommand)]
    action: Option<ConfigSubcommand>,
}

/// Config subcommands.
#[derive(Subcommand)]
enum ConfigSubcommand {
    /// Get a configuration value
    Get(ConfigGetArgs),

    /// Set a configuration value
    Set(ConfigSetArgs),

    /// Unset (remove) a configuration value
    Unset(ConfigUnsetArgs),
}

/// Arguments for config get.
#[derive(Args)]
struct ConfigGetArgs {
    /// Configuration key to get (e.g., model, provider)
    key: String,
}

/// Arguments for config set.
#[derive(Args)]
struct ConfigSetArgs {
    /// Configuration key (e.g., model, provider)
    key: String,

    /// Value to set
    value: String,
}

/// Arguments for config unset.
#[derive(Args)]
struct ConfigUnsetArgs {
    /// Configuration key to remove
    key: String,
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
    List(FeaturesListArgs),
}

/// Arguments for features list command.
#[derive(Args)]
struct FeaturesListArgs {
    /// Show detailed descriptions and documentation links for each feature
    #[arg(long, short = 'v')]
    verbose: bool,

    /// Output as JSON
    #[arg(long)]
    json: bool,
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

    /// Authentication token for API access.
    /// When set, clients must provide this token to access the API.
    /// The token is masked in all error messages and logs.
    #[arg(long = "auth-token")]
    auth_token: Option<String>,

    /// Enable CORS (Cross-Origin Resource Sharing) for all origins.
    /// This allows web browsers to make requests from any domain.
    #[arg(long)]
    cors: bool,

    /// Allowed CORS origin(s). Can be specified multiple times.
    /// Example: --cors-origin "https://myapp.com" --cors-origin "https://localhost:3000"
    /// If not specified but --cors is used, allows all origins (*).
    #[arg(long = "cors-origin", value_name = "ORIGIN")]
    cors_origins: Vec<String>,

    /// Enable mDNS service discovery (advertise on local network)
    #[arg(long = "mdns", default_value_t = false)]
    mdns: bool,

    /// Disable mDNS service discovery
    #[arg(long = "no-mdns", default_value_t = false, conflicts_with = "mdns")]
    no_mdns: bool,

    /// Custom service name for mDNS advertising
    #[arg(long = "mdns-name")]
    mdns_name: Option<String>,

    /// Enable request access logging to stderr.
    /// When enabled, logs each incoming request with method, path, status, and duration.
    /// Format: "GET /api/v1/health 200 OK 1.23ms"
    #[arg(long = "access-log", default_value_t = false)]
    access_log: bool,

    /// Access log format: common, combined, or json.
    /// - common: "GET /path 200 1.23ms"
    /// - combined: "127.0.0.1 - - [timestamp] \"GET /path\" 200 1.23ms \"user-agent\""
    /// - json: {"method":"GET","path":"/path","status":200,"duration_ms":1.23}
    #[arg(long = "access-log-format", default_value = "common")]
    access_log_format: String,
}

/// Servers command - discover Cortex servers on the network.
#[derive(Args)]
struct ServersCommand {
    #[command(subcommand)]
    action: Option<ServersSubcommand>,

    /// Timeout for discovery in seconds
    #[arg(short, long, default_value = "3")]
    timeout: u64,

    /// Output in JSON format
    #[arg(long)]
    json: bool,
}

/// Servers subcommands.
#[derive(Subcommand)]
enum ServersSubcommand {
    /// Re-scan the network for mDNS servers (forces a fresh discovery)
    Refresh(ServersRefreshArgs),
}

/// Arguments for servers refresh command.
#[derive(Args)]
struct ServersRefreshArgs {
    /// Timeout for discovery in seconds
    #[arg(short, long, default_value = "5")]
    timeout: u64,

    /// Output in JSON format
    #[arg(long)]
    json: bool,
}

/// History command - view past prompts and sessions.
#[derive(Args)]
struct HistoryCommand {
    #[command(subcommand)]
    action: Option<HistorySubcommand>,

    /// Maximum number of entries to show
    #[arg(short = 'n', long, default_value = "20")]
    limit: usize,

    /// Show history from all directories
    #[arg(long)]
    all: bool,

    /// Output in JSON format
    #[arg(long)]
    json: bool,
}

/// History subcommands.
#[derive(Subcommand)]
enum HistorySubcommand {
    /// Search history for a pattern
    Search(HistorySearchArgs),

    /// Clear history (requires confirmation)
    Clear(HistoryClearArgs),
}

/// Arguments for history search command.
#[derive(Args)]
struct HistorySearchArgs {
    /// Pattern to search for in prompts
    pub pattern: String,

    /// Maximum number of results
    #[arg(short = 'n', long, default_value = "20")]
    pub limit: usize,

    /// Output in JSON format
    #[arg(long)]
    pub json: bool,
}

/// Arguments for history clear command.
#[derive(Args)]
struct HistoryClearArgs {
    /// Skip confirmation prompt
    #[arg(short = 'y', long)]
    pub yes: bool,
}

/// Jobs command - list and manage background tasks.
#[derive(Args)]
struct JobsCommand {
    #[command(subcommand)]
    action: Option<JobsSubcommand>,

    /// Output in JSON format
    #[arg(long)]
    json: bool,
}

/// Jobs subcommands.
#[derive(Subcommand)]
enum JobsSubcommand {
    /// List all running jobs and background tasks
    List(JobsListArgs),

    /// Cancel a running job
    Cancel(JobsCancelArgs),
}

/// Arguments for jobs list.
#[derive(Args)]
struct JobsListArgs {
    /// Show all jobs including completed ones
    #[arg(long)]
    all: bool,

    /// Output in JSON format
    #[arg(long)]
    json: bool,
}

/// Arguments for jobs cancel.
#[derive(Args)]
struct JobsCancelArgs {
    /// Job ID to cancel
    pub job_id: String,

    /// Force cancellation without confirmation
    #[arg(long, short = 'f')]
    force: bool,
}

/// Queue command - batch processing of prompts.
#[derive(Args)]
struct QueueCommand {
    #[command(subcommand)]
    action: QueueSubcommand,
}

/// Queue subcommands.
#[derive(Subcommand)]
enum QueueSubcommand {
    /// Add a prompt to the queue
    Add(QueueAddArgs),

    /// Process all queued prompts
    Process(QueueProcessArgs),

    /// List queued prompts
    List(QueueListArgs),

    /// Clear the queue
    Clear(QueueClearArgs),
}

/// Arguments for queue add.
#[derive(Args)]
struct QueueAddArgs {
    /// Prompt to add to the queue
    #[arg(trailing_var_arg = true)]
    prompt: Vec<String>,

    /// Priority (higher runs first, default: 0)
    #[arg(long, default_value_t = 0)]
    priority: i32,
}

/// Arguments for queue process.
#[derive(Args)]
struct QueueProcessArgs {
    /// Maximum number of prompts to process (default: all)
    #[arg(long, short = 'n')]
    limit: Option<usize>,

    /// Process prompts in parallel (specify number of workers)
    #[arg(long, default_value_t = 1)]
    parallel: usize,

    /// Continue processing even if some prompts fail
    #[arg(long)]
    continue_on_error: bool,
}

/// Arguments for queue list.
#[derive(Args)]
struct QueueListArgs {
    /// Output in JSON format
    #[arg(long)]
    json: bool,
}

/// Arguments for queue clear.
#[derive(Args)]
struct QueueClearArgs {
    /// Skip confirmation prompt
    #[arg(long, short = 'y')]
    yes: bool,
}

/// Apply process hardening measures early in startup.
#[cfg(not(debug_assertions))]
#[ctor::ctor]
fn pre_main_hardening() {
    cortex_process_hardening::pre_main_hardening();
}

/// Guard that ensures debug log file is properly flushed when dropped.
struct DebugLogGuard {
    _guard: tracing_appender::non_blocking::WorkerGuard,
}

/// Set up debug file logging that writes ALL trace-level logs to ./debug.txt.
///
/// This function configures tracing to write comprehensive debug information
/// to a file in the current working directory. It captures:
/// - All Rust log levels (trace, debug, info, warn, error)
/// - Tracing spans and events from all crates
/// - Internal diagnostics for troubleshooting
///
/// Returns a guard that must be kept alive for the duration of logging.
fn setup_debug_file_logging() -> Result<DebugLogGuard> {
    use std::fs::File;
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;

    let debug_file_path = std::env::current_dir()?.join("debug.txt");

    // Create/truncate the debug file
    let file = File::create(&debug_file_path).map_err(|e| {
        anyhow::anyhow!(
            "Failed to create debug.txt: {}. Check write permissions.",
            e
        )
    })?;

    // Use non-blocking writer for performance
    let (non_blocking, guard) = tracing_appender::non_blocking(file);

    // Create a formatting layer that writes to the file
    let file_layer = tracing_subscriber::fmt::layer()
        .with_writer(non_blocking)
        .with_ansi(false) // No ANSI colors in file
        .with_target(true) // Include module path
        .with_thread_ids(true) // Include thread IDs
        .with_thread_names(true) // Include thread names
        .with_file(true) // Include source file
        .with_line_number(true); // Include line numbers

    // Initialize the subscriber with trace level (captures everything)
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new("trace"))
        .with(file_layer)
        .init();

    eprintln!(
        "Debug mode enabled: logging to {}",
        debug_file_path.display()
    );

    Ok(DebugLogGuard { _guard: guard })
}

#[tokio::main]
async fn main() -> Result<()> {
    // Install Ctrl+C handler to restore terminal state before exiting
    cortex_cli::install_cleanup_handler();

    // Install panic hook that suggests RUST_BACKTRACE for debugging
    cortex_cli::install_panic_hook();

    let cli = Cli::parse();

    // Handle color mode - set NO_COLOR env if --color never is used
    // SAFETY: These environment variable mutations happen early in main() before
    // any threads are spawned, so there are no data races.
    match cli.color {
        ColorMode::Never => unsafe { std::env::set_var("NO_COLOR", "1") },
        ColorMode::Always => unsafe { std::env::remove_var("NO_COLOR") },
        ColorMode::Auto => {} // Let individual commands decide based on terminal detection
    }

    // Early check for CORTEX_HOME writability (#2003)
    // Skip for debug commands (they should work even in broken environments)
    let is_debug_cmd = matches!(&cli.command, Some(Commands::Debug(_)));
    if !is_debug_cmd {
        if let Ok(cortex_home_env) = std::env::var("CORTEX_HOME") {
            let cortex_home_path = std::path::Path::new(&cortex_home_env);
            // Check if the directory exists and is writable
            if cortex_home_path.exists() {
                // Try to check write permission by attempting to create a temp file
                let test_file = cortex_home_path.join(".write_test");
                match std::fs::File::create(&test_file) {
                    Ok(_) => {
                        let _ = std::fs::remove_file(&test_file);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                        bail!(
                            "Cannot write to CORTEX_HOME: Permission denied\n\n\
                            CORTEX_HOME is set to: {}\n\
                            This directory exists but is not writable.\n\n\
                            To fix this, either:\n\
                            - Change permissions: chmod u+w {}\n\
                            - Use a different directory: export CORTEX_HOME=/path/to/writable/dir\n\
                            - Unset the variable to use default: unset CORTEX_HOME",
                            cortex_home_env,
                            cortex_home_env
                        );
                    }
                    Err(_) => {
                        // Other errors (e.g., disk full) - continue and let it fail later
                    }
                }
            }
        }
    }

    // Initialize debug file logging if --debug flag is passed
    // This writes ALL trace-level logs to ./debug.txt for troubleshooting
    let _debug_guard = if cli.interactive.debug {
        Some(setup_debug_file_logging()?)
    } else {
        None
    };

    // Initialize logging only for non-TUI commands (when not in debug mode)
    // TUI mode has its own file-based logging to avoid stdout pollution
    // Debug mode uses file logging configured above
    if cli.command.is_some() && !cli.interactive.debug {
        // Determine log level with precedence:
        // --trace > --verbose > --debug flag > --log-level > CORTEX_LOG_LEVEL env > default (info)
        let log_level = if cli.trace {
            LogLevel::Trace
        } else if cli.verbose {
            LogLevel::Debug
        } else if let Ok(env_level) = std::env::var("CORTEX_LOG_LEVEL") {
            // Check environment variable
            LogLevel::from_str_loose(&env_level).unwrap_or(cli.interactive.log_level)
        } else {
            cli.interactive.log_level
        };

        // Check if RUST_LOG is explicitly set by the user
        // If so, we filter to only show cortex-related logs to avoid flooding
        // output with tokio/hyper/etc internal logs (#2005)
        let filter_str = if std::env::var("RUST_LOG").is_ok() {
            // User set RUST_LOG - filter to only cortex modules at that level
            // but also show errors from all modules
            format!(
                "error,cortex={},cortex_cli={},cortex_engine={},cortex_common={}",
                log_level.as_filter_str(),
                log_level.as_filter_str(),
                log_level.as_filter_str(),
                log_level.as_filter_str()
            )
        } else {
            // Normal mode - use the log level directly
            log_level.as_filter_str().to_string()
        };

        tracing_subscriber::fmt()
            .with_env_filter(&filter_str)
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
        Some(Commands::Init(init_cli)) => run_init(init_cli).await,
        Some(Commands::Run(run_cli)) => run_cli.run().await,
        Some(Commands::Exec(exec_cli)) => exec_cli.run().await,
        Some(Commands::Login(login_cli)) => {
            match login_cli.action {
                Some(LoginSubcommand::Status) => {
                    run_login_status(login_cli.config_overrides).await;
                }
                None => {
                    if let Some(token) = login_cli.token {
                        // Direct token authentication for CI/CD
                        run_login_with_api_key(login_cli.config_overrides, token).await;
                    } else if login_cli.use_sso {
                        // Enterprise SSO authentication (uses device code flow with SSO issuer)
                        eprintln!("Starting enterprise SSO authentication...");
                        run_login_with_device_code(
                            login_cli.config_overrides,
                            login_cli.issuer_base_url,
                            login_cli.client_id,
                        )
                        .await;
                    } else if login_cli.use_device_code {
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
            // Note: run_logout already clears credentials from all storage locations
            // (keyring, encrypted file, and legacy file). The --all flag ensures
            // we skip confirmation and clear everything.
            let skip_confirmation = logout_cli.yes || logout_cli.all;
            if logout_cli.all {
                eprintln!("Logging out from all accounts...");
            }
            run_logout(logout_cli.config_overrides, skip_confirmation).await;
            Ok(())
        }
        Some(Commands::Whoami) => {
            run_whoami().await;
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
            let shell = completion_cli.shell.unwrap_or_else(detect_shell_from_env);
            if completion_cli.install {
                install_completions(shell)
            } else {
                generate_completions(shell);
                Ok(())
            }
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
        Some(Commands::Delete(delete_cli)) => run_delete(delete_cli).await,
        Some(Commands::Config(config_cli)) => show_config(config_cli).await,
        Some(Commands::Features(features_cli)) => match features_cli.sub {
            FeaturesSubcommand::List(args) => list_features(args).await,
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
        Some(Commands::History(history_cli)) => run_history(history_cli).await,
        Some(Commands::Plugin(plugin_cli)) => plugin_cli.run().await,
        Some(Commands::Feedback(feedback_cli)) => feedback_cli.run().await,
        Some(Commands::Lock(lock_cli)) => lock_cli.run().await,
        Some(Commands::Jobs(jobs_cli)) => run_jobs(jobs_cli).await,
        Some(Commands::Queue(queue_cli)) => run_queue(queue_cli).await,
    }
}

async fn run_tui(initial_prompt: Option<String>, args: &InteractiveArgs) -> Result<()> {
    use cortex_common::resolve_model_alias;
    use std::io::IsTerminal;

    // Check if stdin is a TTY before enabling TUI mode
    // If stdin is piped, we cannot use raw mode safely
    if !io::stdin().is_terminal() {
        // When stdin is piped, fall back to run mode instead of TUI
        // This prevents terminal raw mode corruption
        bail!(
            "Interactive TUI requires a terminal (stdin is not a TTY).\n\
             For piped input, use 'cortex run' or 'cortex exec' instead:\n\
             \n\
             Examples:\n\
             \x20 echo \"your prompt\" | cortex run\n\
             \x20 cat prompt.txt | cortex exec\n\
             \x20 cortex run \"your prompt\""
        );
    }

    // Check if stdout is a TTY
    if !io::stdout().is_terminal() {
        bail!(
            "Interactive TUI requires a terminal (stdout is not a TTY).\n\
             For non-interactive output, use 'cortex run' or 'cortex exec' instead."
        );
    }

    let mut config = cortex_engine::Config::default();

    // Apply model override if specified, resolving alias (e.g., "sonnet" -> "anthropic/claude-sonnet-4-20250514")
    if let Some(ref model) = args.model {
        // Validate model name is not empty (#2459)
        if model.trim().is_empty() {
            bail!(
                "Error: Model name cannot be empty. Please provide a valid model name (e.g., 'gpt-4', 'claude-sonnet-4-20250514')."
            );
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

/// Detect the shell from the SHELL environment variable.
/// Falls back to Bash if detection fails.
fn detect_shell_from_env() -> Shell {
    if let Ok(shell_path) = std::env::var("SHELL") {
        let shell_name = std::path::Path::new(&shell_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();

        match shell_name.as_str() {
            "bash" => Shell::Bash,
            "zsh" => Shell::Zsh,
            "fish" => Shell::Fish,
            "powershell" | "pwsh" => Shell::PowerShell,
            "elvish" => Shell::Elvish,
            _ => {
                eprintln!(
                    "Warning: Unknown shell '{}' from $SHELL. Defaulting to bash.",
                    shell_name
                );
                Shell::Bash
            }
        }
    } else {
        // No SHELL env var, try to detect from other sources
        #[cfg(windows)]
        {
            // On Windows, default to PowerShell
            Shell::PowerShell
        }
        #[cfg(not(windows))]
        {
            Shell::Bash
        }
    }
}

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

    // Generate completions to a buffer first
    let mut buffer = Vec::new();
    generate(shell, &mut cmd, "cortex", &mut buffer);

    let mut output = String::from_utf8_lossy(&buffer).to_string();

    // For Bash, add helper function to properly escape paths with special characters
    // Also add timeout and limit handling to prevent hangs in large directories (#2764)
    if matches!(shell, Shell::Bash) {
        let escape_helper = r#"
# Maximum number of completions to return (prevents hangs in large directories) (#2764)
_CORTEX_MAX_COMPLETIONS=1000

# Helper function to properly escape file paths with special characters
_cortex_escape_path() {
    local path="$1"
    # Escape special characters in paths: spaces, parentheses, brackets, dollar signs
    printf '%q' "$path"
}

# Enhanced file completion that handles special characters and limits results (#2764)
_cortex_complete_files() {
    local cur="$1"
    local IFS=$'\n'
    local count=0
    local results=()
    
    # Use compgen with proper quoting, but limit results to prevent hangs
    while IFS= read -r f; do
        if [[ $count -ge $_CORTEX_MAX_COMPLETIONS ]]; then
            # Show indicator that results were truncated
            results+=("... (limited to $_CORTEX_MAX_COMPLETIONS results)")
            break
        fi
        results+=("$(printf '%q' "$f")")
        ((count++))
    done < <(compgen -f -- "$cur" 2>/dev/null | head -n $((_CORTEX_MAX_COMPLETIONS + 1)))
    
    COMPREPLY=("${results[@]}")
}
"#;
        // Insert helper after the shebang or at the start
        if output.starts_with("#!") {
            if let Some(newline_pos) = output.find('\n') {
                output.insert_str(newline_pos + 1, escape_helper);
            }
        } else {
            output.insert_str(0, escape_helper);
        }
    }

    // For Zsh, add setopt for proper path handling and limit results (#2764)
    if matches!(shell, Shell::Zsh) {
        let zsh_helper = r#"
# Enable extended glob and proper quoting for paths with special characters
setopt LOCAL_OPTIONS
setopt NO_GLOB_SUBST
setopt NO_SH_WORD_SPLIT

# Maximum completions to prevent hangs in large directories (#2764)
zstyle ':completion:*' max-errors 0
zstyle ':completion:*:cortex:*' list-max 1000

# Helper to escape paths
_cortex_quote_path() {
    local path="$1"
    # Use parameter expansion to escape special chars
    print -r -- "${(q)path}"
}
"#;
        if output.starts_with("#!") || output.starts_with("#compdef") {
            if let Some(newline_pos) = output.find('\n') {
                output.insert_str(newline_pos + 1, zsh_helper);
            }
        } else {
            output.insert_str(0, zsh_helper);
        }
    }

    let stdout = io::stdout();
    let mut writer = BrokenPipeIgnorer { inner: stdout };
    let _ = writer.write_all(output.as_bytes());
}

/// Install shell completions to the user's shell configuration file.
fn install_completions(shell: Shell) -> Result<()> {
    use std::fs::OpenOptions;
    use std::io::Write;

    let home =
        dirs::home_dir().ok_or_else(|| anyhow::anyhow!("Could not determine home directory"))?;

    let (rc_file, eval_cmd) = match shell {
        Shell::Bash => (home.join(".bashrc"), r#"eval "$(cortex completion bash)""#),
        Shell::Zsh => (home.join(".zshrc"), r#"eval "$(cortex completion zsh)""#),
        Shell::Fish => {
            // Fish uses a different approach - write completion file directly
            let fish_dir = home.join(".config/fish/completions");
            std::fs::create_dir_all(&fish_dir)?;
            let fish_file = fish_dir.join("cortex.fish");

            let mut cmd = Cli::command();
            let mut output = Vec::new();
            generate(shell, &mut cmd, "cortex", &mut output);
            std::fs::write(&fish_file, output)?;

            println!("Completions installed to: {}", fish_file.display());
            println!(
                "Restart your shell or run 'source {}' to activate.",
                fish_file.display()
            );
            return Ok(());
        }
        Shell::PowerShell => {
            // PowerShell uses profile
            let profile_dir = if cfg!(windows) {
                home.join("Documents/PowerShell")
            } else {
                home.join(".config/powershell")
            };
            std::fs::create_dir_all(&profile_dir)?;

            (
                profile_dir.join("Microsoft.PowerShell_profile.ps1"),
                "cortex completion powershell | Out-String | Invoke-Expression",
            )
        }
        Shell::Elvish => {
            // Elvish uses lib directory
            let elvish_dir = home.join(".elvish/lib");
            std::fs::create_dir_all(&elvish_dir)?;
            let elvish_file = elvish_dir.join("cortex.elv");

            let mut cmd = Cli::command();
            let mut output = Vec::new();
            generate(shell, &mut cmd, "cortex", &mut output);
            std::fs::write(&elvish_file, output)?;

            println!("Completions installed to: {}", elvish_file.display());
            println!("Add 'use cortex' to your rc.elv to activate.");
            return Ok(());
        }
        _ => {
            bail!(
                "Shell {:?} is not supported for automatic installation. Use 'cortex completion {:?}' to generate the script manually.",
                shell,
                shell
            );
        }
    };

    // Check if already installed
    if rc_file.exists() {
        let content = std::fs::read_to_string(&rc_file)?;
        if content.contains("cortex completion") {
            println!("Completions already installed in {}", rc_file.display());
            println!("If completions aren't working, restart your shell.");
            return Ok(());
        }
    }

    // Append the eval command to the rc file
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&rc_file)?;

    writeln!(file)?;
    writeln!(file, "# Cortex CLI completions")?;
    writeln!(file, "{}", eval_cmd)?;

    println!("Completions installed to: {}", rc_file.display());
    println!(
        "Restart your shell or run 'source {}' to activate.",
        rc_file.display()
    );

    Ok(())
}

/// Run the init command to create AGENTS.md.
async fn run_init(init_cli: InitCommand) -> Result<()> {
    use cortex_commands::builtin::InitCommand as InitCmd;
    use std::io::IsTerminal;

    let cwd = std::env::current_dir()?;

    // Check if we're in a TTY and --yes wasn't provided
    let is_tty = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();

    // If not TTY and --yes not provided, fail gracefully instead of crashing
    if !is_tty && !init_cli.yes {
        bail!(
            "Non-interactive mode detected but --yes flag not provided.\n\
             Use 'cortex init --yes' to run non-interactively with default settings."
        );
    }

    let cmd = InitCmd::new().force(init_cli.force);

    match cmd.execute(&cwd) {
        Ok(result) => {
            println!("{}", result.message());
            Ok(())
        }
        Err(e) => {
            bail!("Failed to initialize: {}", e);
        }
    }
}

async fn run_resume(resume_cli: ResumeCommand) -> Result<()> {
    use cortex_protocol::ConversationId;

    // Validate that --no-session is not used with resume (#2197)
    if resume_cli.no_session {
        anyhow::bail!(
            "The --no-session flag is incompatible with the 'resume' command. \
            Resuming a session inherently requires session persistence. \
            If you want to start a new session without persistence, use 'cortex run --no-session' instead."
        );
    }

    let config = cortex_engine::Config::default();

    let id_str = match (resume_cli.session_id, resume_cli.last, resume_cli.pick) {
        (Some(id), _, _) => id,
        (None, true, _) => {
            let sessions = cortex_engine::list_sessions(&config.cortex_home)?;
            if sessions.is_empty() {
                print_info("No sessions found to resume.");
                return Ok(());
            }
            print_info("Resuming most recent session...");
            sessions[0].id.clone()
        }
        (None, false, true) => {
            // Interactive picker mode
            let sessions = cortex_engine::list_sessions(&config.cortex_home)?;
            if sessions.is_empty() {
                print_info("No sessions found to resume.");
                return Ok(());
            }

            // Filter by cwd unless --all is specified
            let current_dir = std::env::current_dir().ok();
            let filtered_sessions: Vec<_> = if resume_cli.all {
                sessions.clone()
            } else {
                sessions
                    .iter()
                    .filter(|s| current_dir.as_ref().is_none_or(|cwd| s.cwd == *cwd))
                    .cloned()
                    .collect()
            };

            let display_sessions = if filtered_sessions.is_empty() {
                &sessions
            } else {
                &filtered_sessions
            };

            if display_sessions.is_empty() {
                print_info("No sessions found to resume.");
                return Ok(());
            }

            println!("Select a session to resume:");
            println!("{:-<80}", "");
            for (i, session) in display_sessions.iter().take(10).enumerate() {
                let date =
                    if let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(&session.timestamp) {
                        parsed.format("%Y-%m-%d %H:%M").to_string()
                    } else {
                        session.timestamp.clone()
                    };
                let model = session.model.as_deref().unwrap_or("unknown");
                println!(
                    "  [{:>2}] {} | {} | {} msgs | {}",
                    i + 1,
                    &session.id[..8.min(session.id.len())],
                    date,
                    session.message_count,
                    model,
                );
            }
            if display_sessions.len() > 10 {
                println!("  ... and {} more sessions", display_sessions.len() - 10);
            }
            println!();
            print!("Enter number (1-{}): ", display_sessions.len().min(10));
            std::io::Write::flush(&mut std::io::stdout())?;

            let mut input = String::new();
            std::io::stdin().read_line(&mut input)?;
            let choice: usize = input
                .trim()
                .parse()
                .map_err(|_| anyhow::anyhow!("Invalid selection. Please enter a number."))?;

            if choice < 1 || choice > display_sessions.len().min(10) {
                anyhow::bail!(
                    "Invalid selection. Please enter a number between 1 and {}.",
                    display_sessions.len().min(10)
                );
            }

            display_sessions[choice - 1].id.clone()
        }
        (None, false, false) => {
            let sessions = cortex_engine::list_sessions(&config.cortex_home)?;
            if sessions.is_empty() {
                print_info("No sessions found to resume.");
                return Ok(());
            }
            print_info("Resuming most recent session...");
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

    print_success(&format!("Resuming session: {conversation_id}"));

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

/// Run the delete command.
async fn run_delete(delete_cli: DeleteCommand) -> Result<()> {
    use anyhow::Context;
    use cortex_engine::rollout::get_rollout_path;
    use cortex_protocol::ConversationId;

    let config = cortex_engine::Config::default();
    let session_id = &delete_cli.session_id;

    // Validate session ID format - must be UUID or 8-char prefix (#1998)
    // Check if it looks like a valid session ID format
    let is_valid_format = if session_id.len() == 8 {
        // 8-char prefix - must be hex characters
        session_id.chars().all(|c| c.is_ascii_hexdigit())
    } else if session_id.len() == 36 {
        // Full UUID format: xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx
        session_id.parse::<ConversationId>().is_ok()
    } else {
        false
    };

    if !is_valid_format {
        bail!(
            "Invalid session ID format: '{}'\n\n\
            Expected formats:\n\
            - Full UUID:     xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx (e.g., a1b2c3d4-e5f6-7890-abcd-ef1234567890)\n\
            - Short prefix:  xxxxxxxx (8 hex characters, e.g., a1b2c3d4)\n\n\
            Use 'cortex sessions' to list available sessions with their IDs.",
            session_id
        );
    }

    // Parse conversation ID - accept both full UUID and short 8-char prefix
    let conversation_id: ConversationId = match session_id.parse() {
        Ok(id) => id,
        Err(_) => {
            // If parsing failed, check if it's a short ID (8 chars)
            if session_id.len() == 8 {
                // Try to find a session with matching prefix
                let sessions = cortex_engine::list_sessions(&config.cortex_home)?;
                let matching: Vec<_> = sessions
                    .iter()
                    .filter(|s| s.id.starts_with(session_id))
                    .collect();

                match matching.len() {
                    0 => bail!("No session found with ID prefix: {session_id}"),
                    1 => matching[0].id.parse().map_err(|_| {
                        anyhow::anyhow!("Internal error: invalid session ID format")
                    })?,
                    _ => bail!(
                        "Ambiguous session ID prefix '{}' matches {} sessions. Please provide more characters.",
                        session_id,
                        matching.len()
                    ),
                }
            } else {
                bail!(
                    "Invalid session ID: {session_id}. Expected full UUID or 8-character prefix."
                );
            }
        }
    };

    // Check if session exists
    let rollout_path = get_rollout_path(&config.cortex_home, &conversation_id);
    if !rollout_path.exists() {
        bail!("Session not found: {session_id}");
    }

    // Check if session is locked (unless --force is used)
    if !delete_cli.force {
        if cortex_cli::lock_cmd::is_session_locked(&conversation_id.to_string()) {
            bail!(
                "Session '{}' is locked and cannot be deleted.\n\
                Use 'cortex lock remove {}' to unlock it first, or use --force to override.",
                session_id,
                session_id
            );
        }
    }

    // Confirm deletion (unless --yes is used)
    if !delete_cli.yes {
        print!(
            "Are you sure you want to delete session {}? (y/N): ",
            &conversation_id.to_string()[..8]
        );
        std::io::Write::flush(&mut std::io::stdout())?;

        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        if !input.trim().eq_ignore_ascii_case("y") {
            print_info("Deletion cancelled.");
            return Ok(());
        }
    }

    // Delete the session file
    std::fs::remove_file(&rollout_path)
        .with_context(|| format!("Failed to delete session file: {}", rollout_path.display()))?;

    print_success(&format!(
        "Deleted session: {}",
        &conversation_id.to_string()[..8]
    ));
    Ok(())
}

/// Format model name to be more user-friendly.
///
/// Strips date suffixes from model IDs like "claude-3-5-sonnet-20241022" to show "claude-3-5-sonnet".
fn format_model_name(model: &str) -> String {
    // Pattern: many model IDs end with a date like -20241022 or -20250514
    // Strip the last part if it looks like a date (8 digits after a hyphen)
    if let Some(last_hyphen) = model.rfind('-') {
        let suffix = &model[last_hyphen + 1..];
        // Check if suffix is an 8-digit date
        if suffix.len() == 8 && suffix.chars().all(|c| c.is_ascii_digit()) {
            return model[..last_hyphen].to_string();
        }
    }
    model.to_string()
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
        print_info("The --favorites filter requires session metadata from cortex-storage.");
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
        let raw_model = session.model.as_deref().unwrap_or("unknown");
        // Format model name to be more user-friendly (strip date suffixes)
        let model = format_model_name(raw_model);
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

    // Handle subcommands first
    if let Some(action) = config_cli.action {
        let config_path = config.cortex_home.join("config.toml");

        match action {
            ConfigSubcommand::Get(args) => {
                return config_get(&config_path, &args.key);
            }
            ConfigSubcommand::Set(args) => {
                return config_set(&config_path, &args.key, &args.value);
            }
            ConfigSubcommand::Unset(args) => {
                return config_unset(&config_path, &args.key);
            }
        }
    }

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
            print_error("Editor exited with an error.");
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
        println!("Use 'cortex config set <key> <value>' to set values");
        println!("Use 'cortex config unset <key>' to remove values");
    }
    Ok(())
}

/// Get a configuration value from config.toml.
fn config_get(config_path: &std::path::Path, key: &str) -> Result<()> {
    if !config_path.exists() {
        println!("Config file does not exist: {}", config_path.display());
        return Ok(());
    }

    let content = std::fs::read_to_string(config_path)?;
    let doc: toml_edit::DocumentMut = content.parse().unwrap_or_else(|_| {
        eprintln!("Warning: Could not parse config file");
        toml_edit::DocumentMut::new()
    });

    // Map common keys to their TOML sections
    let (section, actual_key) = match key {
        "model" | "default_model" => ("model", "default"),
        "provider" | "model_provider" => ("model", "provider"),
        "sandbox" | "sandbox_mode" => ("sandbox", "mode"),
        "approval" | "approval_mode" => ("approval", "mode"),
        k if k.contains('.') => {
            let parts: Vec<&str> = k.splitn(2, '.').collect();
            (parts[0], parts[1])
        }
        _ => ("", key),
    };

    let value = if section.is_empty() {
        doc.get(actual_key)
    } else {
        doc.get(section).and_then(|t| t.get(actual_key))
    };

    match value {
        Some(v) => {
            // Print raw value for easy scripting
            let display = v.as_str().unwrap_or(&v.to_string().replace('"', ""));
            println!("{}", display);
        }
        None => {
            println!("Key '{}' not found in config", key);
        }
    }

    Ok(())
}

/// Set a configuration value in config.toml.
fn config_set(config_path: &std::path::Path, key: &str, value: &str) -> Result<()> {
    // Read existing config or create empty
    let content = if config_path.exists() {
        std::fs::read_to_string(config_path)?
    } else {
        // Create parent directory if needed
        if let Some(parent) = config_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        String::new()
    };

    // Parse as TOML
    let mut doc = content
        .parse::<toml_edit::DocumentMut>()
        .unwrap_or_else(|_| toml_edit::DocumentMut::new());

    // Map common keys to their TOML sections
    let (section, actual_key) = match key {
        "model" | "default_model" => ("model", "default"),
        "provider" | "model_provider" => ("model", "provider"),
        "sandbox" | "sandbox_mode" => ("sandbox", "mode"),
        "approval" | "approval_mode" => ("approval", "mode"),
        k if k.contains('.') => {
            // Handle dotted keys like "model.default"
            let parts: Vec<&str> = k.splitn(2, '.').collect();
            (parts[0], parts[1])
        }
        _ => ("", key), // Top-level key
    };

    if section.is_empty() {
        // Top-level key
        doc[actual_key] = toml_edit::value(value);
    } else {
        // Ensure section exists
        if doc.get(section).is_none() {
            doc[section] = toml_edit::Item::Table(toml_edit::Table::new());
        }
        doc[section][actual_key] = toml_edit::value(value);
    }

    // Write back atomically to prevent corruption on kill (#2754)
    cortex_common::atomic_write(config_path, doc.to_string().as_bytes())
        .map_err(|e| anyhow::anyhow!("Failed to save config: {}", e))?;
    println!("Set {} = {}", key, value);
    println!("Config saved to: {}", config_path.display());
    Ok(())
}

/// Remove a configuration value from config.toml.
fn config_unset(config_path: &std::path::Path, key: &str) -> Result<()> {
    if !config_path.exists() {
        println!("Config file does not exist: {}", config_path.display());
        return Ok(());
    }

    let content = std::fs::read_to_string(config_path)?;
    let mut doc: toml_edit::DocumentMut = content.parse().unwrap_or_else(|_| {
        eprintln!("Warning: Could not parse config file");
        toml_edit::DocumentMut::new()
    });

    // Map common keys to their TOML sections
    let (section, actual_key) = match key {
        "model" | "default_model" => ("model", "default"),
        "provider" | "model_provider" => ("model", "provider"),
        "sandbox" | "sandbox_mode" => ("sandbox", "mode"),
        "approval" | "approval_mode" => ("approval", "mode"),
        k if k.contains('.') => {
            let parts: Vec<&str> = k.splitn(2, '.').collect();
            (parts[0], parts[1])
        }
        _ => ("", key),
    };

    let removed = if section.is_empty() {
        doc.remove(actual_key).is_some()
    } else if let Some(table) = doc.get_mut(section).and_then(|t| t.as_table_mut()) {
        table.remove(actual_key).is_some()
    } else {
        false
    };

    if removed {
        // Write back atomically to prevent corruption on kill (#2754)
        cortex_common::atomic_write(config_path, doc.to_string().as_bytes())
            .map_err(|e| anyhow::anyhow!("Failed to save config: {}", e))?;
        println!("Removed {} from config", key);
        println!("Config saved to: {}", config_path.display());
    } else {
        println!("Key {} not found in config", key);
    }

    Ok(())
}

/// Feature information with description and documentation link.
struct FeatureInfo {
    name: &'static str,
    stage: &'static str,
    enabled: bool,
    description: &'static str,
    doc_url: &'static str,
}

async fn list_features(args: FeaturesListArgs) -> Result<()> {
    // List known features with descriptions and documentation links
    let features = [
        FeatureInfo {
            name: "unified_exec",
            stage: "stable",
            enabled: true,
            description: "Unified execution mode for consistent tool calling across all commands",
            doc_url: "https://docs.cortex.foundation/features/exec",
        },
        FeatureInfo {
            name: "web_search",
            stage: "beta",
            enabled: true, // Now enabled when --search flag is used
            description: "Web search capability for retrieving up-to-date information from the internet",
            doc_url: "https://docs.cortex.foundation/features/web-search",
        },
        FeatureInfo {
            name: "mcp_servers",
            stage: "stable",
            enabled: true,
            description: "Model Context Protocol servers for extended tool capabilities",
            doc_url: "https://docs.cortex.foundation/features/mcp",
        },
        FeatureInfo {
            name: "rmcp_client",
            stage: "experimental",
            enabled: false,
            description: "Remote MCP client for connecting to external MCP servers",
            doc_url: "https://docs.cortex.foundation/features/rmcp",
        },
        FeatureInfo {
            name: "plan_tool",
            stage: "beta",
            enabled: true,
            description: "Planning tool for complex multi-step task decomposition",
            doc_url: "https://docs.cortex.foundation/features/plan-tool",
        },
        FeatureInfo {
            name: "ghost_snapshots",
            stage: "experimental",
            enabled: false,
            description: "Ghost snapshots for non-destructive workspace state tracking",
            doc_url: "https://docs.cortex.foundation/features/snapshots",
        },
    ];

    if args.json {
        let json_features: Vec<_> = features
            .iter()
            .map(|f| {
                serde_json::json!({
                    "name": f.name,
                    "stage": f.stage,
                    "enabled": f.enabled,
                    "description": f.description,
                    "doc_url": f.doc_url,
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&json_features)?);
        return Ok(());
    }

    if args.verbose {
        println!("Feature Flags");
        println!("{}", "=".repeat(70));
        println!();
        for f in &features {
            let status = if f.enabled { "enabled" } else { "disabled" };
            println!("{} [{}] - {}", f.name, f.stage, status);
            println!("  Description: {}", f.description);
            println!("  Docs: {}", f.doc_url);
            println!();
        }
        println!("To enable experimental features for a single run:");
        println!("  cortex --enable-feature <feature_name> [command]");
    } else {
        println!("{:<25} {:<12} {:<8}", "Feature", "Stage", "Enabled");
        println!("{}", "-".repeat(47));

        for f in &features {
            println!("{:<25} {:<12} {:<8}", f.name, f.stage, f.enabled);
        }

        println!();
        println!("Use --verbose or -v for descriptions and documentation links.");
    }

    Ok(())
}

/// Check for special IP addresses that may have security implications.
fn check_special_ip_address(host: &str) {
    // Special handling for 0.0.0.0 - strong security warning
    if host == "0.0.0.0" {
        eprintln!();
        eprintln!("=======================================================================");
        eprintln!("  SECURITY WARNING: Binding to 0.0.0.0 (all network interfaces)");
        eprintln!("=======================================================================");
        eprintln!("  The server will be accessible from ANY device on your network.");
        eprintln!("  This includes other computers, phones, and potentially the internet");
        eprintln!("  if your firewall allows it.");
        eprintln!();
        eprintln!("  Recommendations:");
        eprintln!("    - Use authentication if sensitive data is involved");
        eprintln!("    - Ensure your firewall blocks external access to port");
        eprintln!("    - Consider using 127.0.0.1 for local-only access");
        eprintln!("=======================================================================");
        eprintln!();
        return;
    }

    let special_addresses = [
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
            print_warning(&format!("{} - {}", host, warning));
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

    // Build auth config - tokens are masked in all error messages
    let auth_config = if let Some(ref token) = serve_cli.auth_token {
        cortex_app_server::config::AuthConfig {
            enabled: true,
            api_keys: vec![token.clone()],
            ..Default::default()
        }
    } else {
        cortex_app_server::config::AuthConfig::default()
    };

    // Configure CORS origins
    let cors_origins = if !serve_cli.cors_origins.is_empty() {
        serve_cli.cors_origins.clone()
    } else if serve_cli.cors {
        // --cors without specific origins means allow all (empty vec = permissive)
        vec![]
    } else {
        // Default: no CORS (will use permissive by default in the server)
        vec![]
    };

    let config = cortex_app_server::ServerConfig {
        listen_addr: format!("{}:{}", serve_cli.host, serve_cli.port),
        auth: auth_config,
        cors_origins,
        ..Default::default()
    };

    // Print startup message without exposing auth token
    let auth_status = if serve_cli.auth_token.is_some() {
        " (authentication enabled)"
    } else {
        ""
    };
    print_info(&format!(
        "Server running at http://{}:{}{}",
        serve_cli.host, serve_cli.port, auth_status
    ));

    if serve_cli.cors || !serve_cli.cors_origins.is_empty() {
        if serve_cli.cors_origins.is_empty() {
            println!("CORS: Allowing all origins (*)");
        } else {
            println!("CORS: Allowing origins: {:?}", serve_cli.cors_origins);
        }
    }

    // Show access log configuration
    if serve_cli.access_log {
        println!(
            "Access logging: enabled (format: {})",
            serve_cli.access_log_format
        );
        println!("  Requests will be logged to stderr.");
    }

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
                print_success(&format!(
                    "mDNS: Advertising as '{}' on port {}",
                    info.name, info.port
                ));
                Some(mdns)
            }
            Err(e) => {
                print_warning(&format!("Failed to start mDNS advertising: {e}"));
                None
            }
        }
    } else {
        None
    };

    // Run the server with user-friendly error handling for common issues (#2756)
    let result = cortex_app_server::run(config).await;

    // Stop mDNS advertising on shutdown
    if let Some(ref mut mdns) = mdns_service {
        if let Err(e) = mdns.stop_advertising().await {
            print_warning(&format!("Failed to stop mDNS advertising: {e}"));
        }
    }

    // Convert errors to user-friendly messages and sanitize tokens
    match result {
        Ok(()) => Ok(()),
        Err(e) => {
            let err_str = e.to_string();

            // Sanitize error messages to prevent auth token leakage
            let sanitized_err = if let Some(ref token) = serve_cli.auth_token {
                if !token.is_empty() && err_str.contains(token) {
                    err_str.replace(token, "[REDACTED]")
                } else {
                    err_str.clone()
                }
            } else {
                err_str.clone()
            };

            // Check for address-in-use error (EADDRINUSE is error 98 on Linux, 48 on macOS)
            if sanitized_err.contains("Address already in use")
                || sanitized_err.contains("address already in use")
                || sanitized_err.contains("os error 98")
                || sanitized_err.contains("os error 48")
            {
                bail!(
                    "Error: Port {} is already in use. Another process may be running on this port.\n\
                     Hint: Use `lsof -i :{}` or `ss -tlnp | grep {}` to find the process, or try a different port with --port",
                    serve_cli.port,
                    serve_cli.port,
                    serve_cli.port
                );
            }
            // Check for permission denied (trying to bind to privileged port)
            if sanitized_err.contains("Permission denied") || sanitized_err.contains("os error 13")
            {
                bail!(
                    "Error: Permission denied binding to port {}.\n\
                     Hint: Ports below 1024 require root/admin privileges. Try a port >= 1024.",
                    serve_cli.port
                );
            }
            Err(anyhow::anyhow!("{}", sanitized_err))
        }
    }
}

async fn run_servers(servers_cli: ServersCommand) -> Result<()> {
    use cortex_engine::MdnsBrowser;
    use std::time::Duration;

    // Handle subcommands
    let (timeout, json) = match servers_cli.action {
        Some(ServersSubcommand::Refresh(args)) => {
            println!("Refreshing server discovery (forcing fresh mDNS scan)...");
            println!();
            (args.timeout, args.json)
        }
        None => (servers_cli.timeout, servers_cli.json),
    };

    println!("Discovering Cortex servers on local network...");
    println!();

    let browser = MdnsBrowser::with_timeout(Duration::from_secs(timeout)).await?;
    let services = browser.browse().await?;

    if services.is_empty() {
        println!("No Cortex servers found on the local network.");
        println!();
        println!("Tip: Start a server with mDNS advertising:");
        println!("  cortex serve --mdns");
        return Ok(());
    }

    if json {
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

/// View prompt history from past sessions.
async fn run_history(history_cli: HistoryCommand) -> Result<()> {
    use std::io::{BufRead, Write};

    let config = cortex_engine::Config::default();
    let sessions = cortex_engine::list_sessions(&config.cortex_home)?;

    match history_cli.action {
        Some(HistorySubcommand::Search(args)) => {
            // Search history for a pattern
            let pattern_lower = args.pattern.to_lowercase();
            let current_dir = std::env::current_dir().ok();

            let filtered: Vec<_> = sessions
                .iter()
                .filter(|s| {
                    // Filter by cwd if not showing all
                    if !history_cli.all {
                        if let Some(ref cwd) = current_dir {
                            if s.cwd != *cwd {
                                return false;
                            }
                        }
                    }
                    // Match against session ID or cwd
                    s.id.to_lowercase().contains(&pattern_lower)
                        || s.cwd
                            .to_string_lossy()
                            .to_lowercase()
                            .contains(&pattern_lower)
                })
                .take(args.limit)
                .collect();

            if args.json {
                let json_sessions: Vec<_> = filtered
                    .iter()
                    .map(|s| {
                        serde_json::json!({
                            "id": s.id,
                            "timestamp": s.timestamp,
                            "cwd": s.cwd,
                            "model": s.model,
                            "message_count": s.message_count,
                        })
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&json_sessions)?);
            } else {
                if filtered.is_empty() {
                    println!("No history entries found matching '{}'.", args.pattern);
                } else {
                    println!("History entries matching '{}':", args.pattern);
                    println!("{:-<70}", "");
                    for session in filtered {
                        let date = &session.timestamp[..10.min(session.timestamp.len())];
                        println!(
                            "{} | {} | {} msgs | {}",
                            &session.id[..8.min(session.id.len())],
                            date,
                            session.message_count,
                            session.cwd.display()
                        );
                    }
                }
            }
        }
        Some(HistorySubcommand::Clear(args)) => {
            // Clear history
            if !args.yes {
                print!("This will clear all session history. Are you sure? [y/N]: ");
                io::stdout().flush()?;

                let mut input = String::new();
                io::stdin().lock().read_line(&mut input)?;

                if !input.trim().eq_ignore_ascii_case("y") {
                    println!("Cancelled.");
                    return Ok(());
                }
            }

            let sessions_dir = config.cortex_home.join("sessions");
            if sessions_dir.exists() {
                let count = std::fs::read_dir(&sessions_dir)
                    .map(|entries| entries.count())
                    .unwrap_or(0);

                std::fs::remove_dir_all(&sessions_dir)?;
                std::fs::create_dir_all(&sessions_dir)?;
                println!("Cleared {} session(s) from history.", count);
            } else {
                println!("No history to clear.");
            }
        }
        None => {
            // Show recent history
            let current_dir = std::env::current_dir().ok();

            let filtered: Vec<_> = if history_cli.all {
                sessions.iter().take(history_cli.limit).collect()
            } else {
                sessions
                    .iter()
                    .filter(|s| current_dir.as_ref().is_none_or(|cwd| s.cwd == *cwd))
                    .take(history_cli.limit)
                    .collect()
            };

            if history_cli.json {
                let json_sessions: Vec<_> = filtered
                    .iter()
                    .map(|s| {
                        serde_json::json!({
                            "id": s.id,
                            "timestamp": s.timestamp,
                            "cwd": s.cwd,
                            "model": s.model,
                            "message_count": s.message_count,
                            "git_branch": s.git_branch,
                        })
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&json_sessions)?);
            } else {
                if filtered.is_empty() {
                    println!("No history found.");
                    if !history_cli.all {
                        println!("Use --all to show history from all directories.");
                    }
                } else {
                    println!(
                        "Recent History{}:",
                        if history_cli.all { " (all)" } else { "" }
                    );
                    println!("{:-<70}", "");
                    for session in filtered {
                        let date = &session.timestamp[..10.min(session.timestamp.len())];
                        let model = session.model.as_deref().unwrap_or("unknown");
                        println!(
                            "{} | {} | {} msgs | {} | {}",
                            &session.id[..8.min(session.id.len())],
                            date,
                            session.message_count,
                            model,
                            session.cwd.display()
                        );
                    }
                    println!();
                    println!("Use 'cortex resume <session-id>' to continue a session.");
                    println!("Use 'cortex history search <pattern>' to search history.");
                }
            }
        }
    }

    Ok(())
}

/// Show currently authenticated user.
async fn run_whoami() {
    use cortex_login::{AuthMode, load_auth_with_fallback, safe_format_key};

    let cortex_home = cortex_common::get_cortex_home().unwrap_or_else(|| {
        dirs::home_dir()
            .map(|h| h.join(".cortex"))
            .unwrap_or_else(|| std::path::PathBuf::from(".cortex"))
    });

    match load_auth_with_fallback(&cortex_home) {
        Ok(Some(auth)) => match auth.mode {
            AuthMode::ApiKey => {
                if let Some(key) = auth.get_token() {
                    println!("Authenticated with API key: {}", safe_format_key(key));
                } else {
                    println!("Authenticated (API key mode) but token unavailable");
                }
            }
            AuthMode::OAuth => {
                println!("Authenticated via OAuth");
                if auth.is_expired() {
                    print_warning("Token may be expired. Run 'cortex login' to re-authenticate.");
                }
            }
        },
        Ok(None) => {
            println!("Not logged in.");
            println!();
            println!("To authenticate, run: cortex login");
        }
        Err(e) => {
            print_error(&format!("Failed to check authentication status: {e}"));
        }
    }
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

/// Run the jobs command - list and manage background tasks.
async fn run_jobs(jobs_cli: JobsCommand) -> Result<()> {
    match jobs_cli.action {
        Some(JobsSubcommand::List(args)) => {
            // List running jobs/tasks
            // In practice, this would query a job registry or process manager
            // For now, we provide information about how to find running processes
            if args.json {
                let output = serde_json::json!({
                    "jobs": [],
                    "note": "No job tracking system active. Use OS tools like 'ps' to find processes."
                });
                println!("{}", serde_json::to_string_pretty(&output)?);
            } else {
                println!("Background Jobs");
                println!("{}", "=".repeat(50));
                println!();
                println!("No active background jobs found.");
                println!();
                println!("Tips:");
                println!("  - Use 'cortex serve' to start a background server");
                println!("  - Use 'cortex exec' for headless task execution");
                println!("  - Use 'ps aux | grep cortex' to find running Cortex processes");
                if !args.all {
                    println!("  - Use --all to show completed jobs history");
                }
            }
        }
        Some(JobsSubcommand::Cancel(args)) => {
            print_warning(&format!(
                "Job cancellation not yet implemented. Job ID: {}",
                args.job_id
            ));
            println!();
            println!("To kill a running process, use:");
            println!("  kill <pid>       # Graceful termination");
            println!("  kill -9 <pid>    # Force kill");
        }
        None => {
            // Default to list
            if jobs_cli.json {
                let output = serde_json::json!({
                    "jobs": [],
                    "note": "No job tracking system active."
                });
                println!("{}", serde_json::to_string_pretty(&output)?);
            } else {
                println!("No active background jobs.");
                println!("Use 'cortex jobs list --all' to see job history.");
            }
        }
    }
    Ok(())
}

/// Run the queue command - batch processing of prompts.
async fn run_queue(queue_cli: QueueCommand) -> Result<()> {
    let queue_file = get_queue_file_path();

    match queue_cli.action {
        QueueSubcommand::Add(args) => {
            let prompt = args.prompt.join(" ");
            if prompt.is_empty() {
                bail!("Prompt cannot be empty. Usage: cortex queue add \"your prompt here\"");
            }

            // Load existing queue or create new
            let mut queue = load_queue(&queue_file)?;

            // Add new item
            let item = QueueItem {
                id: uuid::Uuid::new_v4().to_string(),
                prompt,
                priority: args.priority,
                created_at: chrono::Utc::now().to_rfc3339(),
                status: "pending".to_string(),
            };

            queue.push(item.clone());

            // Save queue
            save_queue(&queue_file, &queue)?;

            print_success(&format!(
                "Added to queue: {} (priority: {})",
                &item.id[..8],
                item.priority
            ));
            println!("Queue now has {} item(s).", queue.len());
        }
        QueueSubcommand::Process(args) => {
            let queue = load_queue(&queue_file)?;
            if queue.is_empty() {
                println!("Queue is empty. Nothing to process.");
                return Ok(());
            }

            let to_process: Vec<_> = queue
                .iter()
                .filter(|q| q.status == "pending")
                .take(args.limit.unwrap_or(usize::MAX))
                .collect();

            if to_process.is_empty() {
                println!("No pending items in queue.");
                return Ok(());
            }

            println!("Processing {} queue item(s)...", to_process.len());
            println!("  Workers: {}", args.parallel);
            println!("  Continue on error: {}", args.continue_on_error);
            println!();

            // Note: Full implementation would spawn workers and execute prompts
            // For now, we show what would be processed
            for (i, item) in to_process.iter().enumerate() {
                println!(
                    "[{}/{}] {} - \"{}...\"",
                    i + 1,
                    to_process.len(),
                    &item.id[..8],
                    &item.prompt[..item.prompt.len().min(50)]
                );
            }

            println!();
            print_info("Queue processing would execute these prompts via 'cortex run'.");
            print_info("Full implementation coming in a future release.");
        }
        QueueSubcommand::List(args) => {
            let queue = load_queue(&queue_file)?;

            if args.json {
                println!("{}", serde_json::to_string_pretty(&queue)?);
            } else if queue.is_empty() {
                println!("Queue is empty.");
                println!("Use 'cortex queue add \"prompt\"' to add items.");
            } else {
                println!("Prompt Queue ({} items)", queue.len());
                println!("{}", "=".repeat(60));
                for item in &queue {
                    let prompt_preview = if item.prompt.len() > 40 {
                        format!("{}...", &item.prompt[..40])
                    } else {
                        item.prompt.clone()
                    };
                    println!(
                        "{} [{}] p:{} - {}",
                        &item.id[..8],
                        item.status,
                        item.priority,
                        prompt_preview
                    );
                }
            }
        }
        QueueSubcommand::Clear(args) => {
            let queue = load_queue(&queue_file)?;
            if queue.is_empty() {
                println!("Queue is already empty.");
                return Ok(());
            }

            if !args.yes {
                print!("Clear {} item(s) from the queue? [y/N]: ", queue.len());
                std::io::Write::flush(&mut std::io::stdout())?;

                let mut input = String::new();
                std::io::stdin().read_line(&mut input)?;
                if !input.trim().eq_ignore_ascii_case("y") {
                    println!("Cancelled.");
                    return Ok(());
                }
            }

            save_queue(&queue_file, &Vec::<QueueItem>::new())?;
            print_success(&format!("Cleared {} item(s) from queue.", queue.len()));
        }
    }

    Ok(())
}

/// Queue item for batch processing.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct QueueItem {
    id: String,
    prompt: String,
    priority: i32,
    created_at: String,
    status: String,
}

/// Get the path to the queue file.
fn get_queue_file_path() -> std::path::PathBuf {
    cortex_common::get_cortex_home()
        .unwrap_or_else(|| {
            dirs::home_dir()
                .map(|h| h.join(".cortex"))
                .unwrap_or_else(|| std::path::PathBuf::from(".cortex"))
        })
        .join("queue.json")
}

/// Load queue from file.
fn load_queue(path: &std::path::Path) -> Result<Vec<QueueItem>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let content = std::fs::read_to_string(path)?;
    let queue: Vec<QueueItem> = serde_json::from_str(&content)?;
    Ok(queue)
}

/// Save queue to file.
fn save_queue(path: &std::path::Path, queue: &[QueueItem]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = serde_json::to_string_pretty(queue)?;
    std::fs::write(path, content)?;
    Ok(())
}
