//! CLI command definitions and argument types for MCP commands.
//!
//! This module contains all the clap-derived structs for the MCP subcommands.

use clap::{ArgGroup, Parser};
use cortex_common::CliConfigOverrides;

use super::validation::parse_env_pair;

/// MCP management CLI.
#[derive(Debug, Parser)]
pub struct McpCli {
    #[clap(flatten)]
    pub config_overrides: CliConfigOverrides,

    #[command(subcommand)]
    pub subcommand: McpSubcommand,
}

/// MCP subcommands.
#[derive(Debug, clap::Subcommand)]
pub enum McpSubcommand {
    /// List configured MCP servers.
    List(ListArgs),

    /// List configured MCP servers (alias for list).
    #[command(visible_alias = "ls")]
    Ls(ListArgs),

    /// Show details for a configured MCP server.
    Get(GetArgs),

    /// Add a global MCP server entry.
    Add(AddArgs),

    /// Remove a global MCP server entry.
    #[command(visible_alias = "rm")]
    Remove(RemoveArgs),

    /// Enable a disabled MCP server.
    Enable(EnableArgs),

    /// Disable an MCP server without removing it.
    Disable(DisableArgs),

    /// Rename an MCP server.
    Rename(RenameArgs),

    /// Authenticate with an OAuth-enabled MCP server.
    Auth(AuthCommand),

    /// Remove OAuth credentials for an MCP server.
    Logout(LogoutArgs),

    /// Debug and test an MCP server connection.
    Debug(DebugArgs),
}

/// Arguments for list command.
#[derive(Debug, Parser)]
pub struct ListArgs {
    /// Output the configured servers as JSON.
    #[arg(long)]
    pub json: bool,

    /// Show all servers including disabled ones.
    #[arg(long)]
    pub all: bool,
}

/// Arguments for get command.
#[derive(Debug, Parser)]
pub struct GetArgs {
    /// Name of the MCP server to display.
    pub name: String,

    /// Output the server configuration as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for add command.
#[derive(Debug, Parser)]
#[command(
    override_usage = "cortex mcp add [OPTIONS] <NAME> (--url <URL> | -- <COMMAND>...)",
    after_help = "IMPORTANT: Use '--' to separate the MCP server command from cortex options.\n\
This is required when the command or its arguments start with a dash (-).\n\n\
Examples:\n  \
cortex mcp add myserver -- npx @example/server\n  \
cortex mcp add myserver -- python -m my_server\n  \
cortex mcp add myserver -- node server.js -v       # -v goes to server, not cortex\n  \
cortex mcp add myserver --url https://example.com/mcp\n\n\
Without '--', arguments like '-v' or '-m' may be interpreted as cortex flags."
)]
pub struct AddArgs {
    /// Name for the MCP server configuration.
    pub name: String,

    /// Overwrite existing server configuration if it exists.
    #[arg(long, short = 'f')]
    pub force: bool,

    /// Allow localhost and private network URLs (for local development).
    /// By default, URLs containing localhost, 127.0.0.1, or private network
    /// addresses are blocked for security. Use this flag to enable local
    /// development servers.
    #[arg(long)]
    pub allow_local: bool,

    #[command(flatten)]
    pub transport_args: AddMcpTransportArgs,
}

/// Transport arguments for add command.
#[derive(Debug, clap::Args)]
#[command(
    group(
        ArgGroup::new("transport")
            .args(["command", "url", "sse"])
            .required(true)
            .multiple(false)
    )
)]
pub struct AddMcpTransportArgs {
    #[command(flatten)]
    pub stdio: Option<AddMcpStdioArgs>,

    #[command(flatten)]
    pub streamable_http: Option<AddMcpStreamableHttpArgs>,

    #[command(flatten)]
    pub sse_transport: Option<AddMcpSseArgs>,
}

/// Stdio transport arguments.
#[derive(Debug, clap::Args)]
pub struct AddMcpStdioArgs {
    /// Command to launch the MCP server.
    #[arg(trailing_var_arg = true, num_args = 0..)]
    pub command: Vec<String>,

    /// Environment variables to set when launching the server.
    #[arg(long, value_parser = parse_env_pair, value_name = "KEY=VALUE")]
    pub env: Vec<(String, String)>,
}

/// HTTP transport arguments.
#[derive(Debug, clap::Args)]
pub struct AddMcpStreamableHttpArgs {
    /// URL for a streamable HTTP MCP server.
    #[arg(long)]
    pub url: String,

    /// Name of the environment variable containing a bearer token (not the token itself).
    /// The CLI will read the token value from this env var at runtime.
    /// Example: --bearer-token-env-var MY_API_TOKEN (where MY_API_TOKEN env var contains the token)
    #[arg(
        long = "bearer-token-env-var",
        value_name = "ENV_VAR",
        requires = "url"
    )]
    pub bearer_token_env_var: Option<String>,
}

/// SSE (Server-Sent Events) transport arguments.
#[derive(Debug, clap::Args)]
pub struct AddMcpSseArgs {
    /// URL for an SSE (Server-Sent Events) MCP server.
    /// Use this for MCP servers that communicate via SSE transport.
    #[arg(long = "sse", value_name = "URL")]
    pub sse_url: Option<String>,

    /// Optional environment variable to read for a bearer token.
    #[arg(
        long = "sse-bearer-token-env-var",
        value_name = "ENV_VAR",
        requires = "sse"
    )]
    pub sse_bearer_token_env_var: Option<String>,
}

/// Arguments for remove command.
#[derive(Debug, Parser)]
pub struct RemoveArgs {
    /// Name of the MCP server configuration to remove.
    pub name: String,

    /// Skip confirmation prompt.
    /// Aliases: --force, -f (for compatibility)
    #[arg(short = 'y', long = "yes", visible_aliases = ["force"], short_alias = 'f')]
    pub yes: bool,
}

/// Arguments for enable command.
#[derive(Debug, Parser)]
pub struct EnableArgs {
    /// Name of the MCP server to enable.
    pub name: String,
}

/// Arguments for disable command.
#[derive(Debug, Parser)]
pub struct DisableArgs {
    /// Name of the MCP server to disable.
    pub name: String,
}

/// Arguments for rename command.
#[derive(Debug, Parser)]
pub struct RenameArgs {
    /// Current name of the MCP server.
    pub old_name: String,

    /// New name for the MCP server.
    pub new_name: String,
}

/// Auth command with subcommands.
#[derive(Debug, Parser)]
pub struct AuthCommand {
    #[command(subcommand)]
    pub action: Option<AuthSubcommand>,

    /// Name of the MCP server to authenticate with (if no subcommand).
    pub name: Option<String>,

    /// Client ID for OAuth (if not using dynamic registration).
    #[arg(long)]
    pub client_id: Option<String>,

    /// Client secret for OAuth (if required).
    #[arg(long)]
    pub client_secret: Option<String>,
}

/// Auth subcommands.
#[derive(Debug, clap::Subcommand)]
pub enum AuthSubcommand {
    /// List OAuth status for all servers.
    List(AuthListArgs),
}

/// Arguments for auth list command.
#[derive(Debug, Parser)]
pub struct AuthListArgs {
    /// Output as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for logout command.
#[derive(Debug, Parser)]
pub struct LogoutArgs {
    /// Name of the MCP server to remove credentials for.
    #[arg(required_unless_present = "all")]
    pub name: Option<String>,

    /// Remove OAuth credentials for all servers.
    #[arg(long)]
    pub all: bool,
}

/// Arguments for debug command.
#[derive(Debug, Parser)]
pub struct DebugArgs {
    /// Name of the MCP server to debug.
    pub name: String,

    /// Output as JSON.
    #[arg(long)]
    pub json: bool,

    /// Test OAuth authentication if configured.
    #[arg(long)]
    pub test_auth: bool,

    /// Timeout in seconds for connection test.
    #[arg(long, default_value = "30")]
    pub timeout: u64,

    /// Force fresh health check, bypassing any cache.
    /// By default, health checks may be cached for performance.
    /// Use this flag to ensure you get the current status after making configuration changes.
    #[arg(long)]
    pub no_cache: bool,

    /// Show cache information when displaying cached results.
    /// Displays the age of cached health status if available.
    #[arg(long)]
    pub show_cache_info: bool,
}
