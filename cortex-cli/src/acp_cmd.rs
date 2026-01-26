//! ACP (Agent Client Protocol) server command.
//!
//! The ACP protocol enables IDE integration (like Zed) with Cortex.
//! Supports both stdio and HTTP transports for flexible integration.

use anyhow::{Result, bail};
use clap::Parser;
use cortex_common::resolve_model_alias;
use std::net::{IpAddr, SocketAddr};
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
}

impl AcpCli {
    /// Run the ACP server command.
    pub async fn run(self) -> Result<()> {
        // Build configuration
        let mut config = cortex_engine::Config::default();

        if let Some(cwd) = &self.cwd {
            config.cwd = cwd.clone();
        }

        if let Some(model) = &self.model {
            // Resolve model alias (e.g., "sonnet" -> "anthropic/claude-sonnet-4-20250514")
            config.model = resolve_model_alias(model).to_string();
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
        // Validate host is a valid IP address before attempting to parse
        if self.host.parse::<IpAddr>().is_err() {
            bail!(
                "Invalid host '{}'. Expected a valid IP address (e.g., 127.0.0.1 or 0.0.0.0)",
                self.host
            );
        }

        let addr: SocketAddr = format!("{}:{}", self.host, self.port).parse()?;

        eprintln!("Starting ACP server on http://{}", addr);

        let server = cortex_engine::acp::AcpServer::new(config);
        server.run_http(addr).await
    }
}
