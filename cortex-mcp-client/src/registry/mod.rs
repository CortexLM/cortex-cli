//! MCP Registry Browser
//!
//! Provides a comprehensive registry of pre-configured MCP servers for easy discovery
//! and installation. Supports searching by name, description, and category.

pub mod browser;
pub mod data;
pub mod installer;

pub use browser::McpRegistryBrowser;
pub use data::{InstallMethod, McpCategory, McpRegistry, McpServerEntry};
pub use installer::McpInstaller;
