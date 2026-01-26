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

use anyhow::Result;
use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::{Shell, generate};
use std::io;
use std::path::PathBuf;

use cortex_cli::acp_cmd::AcpCli;
use cortex_cli::agent_cmd::AgentCli;
use cortex_cli::debug_cmd::DebugCli;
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

/// Sandbox mode for CLI argument parsing.
///
/// This enum is used by clap for argument validation and help text.
/// It maps directly to the engine's SandboxMode type.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
pub enum CliSandboxMode {
    /// Full access, no restrictions (DANGEROUS - use with caution)
    #[value(name = "danger-full-access")]
    DangerFullAccess,
    /// Read-only filesystem access
    #[value(name = "read-only")]
    ReadOnly,
    /// Read access + write to workspace (default)
    #[default]
    #[value(name = "workspace-write")]
    WorkspaceWrite,
}

/// Cortex CLI - AI Coding Agent
///
/// If no subcommand is specified, starts the interactive TUI.
#[derive(Parser)]
#[command(name = "Cortex")]
#[command(author, version)]
#[command(about = "Cortex - AI Coding Agent", long_about = None)]
#[command(
    subcommand_negates_reqs = true,
    override_usage = "Cortex [OPTIONS] [PROMPT]\n       Cortex [OPTIONS] <COMMAND> [ARGS]",
    after_help = r#"ENVIRONMENT VARIABLES:
    CORTEX_AUTH_TOKEN    Authentication token for API access
    CORTEX_HOME          Override home directory (affects all directories below)
    CORTEX_CONFIG_DIR    Override configuration directory path
    CORTEX_DATA_DIR      Override data directory path
    CORTEX_CACHE_DIR     Override cache directory path
    CORTEX_API_URL       Override API endpoint URL
"#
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

    /// Use local open source model provider (supported: ollama)
    #[arg(long = "oss", default_value_t = false)]
    oss: bool,

    /// Configuration profile from config.toml
    #[arg(long = "profile", short = 'p')]
    config_profile: Option<String>,

    /// Select the sandbox policy for shell commands
    #[arg(long = "sandbox", short = 's', value_enum)]
    sandbox_mode: Option<CliSandboxMode>,

    /// Configure when the model requires human approval
    #[arg(long = "ask-for-approval", short = 'a', value_parser = ["untrusted", "on-failure", "on-request", "never"])]
    approval_policy: Option<String>,

    /// Enable automatic execution without approval prompts.
    /// Equivalent to --ask-for-approval=never with workspace-write sandbox mode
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

    /// Enable web search for the agent to find information online (returns relevant results that can be cited)
    #[arg(long = "search", default_value_t = false)]
    web_search: bool,

    /// Additional directories that should be writable
    #[arg(long = "add-dir", value_name = "DIR")]
    add_dir: Vec<PathBuf>,

    /// Image files to attach to the initial prompt
    #[arg(long = "image", short = 'i', value_delimiter = ',', num_args = 1..)]
    images: Vec<PathBuf>,

    /// Working directory
    #[arg(long)]
    debug: bool,

    /// Initial prompt (if no subcommand)
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    prompt: Vec<String>,
}

#[derive(Subcommand)]
enum Commands {
    /// Run Cortex non-interactively with advanced options
    #[command(visible_alias = "r")]
    Run(RunCli),

    /// Run Cortex non-interactively (simple mode)
    #[command(visible_alias = "e")]
    Exec(ExecCommand),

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
}

/// Non-interactive execution command.
#[derive(Args)]
struct ExecCommand {
    /// Prompt to execute
    #[arg(required = true, allow_hyphen_values = true)]
    prompt: String,

    /// Output format (human, json, jsonl)
    #[arg(short, long, default_value = "human")]
    format: String,

    /// JSON Schema file (draft-07+) defining the expected output structure.
    /// See https://json-schema.org for format details
    #[arg(
        long,
        value_name = "FILE",
        long_help = "Path to a JSON Schema file (draft-07 or later) for structured output.\n\n\
                     The schema defines the expected structure of the output. Example:\n\n\
                     {\n  \
                       \"type\": \"object\",\n  \
                       \"properties\": {\n    \
                         \"summary\": { \"type\": \"string\" },\n    \
                         \"items\": { \"type\": \"array\", \"items\": { \"type\": \"string\" } }\n  \
                       },\n  \
                       \"required\": [\"summary\"]\n\
                     }\n\n\
                     See https://json-schema.org for the full JSON Schema specification."
    )]
    output_schema: Option<PathBuf>,

    /// Additional writable directories
    #[arg(long = "add-dir", action = clap::ArgAction::Append)]
    add_dirs: Vec<PathBuf>,

    /// Image files to include
    #[arg(short = 'i', long = "image", action = clap::ArgAction::Append)]
    images: Vec<PathBuf>,

    #[clap(flatten)]
    config_overrides: CliConfigOverrides,
}

/// Login command.
#[derive(Args)]
struct LoginCommand {
    #[clap(skip)]
    config_overrides: CliConfigOverrides,

    /// Read the API key from stdin (e.g., `printenv OPENAI_API_KEY | cortex login --with-api-key`)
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

    /// Skip confirmation prompt
    #[arg(long, short = 'y')]
    yes: bool,
}

/// Completion command.
#[derive(Args)]
struct CompletionCommand {
    /// Shell to generate completions for
    #[arg(value_enum, default_value_t = Shell::Bash, ignore_case = true)]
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

    /// Filter sessions from the last N days
    #[arg(long, short = 'd')]
    days: Option<u32>,

    /// Filter sessions since a specific date (YYYY-MM-DD format)
    #[arg(long)]
    since: Option<String>,

    /// Filter sessions until a specific date (YYYY-MM-DD format)
    #[arg(long)]
    until: Option<String>,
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

    /// Validate configuration file(s) without running a command
    #[arg(long)]
    validate: bool,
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

    /// Host to bind to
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

/// Apply process hardening measures early in startup.
#[cfg(not(debug_assertions))]
#[ctor::ctor]
fn pre_main_hardening() {
    cortex_process_hardening::pre_main_hardening();
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize logging only for non-TUI commands
    // TUI mode has its own file-based logging to avoid stdout pollution
    if cli.command.is_some() {
        let log_level = if cli.interactive.debug {
            "debug"
        } else {
            "info"
        };
        tracing_subscriber::fmt().with_env_filter(log_level).init();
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
        Some(Commands::Exec(exec_cli)) => run_exec(exec_cli).await,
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
            eprintln!("MCP server mode not yet implemented");
            Ok(())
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
                sessions_cli.since,
                sessions_cli.until,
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
    }
}

async fn run_tui(initial_prompt: Option<String>, args: &InteractiveArgs) -> Result<()> {
    let mut config = cortex_engine::Config::default();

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

async fn run_exec(exec_cli: ExecCommand) -> Result<()> {
    use cortex_engine::Session;
    use cortex_protocol::{EventMsg, Op, Submission, UserInput};
    use std::io::Write;

    let is_json = exec_cli.format == "json" || exec_cli.format == "jsonl";

    let config = cortex_engine::Config::default();

    // Initialize custom command registry
    let project_root = std::env::current_dir().ok();
    let _custom_registry =
        cortex_engine::init_custom_command_registry(&config.cortex_home, project_root.as_deref());
    if let Err(e) = _custom_registry.scan().await {
        tracing::warn!("Failed to scan custom commands: {}", e);
    }

    let (mut session, handle) = Session::new(config)?;

    let session_task = tokio::spawn(async move { session.run().await });

    let submission = Submission {
        id: uuid::Uuid::new_v4().to_string(),
        op: Op::UserInput {
            items: vec![UserInput::Text {
                text: exec_cli.prompt.clone(),
            }],
        },
    };
    handle.submission_tx.send(submission).await?;

    let mut final_message = String::new();
    let mut event_count = 0u64;

    while let Ok(event) = handle.event_rx.recv().await {
        event_count += 1;

        if is_json {
            let event_json = serde_json::json!({
                "type": format!("{:?}", event.msg).split('(').next().unwrap_or("Unknown"),
                "event_id": event_count,
                "timestamp": chrono::Utc::now().to_rfc3339(),
            });
            eprintln!("{}", serde_json::to_string(&event_json)?);
        }

        match &event.msg {
            EventMsg::AgentMessage(msg) => {
                final_message = msg.message.clone();
            }
            EventMsg::AgentMessageDelta(delta) => {
                if !is_json {
                    print!("{}", delta.delta);
                    std::io::stdout().flush()?;
                }
                final_message.push_str(&delta.delta);
            }
            EventMsg::TaskComplete(_) => {
                break;
            }
            EventMsg::Error(e) => {
                if is_json {
                    let err_json = serde_json::json!({
                        "type": "error",
                        "message": e.message,
                    });
                    eprintln!("{}", serde_json::to_string(&err_json)?);
                } else {
                    eprintln!("Error: {}", e.message);
                }
                break;
            }
            _ => {}
        }
    }

    if is_json {
        let result = serde_json::json!({
            "type": "result",
            "message": final_message,
            "events": event_count,
        });
        println!("{}", serde_json::to_string_pretty(&result)?);
    } else {
        println!();
    }

    drop(handle);
    let _ = session_task.await;

    Ok(())
}

fn generate_completions(shell: Shell) {
    let mut cmd = Cli::command();
    generate(shell, &mut cmd, "Cortex", &mut io::stdout());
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

    let conversation_id: ConversationId = id_str.parse().map_err(|_| {
        anyhow::anyhow!(
            "Invalid session ID: {id_str}. Session IDs should be a valid UUID \
             (e.g., f876129e-1234-5678-9abc-def012345678) or use 'fabric resume --last' \
             for the most recent session."
        )
    })?;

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

async fn list_sessions(
    show_all: bool,
    days: Option<u32>,
    since: Option<String>,
    until: Option<String>,
) -> Result<()> {
    use chrono::{DateTime, NaiveDate, Utc};

    let config = cortex_engine::Config::default();
    let sessions = cortex_engine::list_sessions(&config.cortex_home)?;

    if sessions.is_empty() {
        println!("No sessions found.");
        println!(
            "Sessions are stored in: {}",
            config.cortex_home.join("sessions").display()
        );
        return Ok(());
    }

    // Parse date filters
    let now = Utc::now();
    let since_date: Option<DateTime<Utc>> = if let Some(days_val) = days {
        Some(now - chrono::Duration::days(days_val as i64))
    } else if let Some(ref since_str) = since {
        match NaiveDate::parse_from_str(since_str, "%Y-%m-%d") {
            Ok(date) => Some(
                date.and_hms_opt(0, 0, 0)
                    .unwrap()
                    .and_local_timezone(Utc)
                    .unwrap(),
            ),
            Err(_) => {
                eprintln!(
                    "Warning: Invalid --since date format '{}'. Expected YYYY-MM-DD.",
                    since_str
                );
                None
            }
        }
    } else {
        None
    };

    let until_date: Option<DateTime<Utc>> = if let Some(ref until_str) = until {
        match NaiveDate::parse_from_str(until_str, "%Y-%m-%d") {
            Ok(date) => Some(
                date.and_hms_opt(23, 59, 59)
                    .unwrap()
                    .and_local_timezone(Utc)
                    .unwrap(),
            ),
            Err(_) => {
                eprintln!(
                    "Warning: Invalid --until date format '{}'. Expected YYYY-MM-DD.",
                    until_str
                );
                None
            }
        }
    } else {
        None
    };

    let current_dir = std::env::current_dir().ok();

    // Apply all filters: directory, since, and until
    let filtered: Vec<_> = sessions
        .iter()
        .filter(|s| {
            // Directory filter
            if !show_all && current_dir.as_ref().is_some_and(|cwd| s.cwd != *cwd) {
                return false;
            }

            // Parse session timestamp for date filtering
            if since_date.is_some() || until_date.is_some() {
                if let Ok(session_time) = DateTime::parse_from_rfc3339(&s.timestamp) {
                    let session_utc = session_time.with_timezone(&Utc);
                    if let Some(ref since) = since_date {
                        if session_utc < *since {
                            return false;
                        }
                    }
                    if let Some(ref until) = until_date {
                        if session_utc > *until {
                            return false;
                        }
                    }
                }
            }

            true
        })
        .collect();

    let display_sessions = if filtered.is_empty() && since_date.is_none() && until_date.is_none() {
        &sessions
    } else {
        &filtered.iter().map(|s| (*s).clone()).collect()
    };

    // Build header with active filters
    let mut filter_info = String::new();
    if show_all {
        filter_info.push_str(" (all)");
    }
    if let Some(days_val) = days {
        filter_info.push_str(&format!(" (last {} days)", days_val));
    } else {
        if since_date.is_some() {
            filter_info.push_str(&format!(" (since {})", since.as_deref().unwrap_or("")));
        }
        if until_date.is_some() {
            filter_info.push_str(&format!(" (until {})", until.as_deref().unwrap_or("")));
        }
    }

    println!("Recent Sessions{}:", filter_info);
    println!("{:-<80}", "");

    if display_sessions.is_empty() {
        println!("No sessions match the specified filters.");
    } else {
        for session in display_sessions.iter().take(15) {
            let model = session.model.as_deref().unwrap_or("unknown");
            let date = if session.timestamp.len() >= 19 {
                session.timestamp[..19].replace('T', " ")
            } else {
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

        if display_sessions.len() > 15 {
            println!("\n... and {} more sessions", display_sessions.len() - 15);
        }
    }

    println!("\nTo resume: Cortex resume <session-id>");
    println!("          Cortex resume --last");
    if !show_all {
        println!("          Cortex sessions --all  (show all directories)");
    }
    println!("          Cortex sessions --days 7  (last 7 days)");
    println!("          Cortex sessions --since 2024-01-01 --until 2024-12-31  (date range)");
    Ok(())
}

async fn show_config(config_cli: ConfigCommand) -> Result<()> {
    let config = cortex_engine::Config::default();

    if config_cli.validate {
        return validate_config(&config).await;
    } else if config_cli.json {
        let json = serde_json::json!({
            "model": config.model,
            "provider": config.model_provider_id,
            "cwd": config.cwd,
            "cortex_home": config.cortex_home,
        });
        println!("{}", serde_json::to_string_pretty(&json)?);
    } else if config_cli.edit {
        let config_path = config.cortex_home.join("config.toml");
        let editor = std::env::var("EDITOR").unwrap_or_else(|_| "nano".to_string());

        if !config_path.exists() {
            // Create default config
            let default_config = r#"# Cortex CLI Configuration
# See https://docs.cortex.ai/config for all options

[model]
# default = "claude-sonnet-4-20250514"
# provider = "anthropic"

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
        println!("\nUse --json for machine-readable output");
        println!("Use --edit to open config in your editor");
        println!("Use --validate to check config file validity");
    }
    Ok(())
}

/// Validate configuration files (global and local).
///
/// This function checks if config.toml files are valid by attempting to parse them.
/// It reports any syntax errors or invalid configuration values.
async fn validate_config(config: &cortex_engine::Config) -> Result<()> {
    let mut has_errors = false;
    let mut validated_count = 0;

    println!("Validating configuration files...\n");

    // Check global config
    let global_config_path = config.cortex_home.join("config.toml");
    if global_config_path.exists() {
        print!("Global config: {} ... ", global_config_path.display());
        match validate_config_file(&global_config_path) {
            Ok(()) => {
                println!("OK");
                validated_count += 1;
            }
            Err(e) => {
                println!("INVALID");
                eprintln!("  Error: {}", e);
                has_errors = true;
            }
        }
    } else {
        println!(
            "Global config: {} ... not found (using defaults)",
            global_config_path.display()
        );
    }

    // Check local/project config (.cortex/config.toml)
    let cwd = std::env::current_dir().unwrap_or_default();
    let local_config_path = cwd.join(".cortex").join("config.toml");
    if local_config_path.exists() {
        print!("Local config:  {} ... ", local_config_path.display());
        match validate_config_file(&local_config_path) {
            Ok(()) => {
                println!("OK");
                validated_count += 1;
            }
            Err(e) => {
                println!("INVALID");
                eprintln!("  Error: {}", e);
                has_errors = true;
            }
        }
    }

    // Check Cortex.toml in project root
    let project_config_path = cwd.join("Cortex.toml");
    if project_config_path.exists() {
        print!("Project config: {} ... ", project_config_path.display());
        match validate_config_file(&project_config_path) {
            Ok(()) => {
                println!("OK");
                validated_count += 1;
            }
            Err(e) => {
                println!("INVALID");
                eprintln!("  Error: {}", e);
                has_errors = true;
            }
        }
    }

    // Also check for JSON/JSONC config files
    let global_json_path = config.cortex_home.join("config.json");
    if global_json_path.exists() {
        print!("Global config (JSON): {} ... ", global_json_path.display());
        match validate_config_file(&global_json_path) {
            Ok(()) => {
                println!("OK");
                validated_count += 1;
            }
            Err(e) => {
                println!("INVALID");
                eprintln!("  Error: {}", e);
                has_errors = true;
            }
        }
    }

    println!();

    if has_errors {
        eprintln!("Configuration validation failed!");
        eprintln!("\nTip: Fix the errors above and run 'cortex config --validate' again.");
        std::process::exit(1);
    } else if validated_count == 0 {
        println!("No configuration files found. Using default settings.");
        println!("\nTo create a config file, run: cortex config --edit");
    } else {
        println!("All {} configuration file(s) are valid.", validated_count);
    }

    Ok(())
}

/// Validate a single configuration file.
fn validate_config_file(path: &std::path::Path) -> Result<(), String> {
    use cortex_engine::config::{ConfigFormat, parse_config_content};

    let content =
        std::fs::read_to_string(path).map_err(|e| format!("Failed to read file: {}", e))?;

    let format = ConfigFormat::from_path(path);

    parse_config_content(&content, format).map_err(|e| e.to_string())?;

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

/// Check if an IP address is a special address that may cause issues when binding.
/// Returns Some(warning_message) if the address is problematic, None otherwise.
fn check_special_ip_address(host: &str) -> Option<&'static str> {
    use std::net::IpAddr;

    let ip: IpAddr = match host.parse() {
        Ok(ip) => ip,
        Err(_) => return None, // Not a valid IP, could be a hostname - let the server handle it
    };

    match ip {
        IpAddr::V4(ipv4) => {
            // Broadcast address
            if ipv4.is_broadcast() {
                return Some(
                    "Warning: 255.255.255.255 is the broadcast address and cannot be used for binding a server.",
                );
            }
            // Multicast addresses (224.0.0.0 - 239.255.255.255)
            if ipv4.is_multicast() {
                return Some(
                    "Warning: Multicast addresses (224.0.0.0 - 239.255.255.255) are not suitable for binding a server.",
                );
            }
            // Documentation addresses (reserved for documentation, not routable)
            if ipv4.is_documentation() {
                return Some(
                    "Warning: Documentation addresses (192.0.2.0/24, 198.51.100.0/24, 203.0.113.0/24) are reserved and may not work as expected.",
                );
            }
        }
        IpAddr::V6(ipv6) => {
            // Multicast addresses
            if ipv6.is_multicast() {
                return Some(
                    "Warning: IPv6 multicast addresses are not suitable for binding a server.",
                );
            }
        }
    }

    None
}

async fn run_serve(serve_cli: ServeCommand) -> Result<()> {
    use cortex_engine::MdnsService;

    // Validate the host address and warn about special addresses
    if let Some(warning) = check_special_ip_address(&serve_cli.host) {
        eprintln!("{}", warning);
    }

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
                .unwrap_or_else(|_| "Cortex-server".to_string())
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

    // Run the server
    let result = cortex_app_server::run(config).await;

    // Stop mDNS advertising on shutdown
    if let Some(ref mut mdns) = mdns_service
        && let Err(e) = mdns.stop_advertising().await
    {
        eprintln!("Warning: Failed to stop mDNS advertising: {e}");
    }

    result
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
        println!("  Cortex serve --mdns");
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
