//! Plugin system for Cortex CLI.
//!
//! Allows extending Cortex with custom tools, hooks, and functionality.

pub mod api;
pub mod hooks;
pub mod loader;
pub mod plugin;
pub mod registry;

pub use api::{PluginApi, PluginContext};
pub use hooks::{
    ChatMessage, ChatMessageHook, ChatMessageInput, ChatMessageOutput, Event, EventBus,
    EventSubscriber, HookDispatcher, HookError, HookRegistry, HookResult, MessagePart,
    PermissionAskHook, PermissionAskInput, PermissionAskOutput, PermissionStatus,
    ToolExecuteAfterHook, ToolExecuteAfterInput, ToolExecuteAfterOutput, ToolExecuteBeforeHook,
    ToolExecuteBeforeInput, ToolExecuteBeforeOutput,
};
pub use loader::PluginLoader;
pub use plugin::{Plugin, PluginCapability, PluginInfo, PluginTool};
pub use registry::PluginRegistry;

use thiserror::Error;

#[derive(Error, Debug)]
pub enum PluginError {
    #[error("Plugin not found: {0}")]
    NotFound(String),
    #[error("Plugin load error: {0}")]
    LoadError(String),
    #[error("Plugin initialization error: {0}")]
    InitError(String),
    #[error("Plugin execution error: {0}")]
    ExecutionError(String),
    #[error("Invalid plugin: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, PluginError>;
