//! Plugin hook system for intercepting and modifying Cortex behavior.
//!
//! Hooks allow plugins to:
//! - Intercept tool execution (before/after)
//! - Process chat messages
//! - Override permission requests
//! - React to session events

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::Result;
use crate::manifest::HookType;

/// Hook priority - lower values run first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct HookPriority(pub i32);

impl Default for HookPriority {
    fn default() -> Self {
        Self(100)
    }
}

impl HookPriority {
    /// Highest priority (runs first)
    pub const HIGHEST: Self = Self(0);
    /// High priority
    pub const HIGH: Self = Self(25);
    /// Normal priority
    pub const NORMAL: Self = Self(100);
    /// Low priority
    pub const LOW: Self = Self(175);
    /// Lowest priority (runs last)
    pub const LOWEST: Self = Self(255);
}

/// Hook execution result.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum HookResult {
    /// Continue with normal execution
    #[default]
    Continue,
    /// Skip further hooks and continue
    Skip,
    /// Abort the operation
    Abort { reason: String },
    /// Replace the operation result
    Replace { result: serde_json::Value },
}

// ============================================================================
// Tool Execute Before Hook
// ============================================================================

/// Input for tool.execute.before hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecuteBeforeInput {
    /// Tool name
    pub tool: String,
    /// Session ID
    pub session_id: String,
    /// Call ID
    pub call_id: String,
    /// Tool arguments
    pub args: serde_json::Value,
}

/// Output for tool.execute.before hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecuteBeforeOutput {
    /// Modified tool arguments
    pub args: serde_json::Value,
    /// Hook result
    pub result: HookResult,
}

impl ToolExecuteBeforeOutput {
    /// Create a new output with the original args.
    pub fn new(args: serde_json::Value) -> Self {
        Self {
            args,
            result: HookResult::Continue,
        }
    }
}

/// Handler for tool.execute.before hook.
#[async_trait]
pub trait ToolExecuteBeforeHook: Send + Sync {
    /// Get the priority of this hook.
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Get the tool pattern this hook applies to (None = all tools).
    fn pattern(&self) -> Option<&str> {
        None
    }

    /// Execute the hook.
    async fn execute(
        &self,
        input: &ToolExecuteBeforeInput,
        output: &mut ToolExecuteBeforeOutput,
    ) -> Result<()>;
}

// ============================================================================
// Tool Execute After Hook
// ============================================================================

/// Input for tool.execute.after hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecuteAfterInput {
    /// Tool name
    pub tool: String,
    /// Session ID
    pub session_id: String,
    /// Call ID
    pub call_id: String,
    /// Whether the tool execution succeeded
    pub success: bool,
    /// Execution duration in milliseconds
    pub duration_ms: u64,
}

/// Output for tool.execute.after hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecuteAfterOutput {
    /// Tool output title
    pub title: Option<String>,
    /// Tool output content
    pub output: String,
    /// Additional metadata
    pub metadata: HashMap<String, serde_json::Value>,
    /// Hook result
    pub result: HookResult,
}

impl ToolExecuteAfterOutput {
    /// Create a new output with the tool output.
    pub fn new(output: String) -> Self {
        Self {
            title: None,
            output,
            metadata: HashMap::new(),
            result: HookResult::Continue,
        }
    }
}

/// Handler for tool.execute.after hook.
#[async_trait]
pub trait ToolExecuteAfterHook: Send + Sync {
    /// Get the priority of this hook.
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Get the tool pattern this hook applies to (None = all tools).
    fn pattern(&self) -> Option<&str> {
        None
    }

    /// Execute the hook.
    async fn execute(
        &self,
        input: &ToolExecuteAfterInput,
        output: &mut ToolExecuteAfterOutput,
    ) -> Result<()>;
}

// ============================================================================
// Chat Message Hook
// ============================================================================

/// Input for chat.message hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessageInput {
    /// Session ID
    pub session_id: String,
    /// Message ID
    pub message_id: Option<String>,
    /// Message role (user, assistant, system)
    pub role: String,
    /// Agent name
    pub agent: Option<String>,
    /// Model name
    pub model: Option<String>,
}

/// Output for chat.message hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessageOutput {
    /// Message content
    pub content: String,
    /// Message parts (for multipart messages)
    pub parts: Vec<MessagePart>,
    /// Hook result
    pub result: HookResult,
}

impl ChatMessageOutput {
    /// Create a new output with the message content.
    pub fn new(content: String) -> Self {
        Self {
            content,
            parts: Vec::new(),
            result: HookResult::Continue,
        }
    }
}

/// Message part for multipart messages.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MessagePart {
    /// Text content
    Text { content: String },
    /// Image content
    Image { url: String, alt: Option<String> },
    /// Tool call
    ToolCall {
        tool: String,
        args: serde_json::Value,
    },
}

/// Handler for chat.message hook.
#[async_trait]
pub trait ChatMessageHook: Send + Sync {
    /// Get the priority of this hook.
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Execute the hook.
    async fn execute(&self, input: &ChatMessageInput, output: &mut ChatMessageOutput)
    -> Result<()>;
}

// ============================================================================
// Permission Ask Hook
// ============================================================================

/// Input for permission.ask hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionAskInput {
    /// Session ID
    pub session_id: String,
    /// Permission type
    pub permission: String,
    /// Resource being accessed
    pub resource: String,
    /// Reason for the permission request
    pub reason: Option<String>,
}

/// Output for permission.ask hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionAskOutput {
    /// Permission decision
    pub decision: PermissionDecision,
    /// Reason for the decision
    pub reason: Option<String>,
}

impl PermissionAskOutput {
    /// Create a new output that defers to the user.
    pub fn ask() -> Self {
        Self {
            decision: PermissionDecision::Ask,
            reason: None,
        }
    }
}

/// Permission decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PermissionDecision {
    /// Ask the user
    Ask,
    /// Automatically allow
    Allow,
    /// Automatically deny
    Deny,
}

/// Handler for permission.ask hook.
#[async_trait]
pub trait PermissionAskHook: Send + Sync {
    /// Get the priority of this hook.
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Execute the hook.
    async fn execute(
        &self,
        input: &PermissionAskInput,
        output: &mut PermissionAskOutput,
    ) -> Result<()>;
}

// ============================================================================
// Hook Registry
// ============================================================================

/// Registered hook with metadata for a specific hook type.
struct RegisteredToolBeforeHook {
    plugin_id: String,
    hook: Arc<dyn ToolExecuteBeforeHook>,
    priority: HookPriority,
}

struct RegisteredToolAfterHook {
    plugin_id: String,
    hook: Arc<dyn ToolExecuteAfterHook>,
    priority: HookPriority,
}

struct RegisteredChatHook {
    plugin_id: String,
    hook: Arc<dyn ChatMessageHook>,
    priority: HookPriority,
}

struct RegisteredPermissionHook {
    plugin_id: String,
    hook: Arc<dyn PermissionAskHook>,
    priority: HookPriority,
}

/// Registry for all hook handlers.
pub struct HookRegistry {
    tool_execute_before: RwLock<Vec<RegisteredToolBeforeHook>>,
    tool_execute_after: RwLock<Vec<RegisteredToolAfterHook>>,
    chat_message: RwLock<Vec<RegisteredChatHook>>,
    permission_ask: RwLock<Vec<RegisteredPermissionHook>>,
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

// ============================================================================
// Hook Dispatcher
// ============================================================================

/// Dispatcher for executing hooks.
pub struct HookDispatcher {
    registry: Arc<HookRegistry>,
}

impl HookDispatcher {
    /// Create a new dispatcher.
    pub fn new(registry: Arc<HookRegistry>) -> Self {
        Self { registry }
    }

    /// Trigger tool.execute.before hooks.
    pub async fn trigger_tool_execute_before(
        &self,
        input: ToolExecuteBeforeInput,
    ) -> Result<ToolExecuteBeforeOutput> {
        let mut output = ToolExecuteBeforeOutput::new(input.args.clone());
        let hooks = self.registry.tool_execute_before.read().await;

        for registered in hooks.iter() {
            // Check pattern match
            if let Some(pattern) = registered.hook.pattern() {
                if !Self::matches_pattern(&input.tool, pattern) {
                    continue;
                }
            }

            registered.hook.execute(&input, &mut output).await?;

            // Check if we should stop
            match &output.result {
                HookResult::Skip | HookResult::Abort { .. } | HookResult::Replace { .. } => break,
                HookResult::Continue => {}
            }
        }

        Ok(output)
    }

    /// Trigger tool.execute.after hooks.
    pub async fn trigger_tool_execute_after(
        &self,
        input: ToolExecuteAfterInput,
        tool_output: String,
    ) -> Result<ToolExecuteAfterOutput> {
        let mut output = ToolExecuteAfterOutput::new(tool_output);
        let hooks = self.registry.tool_execute_after.read().await;

        for registered in hooks.iter() {
            // Check pattern match
            if let Some(pattern) = registered.hook.pattern() {
                if !Self::matches_pattern(&input.tool, pattern) {
                    continue;
                }
            }

            registered.hook.execute(&input, &mut output).await?;

            match &output.result {
                HookResult::Skip | HookResult::Abort { .. } | HookResult::Replace { .. } => break,
                HookResult::Continue => {}
            }
        }

        Ok(output)
    }

    /// Trigger chat.message hooks.
    pub async fn trigger_chat_message(
        &self,
        input: ChatMessageInput,
        content: String,
    ) -> Result<ChatMessageOutput> {
        let mut output = ChatMessageOutput::new(content);
        let hooks = self.registry.chat_message.read().await;

        for registered in hooks.iter() {
            registered.hook.execute(&input, &mut output).await?;

            match &output.result {
                HookResult::Skip | HookResult::Abort { .. } | HookResult::Replace { .. } => break,
                HookResult::Continue => {}
            }
        }

        Ok(output)
    }

    /// Trigger permission.ask hooks.
    pub async fn trigger_permission_ask(
        &self,
        input: PermissionAskInput,
    ) -> Result<PermissionAskOutput> {
        let mut output = PermissionAskOutput::ask();
        let hooks = self.registry.permission_ask.read().await;

        for registered in hooks.iter() {
            registered.hook.execute(&input, &mut output).await?;

            // Stop if a decision was made
            if output.decision != PermissionDecision::Ask {
                break;
            }
        }

        Ok(output)
    }

    /// Check if a tool name matches a pattern.
    fn matches_pattern(tool: &str, pattern: &str) -> bool {
        if pattern == "*" {
            return true;
        }

        if pattern.contains('*') {
            // Simple glob matching
            let parts: Vec<&str> = pattern.split('*').collect();
            if parts.len() == 2 {
                let prefix = parts[0];
                let suffix = parts[1];
                return tool.starts_with(prefix) && tool.ends_with(suffix);
            }
        }

        tool == pattern
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestBeforeHook {
        priority: HookPriority,
    }

    #[async_trait]
    impl ToolExecuteBeforeHook for TestBeforeHook {
        fn priority(&self) -> HookPriority {
            self.priority
        }

        async fn execute(
            &self,
            _input: &ToolExecuteBeforeInput,
            output: &mut ToolExecuteBeforeOutput,
        ) -> Result<()> {
            if let Some(obj) = output.args.as_object_mut() {
                obj.insert("modified".to_string(), serde_json::json!(true));
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn test_hook_registry() {
        let registry = HookRegistry::new();

        let hook = Arc::new(TestBeforeHook {
            priority: HookPriority::NORMAL,
        });

        registry
            .register_tool_execute_before("test-plugin", hook)
            .await;

        assert_eq!(registry.hook_count(HookType::ToolExecuteBefore).await, 1);
    }

    #[tokio::test]
    async fn test_hook_dispatcher() {
        let registry = Arc::new(HookRegistry::new());

        let hook = Arc::new(TestBeforeHook {
            priority: HookPriority::NORMAL,
        });

        registry
            .register_tool_execute_before("test-plugin", hook)
            .await;

        let dispatcher = HookDispatcher::new(registry);

        let input = ToolExecuteBeforeInput {
            tool: "read".to_string(),
            session_id: "session-1".to_string(),
            call_id: "call-1".to_string(),
            args: serde_json::json!({"original": "value"}),
        };

        let output = dispatcher.trigger_tool_execute_before(input).await.unwrap();

        assert_eq!(output.args["modified"], true);
        assert_eq!(output.args["original"], "value");
    }

    #[test]
    fn test_pattern_matching() {
        assert!(HookDispatcher::matches_pattern("read", "read"));
        assert!(HookDispatcher::matches_pattern("read", "*"));
        assert!(HookDispatcher::matches_pattern("read_file", "read*"));
        assert!(HookDispatcher::matches_pattern("async_read", "*read"));
        assert!(!HookDispatcher::matches_pattern("write", "read"));
    }

    #[tokio::test]
    async fn test_hook_priority_ordering() {
        let registry = HookRegistry::new();

        let hook_low = Arc::new(TestBeforeHook {
            priority: HookPriority::LOW,
        });
        let hook_high = Arc::new(TestBeforeHook {
            priority: HookPriority::HIGH,
        });
        let hook_normal = Arc::new(TestBeforeHook {
            priority: HookPriority::NORMAL,
        });

        // Register in wrong order
        registry
            .register_tool_execute_before("plugin-1", hook_low)
            .await;
        registry
            .register_tool_execute_before("plugin-2", hook_high)
            .await;
        registry
            .register_tool_execute_before("plugin-3", hook_normal)
            .await;

        // Check ordering
        let hooks = registry.tool_execute_before.read().await;
        assert_eq!(hooks[0].priority, HookPriority::HIGH);
        assert_eq!(hooks[1].priority, HookPriority::NORMAL);
        assert_eq!(hooks[2].priority, HookPriority::LOW);
    }
}
