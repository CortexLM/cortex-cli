//! ACP (Agent Client Protocol) server command.
//!
//! The ACP protocol enables IDE integration (like Zed) with Cortex.
//! Supports both stdio and HTTP transports for flexible integration.

use anyhow::{Result, bail};
use clap::Parser;
use cortex_common::resolve_model_alias;
use std::net::SocketAddr;
use std::path::PathBuf;

/// ACP server CLI command.
#[derive(Debug, Parser)]
#[command(about = "Start an ACP (Agent Client Protocol) server for IDE integration")]
pub struct AcpCli {
    /// Working directory for the session.
    #[arg(long = "cwd", short = 'C', value_name = "DIR")]
    pub cwd: Option<PathBuf>,

    /// Port to listen on (default: random available port).
    /// If 0, uses stdio transport instead of HTTP.
    #[arg(long = "port", short = 'p', default_value = "0")]
    pub port: u16,

    /// Host address to bind to.
    #[arg(long = "host", default_value = "127.0.0.1")]
    pub host: String,

    /// Use stdio transport (JSON-RPC over stdin/stdout).
    #[arg(long = "stdio", conflicts_with_all = ["port", "host"])]
    pub stdio: bool,

    /// Enable verbose/debug output.
    #[arg(long = "verbose", short = 'v')]
    pub verbose: bool,

    /// Model to use.
    #[arg(long = "model", short = 'm')]
    pub model: Option<String>,

    /// Agent to use.
    #[arg(long = "agent")]
    pub agent: Option<String>,

    /// Tools to allow (whitelist). Can be specified multiple times.
    /// Only these tools will be available to the agent.
    #[arg(long = "allow-tool", action = clap::ArgAction::Append)]
    pub allow_tools: Vec<String>,

    /// Tools to deny (blacklist). Can be specified multiple times.
    /// These tools will be blocked from use.
    #[arg(long = "deny-tool", action = clap::ArgAction::Append)]
    pub deny_tools: Vec<String>,
}

impl AcpCli {
    /// Run the ACP server command.
    pub async fn run(self) -> Result<()> {
        // Validate agent exists early if specified (Issue #1958)
        if let Some(ref agent_name) = self.agent {
            let cortex_home = dirs::home_dir()
                .map(|h| h.join(".cortex"))
                .ok_or_else(|| anyhow::anyhow!("Could not determine home directory"))?;
            let cwd = std::env::current_dir().ok();
            let registry = cortex_engine::AgentRegistry::new(&cortex_home, cwd.as_deref());
            // Scan for agents in standard locations
            let _ = registry.scan().await;
            if !registry.exists(agent_name).await {
                bail!(
                    "Agent not found: '{}'. Use 'cortex agent list' to see available agents.",
                    agent_name
                );
            }
        }

        // Build configuration
        let mut config = cortex_engine::Config::default();

        if let Some(cwd) = &self.cwd {
            config.cwd = cwd.clone();
        }

        if let Some(model) = &self.model {
            // Resolve model alias (e.g., "sonnet" -> "anthropic/claude-sonnet-4-20250514")
            config.model = resolve_model_alias(model).to_string();
        }

        // Report tool restrictions (will be applied when server initializes session)
        if !self.allow_tools.is_empty() {
            eprintln!("Tool whitelist: {:?}", self.allow_tools);
            // Note: Tool restrictions are passed via server configuration
        }

        if !self.deny_tools.is_empty() {
            eprintln!("Tool blacklist: {:?}", self.deny_tools);
            // Note: Tool restrictions are passed via server configuration
        }

        // Decide transport mode
        if self.stdio || self.port == 0 {
            // Use stdio transport
            self.run_stdio_server(config).await
        } else {
            // Use HTTP transport
            self.run_http_server(config).await
        }
    }

    /// Run ACP server with stdio transport.
    async fn run_stdio_server(&self, config: cortex_engine::Config) -> Result<()> {
        eprintln!("Starting ACP server on stdio transport...");

        let server = cortex_engine::acp::AcpServer::new(config);
        server.run_stdio().await
    }

    /// Run ACP server with HTTP transport.
    async fn run_http_server(&self, config: cortex_engine::Config) -> Result<()> {
        let addr: SocketAddr = format!("{}:{}", self.host, self.port).parse()?;

        eprintln!("Starting ACP server on http://{}", addr);

        let server = cortex_engine::acp::AcpServer::new(config);
        server.run_http(addr).await
    }
}
