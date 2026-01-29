//! # Cortex Plugin System
//!
//! A complete WASM-based plugin system for Cortex CLI that allows users to extend
//! functionality through custom plugins.
//!
//! ## Features
//!
//! - **WASM Runtime**: Plugins run in isolated WebAssembly sandboxes for security
//! - **Hook System**: Intercept and modify tool execution, chat messages, permissions
//! - **Custom Commands**: Add new slash commands to the CLI
//! - **Event Bus**: Subscribe to system events (session start/end, tool execution, etc.)
//! - **Configuration**: Plugins can define and access their own configuration
//! - **Hot Reload**: Development mode supports automatic plugin reloading
//!
//! ## Plugin Structure
//!
//! Plugins are distributed as WASM modules with a manifest file:
//!
//! ```text
//! my-plugin/
//! ├── plugin.toml      # Plugin manifest
//! ├── plugin.wasm      # Compiled WASM module
//! └── README.md        # Optional documentation
//! ```
//!
//! ## Example
//!
//! ```rust,ignore
//! use cortex_plugins::{PluginManager, PluginConfig};
//!
//! #[tokio::main]
//! async fn main() -> anyhow::Result<()> {
//!     // Create plugin manager
//!     let config = PluginConfig::default();
//!     let manager = PluginManager::new(config).await?;
//!
//!     // Discover and load plugins
//!     manager.discover_and_load().await?;
//!
//!     // List installed plugins
//!     for plugin in manager.list_plugins().await {
//!         println!("{}: {}", plugin.info.name, plugin.info.version);
//!     }
//!
//!     Ok(())
//! }
//! ```

pub mod api;
pub mod commands;
pub mod config;
pub mod error;
pub mod events;
pub mod hooks;
pub mod loader;
pub mod manager;
pub mod manifest;
pub mod plugin;
pub mod registry;
pub mod runtime;
pub mod sdk;

// Re-exports for convenience
pub use api::{PluginApi, PluginContext, PluginHostFunctions};
pub use commands::{PluginCommand, PluginCommandArg, PluginCommandRegistry};
pub use config::PluginConfig;
pub use error::{PluginError, Result};
pub use events::{Event, EventBus, EventHandler, EventSubscription};
pub use hooks::{
    ChatMessageHook, ChatMessageInput, ChatMessageOutput, HookDispatcher, HookPriority,
    HookRegistry, HookResult, PermissionAskHook, PermissionAskInput, PermissionAskOutput,
    PermissionDecision, ToolExecuteAfterHook, ToolExecuteAfterInput, ToolExecuteAfterOutput,
    ToolExecuteBeforeHook, ToolExecuteBeforeInput, ToolExecuteBeforeOutput,
};
pub use loader::PluginLoader;
pub use manager::PluginManager;
pub use manifest::{
    PluginCapability, PluginCommandManifest, PluginDependency, PluginHookManifest, PluginManifest,
    PluginPermission,
};
pub use plugin::{Plugin, PluginInfo, PluginState, PluginStatus};
pub use registry::PluginRegistry;
pub use runtime::{WasmPlugin, WasmRuntime};

/// Plugin system version
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Default plugin directory name
pub const PLUGIN_DIR: &str = "plugins";

/// Plugin manifest filename
pub const MANIFEST_FILE: &str = "plugin.toml";

/// Compiled WASM module filename
pub const WASM_FILE: &str = "plugin.wasm";
