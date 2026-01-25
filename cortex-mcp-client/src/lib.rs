//! MCP Client implementation for Cortex

pub mod client;
pub mod transport;
pub mod discovery;

pub use client::McpClient;
pub use transport::Transport;
pub use discovery::ToolDiscovery;
