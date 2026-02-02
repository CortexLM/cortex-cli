//! Hook registry for storing and managing registered hooks.

use std::sync::Arc;
use tokio::sync::RwLock;

use super::chat_hooks::ChatMessageHook;
use super::permission_hooks::PermissionAskHook;
use super::tool_hooks::{ToolExecuteAfterHook, ToolExecuteBeforeHook};
use super::types::HookPriority;
use crate::manifest::HookType;

/// Registered hook with metadata for tool.execute.before hook type.
pub(crate) struct RegisteredToolBeforeHook {
    pub plugin_id: String,
    pub hook: Arc<dyn ToolExecuteBeforeHook>,
    pub priority: HookPriority,
}

/// Registered hook with metadata for tool.execute.after hook type.
pub(crate) struct RegisteredToolAfterHook {
    pub plugin_id: String,
    pub hook: Arc<dyn ToolExecuteAfterHook>,
    pub priority: HookPriority,
}

/// Registered hook with metadata for chat.message hook type.
pub(crate) struct RegisteredChatHook {
    pub plugin_id: String,
    pub hook: Arc<dyn ChatMessageHook>,
    pub priority: HookPriority,
}

/// Registered hook with metadata for permission.ask hook type.
pub(crate) struct RegisteredPermissionHook {
    pub plugin_id: String,
    pub hook: Arc<dyn PermissionAskHook>,
    pub priority: HookPriority,
}

/// Registry for all hook handlers.
pub struct HookRegistry {
    pub(crate) tool_execute_before: RwLock<Vec<RegisteredToolBeforeHook>>,
    pub(crate) tool_execute_after: RwLock<Vec<RegisteredToolAfterHook>>,
    pub(crate) chat_message: RwLock<Vec<RegisteredChatHook>>,
    pub(crate) permission_ask: RwLock<Vec<RegisteredPermissionHook>>,
}

impl HookRegistry {
    /// Create a new empty registry.
    pub fn new() -> Self {
        Self {
            tool_execute_before: RwLock::new(Vec::new()),
            tool_execute_after: RwLock::new(Vec::new()),
            chat_message: RwLock::new(Vec::new()),
            permission_ask: RwLock::new(Vec::new()),
        }
    }

    /// Register a tool.execute.before hook.
    pub async fn register_tool_execute_before(
        &self,
        plugin_id: &str,
        hook: Arc<dyn ToolExecuteBeforeHook>,
    ) {
        let priority = hook.priority();
        let mut hooks = self.tool_execute_before.write().await;
        hooks.push(RegisteredToolBeforeHook {
            plugin_id: plugin_id.to_string(),
            hook,
            priority,
        });
        hooks.sort_by_key(|h| h.priority);
    }

    /// Register a tool.execute.after hook.
    pub async fn register_tool_execute_after(
        &self,
        plugin_id: &str,
        hook: Arc<dyn ToolExecuteAfterHook>,
    ) {
        let priority = hook.priority();
        let mut hooks = self.tool_execute_after.write().await;
        hooks.push(RegisteredToolAfterHook {
            plugin_id: plugin_id.to_string(),
            hook,
            priority,
        });
        hooks.sort_by_key(|h| h.priority);
    }

    /// Register a chat.message hook.
    pub async fn register_chat_message(&self, plugin_id: &str, hook: Arc<dyn ChatMessageHook>) {
        let priority = hook.priority();
        let mut hooks = self.chat_message.write().await;
        hooks.push(RegisteredChatHook {
            plugin_id: plugin_id.to_string(),
            hook,
            priority,
        });
        hooks.sort_by_key(|h| h.priority);
    }

    /// Register a permission.ask hook.
    pub async fn register_permission_ask(&self, plugin_id: &str, hook: Arc<dyn PermissionAskHook>) {
        let priority = hook.priority();
        let mut hooks = self.permission_ask.write().await;
        hooks.push(RegisteredPermissionHook {
            plugin_id: plugin_id.to_string(),
            hook,
            priority,
        });
        hooks.sort_by_key(|h| h.priority);
    }

    /// Unregister all hooks for a plugin.
    pub async fn unregister_plugin(&self, plugin_id: &str) {
        {
            let mut hooks = self.tool_execute_before.write().await;
            hooks.retain(|h| h.plugin_id != plugin_id);
        }
        {
            let mut hooks = self.tool_execute_after.write().await;
            hooks.retain(|h| h.plugin_id != plugin_id);
        }
        {
            let mut hooks = self.chat_message.write().await;
            hooks.retain(|h| h.plugin_id != plugin_id);
        }
        {
            let mut hooks = self.permission_ask.write().await;
            hooks.retain(|h| h.plugin_id != plugin_id);
        }
    }

    /// Get hook count for a specific type.
    pub async fn hook_count(&self, hook_type: HookType) -> usize {
        match hook_type {
            HookType::ToolExecuteBefore => self.tool_execute_before.read().await.len(),
            HookType::ToolExecuteAfter => self.tool_execute_after.read().await.len(),
            HookType::ChatMessage => self.chat_message.read().await.len(),
            HookType::PermissionAsk => self.permission_ask.read().await.len(),
            _ => 0,
        }
    }
}

impl Default for HookRegistry {
    fn default() -> Self {
        Self::new()
    }
}
