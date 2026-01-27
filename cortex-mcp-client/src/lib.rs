//! MCP Client implementation for Cortex
//!
//! This crate provides:
//! - MCP client for connecting to MCP servers
//! - Transport layer implementations (stdio, HTTP)
//! - Tool discovery and execution
//! - Registry browser for discovering and installing MCP servers

pub mod client;
pub mod discovery;
pub mod registry;
pub mod transport;

pub use client::McpClient;
pub use discovery::ToolDiscovery;
pub use registry::{McpCategory, McpInstaller, McpRegistry, McpRegistryBrowser, McpServerEntry};
pub use transport::Transport;
