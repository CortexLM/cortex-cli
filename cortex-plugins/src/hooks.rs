//! Plugin hook system for intercepting and extending Cortex behavior.
//!
//! Hooks allow plugins to:
//! - Intercept tool execution (before/after)
//! - Process chat messages
//! - Override permission requests
//! - Subscribe to system events
//!
//! Based on OpenCode plugin hook architecture.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::collections::HashMap;
use std::sync::Arc;
use thiserror::Error;

/// Hook execution errors.
#[derive(Error, Debug)]
pub enum HookError {
    #[error("Hook execution failed: {0}")]
    ExecutionError(String),
    #[error("Hook not found: {0}")]
    NotFound(String),
    #[error("Invalid hook input: {0}")]
    InvalidInput(String),
}

pub type HookResult<T> = Result<T, HookError>;

// ============================================================================
// Event System
// ============================================================================

/// System events that can be published to plugins.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// Tool execution started.
    ToolExecutionStarted {
        tool: String,
        session_id: String,
        call_id: String,
    },
    /// Tool execution completed.
    ToolExecutionCompleted {
        tool: String,
        session_id: String,
        call_id: String,
        success: bool,
    },
    /// Chat message created.
    ChatMessageCreated {
        session_id: String,
        message_id: String,
        role: String,
    },
    /// Permission requested.
    PermissionRequested {
        session_id: String,
        permission: String,
        resource: String,
    },
    /// Session started.
    SessionStarted {
        session_id: String,
        agent: Option<String>,
    },
    /// Session ended.
    SessionEnded { session_id: String },
    /// Error occurred.
    Error {
        session_id: Option<String>,
        error: String,
        context: HashMap<String, String>,
    },
}

/// Event bus for publishing events to plugins.
#[derive(Clone)]
pub struct EventBus {
    subscribers: Arc<tokio::sync::RwLock<Vec<Arc<dyn EventSubscriber>>>>,
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            subscribers: Arc::new(tokio::sync::RwLock::new(Vec::new())),
        }
    }

    /// Subscribe to all events.
    pub async fn subscribe(&self, subscriber: Arc<dyn EventSubscriber>) {
        let mut subs = self.subscribers.write().await;
        subs.push(subscriber);
    }

    /// Publish an event to all subscribers.
    pub async fn publish(&self, event: Event) {
        let subs = self.subscribers.read().await;
        for subscriber in subs.iter() {
            // Fire and forget - don't block on subscriber errors
            let _ = subscriber.on_event(event.clone()).await;
        }
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

/// Trait for event subscribers.
#[async_trait]
pub trait EventSubscriber: Send + Sync {
    async fn on_event(&self, event: Event) -> HookResult<()>;
}

// ============================================================================
// Hook Types
// ============================================================================

/// Input for tool.execute.before hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecuteBeforeInput {
    pub tool: String,
    pub session_id: String,
    pub call_id: String,
}

/// Output for tool.execute.before hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecuteBeforeOutput {
    pub args: JsonValue,
}

/// Input for tool.execute.after hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecuteAfterInput {
    pub tool: String,
    pub session_id: String,
    pub call_id: String,
}

/// Output for tool.execute.after hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecuteAfterOutput {
    pub title: Option<String>,
    pub output: String,
    pub metadata: HashMap<String, JsonValue>,
}

/// Input for chat.message hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessageInput {
    pub session_id: String,
    pub agent: Option<String>,
    pub model: Option<String>,
    pub message_id: Option<String>,
}

/// Output for chat.message hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessageOutput {
    pub message: ChatMessage,
    pub parts: Vec<MessagePart>,
}

/// Chat message structure.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub role: String,
    pub content: String,
    pub timestamp: i64,
}

/// Message part (for multipart messages).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MessagePart {
    Text { content: String },
    Image { url: String, alt: Option<String> },
    ToolCall { tool: String, args: JsonValue },
}

/// Input for permission.ask hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionAskInput {
    pub session_id: String,
    pub permission: String,
    pub resource: String,
    pub reason: Option<String>,
}

/// Output for permission.ask hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionAskOutput {
    pub status: PermissionStatus,
}

/// Permission decision status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PermissionStatus {
    /// Ask the user.
    Ask,
    /// Automatically allow.
    Allow,
    /// Automatically deny.
    Deny,
}

// ============================================================================
// Hook Handlers
// ============================================================================

/// Handler for tool.execute.before hook.
#[async_trait]
pub trait ToolExecuteBeforeHook: Send + Sync {
    async fn execute(
        &self,
        input: &ToolExecuteBeforeInput,
        output: &mut ToolExecuteBeforeOutput,
    ) -> HookResult<()>;
}

/// Handler for tool.execute.after hook.
#[async_trait]
pub trait ToolExecuteAfterHook: Send + Sync {
    async fn execute(
        &self,
        input: &ToolExecuteAfterInput,
        output: &mut ToolExecuteAfterOutput,
    ) -> HookResult<()>;
}

/// Handler for chat.message hook.
#[async_trait]
pub trait ChatMessageHook: Send + Sync {
    async fn execute(
        &self,
        input: &ChatMessageInput,
        output: &mut ChatMessageOutput,
    ) -> HookResult<()>;
}

/// Handler for permission.ask hook.
#[async_trait]
pub trait PermissionAskHook: Send + Sync {
    async fn execute(
        &self,
        input: &PermissionAskInput,
        output: &mut PermissionAskOutput,
    ) -> HookResult<()>;
}

// ============================================================================
// Hook Registry
// ============================================================================

/// Registry for all hook handlers.
pub struct HookRegistry {
    tool_execute_before: Vec<Arc<dyn ToolExecuteBeforeHook>>,
    tool_execute_after: Vec<Arc<dyn ToolExecuteAfterHook>>,
    chat_message: Vec<Arc<dyn ChatMessageHook>>,
    permission_ask: Vec<Arc<dyn PermissionAskHook>>,
}

impl HookRegistry {
    pub fn new() -> Self {
        Self {
            tool_execute_before: Vec::new(),
            tool_execute_after: Vec::new(),
            chat_message: Vec::new(),
            permission_ask: Vec::new(),
        }
    }

    /// Register a tool.execute.before hook.
    pub fn register_tool_execute_before(&mut self, hook: Arc<dyn ToolExecuteBeforeHook>) {
        self.tool_execute_before.push(hook);
    }

    /// Register a tool.execute.after hook.
    pub fn register_tool_execute_after(&mut self, hook: Arc<dyn ToolExecuteAfterHook>) {
        self.tool_execute_after.push(hook);
    }

    /// Register a chat.message hook.
    pub fn register_chat_message(&mut self, hook: Arc<dyn ChatMessageHook>) {
        self.chat_message.push(hook);
    }

    /// Register a permission.ask hook.
    pub fn register_permission_ask(&mut self, hook: Arc<dyn PermissionAskHook>) {
        self.permission_ask.push(hook);
    }

    /// Get all tool.execute.before hooks.
    pub fn tool_execute_before_hooks(&self) -> &[Arc<dyn ToolExecuteBeforeHook>] {
        &self.tool_execute_before
    }

    /// Get all tool.execute.after hooks.
    pub fn tool_execute_after_hooks(&self) -> &[Arc<dyn ToolExecuteAfterHook>] {
        &self.tool_execute_after
    }

    /// Get all chat.message hooks.
    pub fn chat_message_hooks(&self) -> &[Arc<dyn ChatMessageHook>] {
        &self.chat_message
    }

    /// Get all permission.ask hooks.
    pub fn permission_ask_hooks(&self) -> &[Arc<dyn PermissionAskHook>] {
        &self.permission_ask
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
    registry: Arc<tokio::sync::RwLock<HookRegistry>>,
}

impl HookDispatcher {
    pub fn new(registry: Arc<tokio::sync::RwLock<HookRegistry>>) -> Self {
        Self { registry }
    }

    /// Trigger tool.execute.before hooks.
    pub async fn trigger_tool_execute_before(
        &self,
        input: ToolExecuteBeforeInput,
        mut output: ToolExecuteBeforeOutput,
    ) -> HookResult<ToolExecuteBeforeOutput> {
        let registry = self.registry.read().await;
        for hook in registry.tool_execute_before_hooks() {
            hook.execute(&input, &mut output).await?;
        }
        Ok(output)
    }

    /// Trigger tool.execute.after hooks.
    pub async fn trigger_tool_execute_after(
        &self,
        input: ToolExecuteAfterInput,
        mut output: ToolExecuteAfterOutput,
    ) -> HookResult<ToolExecuteAfterOutput> {
        let registry = self.registry.read().await;
        for hook in registry.tool_execute_after_hooks() {
            hook.execute(&input, &mut output).await?;
        }
        Ok(output)
    }

    /// Trigger chat.message hooks.
    pub async fn trigger_chat_message(
        &self,
        input: ChatMessageInput,
        mut output: ChatMessageOutput,
    ) -> HookResult<ChatMessageOutput> {
        let registry = self.registry.read().await;
        for hook in registry.chat_message_hooks() {
            hook.execute(&input, &mut output).await?;
        }
        Ok(output)
    }

    /// Trigger permission.ask hooks.
    pub async fn trigger_permission_ask(
        &self,
        input: PermissionAskInput,
        mut output: PermissionAskOutput,
    ) -> HookResult<PermissionAskOutput> {
        let registry = self.registry.read().await;
        for hook in registry.permission_ask_hooks() {
            hook.execute(&input, &mut output).await?;
        }
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test hook implementation
    struct TestToolBeforeHook;

    #[async_trait]
    impl ToolExecuteBeforeHook for TestToolBeforeHook {
        async fn execute(
            &self,
            _input: &ToolExecuteBeforeInput,
            output: &mut ToolExecuteBeforeOutput,
        ) -> HookResult<()> {
            // Modify args
            if let Some(obj) = output.args.as_object_mut() {
                obj.insert("injected".to_string(), JsonValue::Bool(true));
            }
            Ok(())
        }
    }

    struct TestPermissionHook;

    #[async_trait]
    impl PermissionAskHook for TestPermissionHook {
        async fn execute(
            &self,
            input: &PermissionAskInput,
            output: &mut PermissionAskOutput,
        ) -> HookResult<()> {
            // Auto-allow read permissions
            if input.permission.starts_with("read") {
                output.status = PermissionStatus::Allow;
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn test_hook_registry() {
        let mut registry = HookRegistry::new();
        registry.register_tool_execute_before(Arc::new(TestToolBeforeHook));
        registry.register_permission_ask(Arc::new(TestPermissionHook));

        assert_eq!(registry.tool_execute_before_hooks().len(), 1);
        assert_eq!(registry.permission_ask_hooks().len(), 1);
    }

    #[tokio::test]
    async fn test_hook_dispatcher_tool_before() {
        let mut registry = HookRegistry::new();
        registry.register_tool_execute_before(Arc::new(TestToolBeforeHook));

        let dispatcher = HookDispatcher::new(Arc::new(tokio::sync::RwLock::new(registry)));

        let input = ToolExecuteBeforeInput {
            tool: "test".to_string(),
            session_id: "session-1".to_string(),
            call_id: "call-1".to_string(),
        };

        let output = ToolExecuteBeforeOutput {
            args: serde_json::json!({"original": "value"}),
        };

        let result = dispatcher
            .trigger_tool_execute_before(input, output)
            .await
            .unwrap();

        // Check that hook modified args
        assert_eq!(result.args["original"], "value");
        assert_eq!(result.args["injected"], true);
    }

    #[tokio::test]
    async fn test_hook_dispatcher_permission() {
        let mut registry = HookRegistry::new();
        registry.register_permission_ask(Arc::new(TestPermissionHook));

        let dispatcher = HookDispatcher::new(Arc::new(tokio::sync::RwLock::new(registry)));

        let input = PermissionAskInput {
            session_id: "session-1".to_string(),
            permission: "read_file".to_string(),
            resource: "/tmp/test.txt".to_string(),
            reason: None,
        };

        let output = PermissionAskOutput {
            status: PermissionStatus::Ask,
        };

        let result = dispatcher
            .trigger_permission_ask(input, output)
            .await
            .unwrap();

        // Check that hook auto-allowed read permission
        assert_eq!(result.status, PermissionStatus::Allow);
    }

    #[tokio::test]
    async fn test_event_bus() {
        struct TestSubscriber;

        #[async_trait]
        impl EventSubscriber for TestSubscriber {
            async fn on_event(&self, _event: Event) -> HookResult<()> {
                Ok(())
            }
        }

        let bus = EventBus::new();
        bus.subscribe(Arc::new(TestSubscriber)).await;

        let event = Event::SessionStarted {
            session_id: "session-1".to_string(),
            agent: Some("build".to_string()),
        };

        bus.publish(event).await;
        // No panic = success
    }

    #[test]
    fn test_permission_status_serialization() {
        let status = PermissionStatus::Allow;
        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(json, r#""allow""#);

        let status: PermissionStatus = serde_json::from_str(r#""deny""#).unwrap();
        assert_eq!(status, PermissionStatus::Deny);
    }

    #[test]
    fn test_event_serialization() {
        let event = Event::ToolExecutionStarted {
            tool: "read".to_string(),
            session_id: "session-1".to_string(),
            call_id: "call-1".to_string(),
        };

        let json = serde_json::to_string(&event).unwrap();
        let deserialized: Event = serde_json::from_str(&json).unwrap();

        match deserialized {
            Event::ToolExecutionStarted { tool, .. } => assert_eq!(tool, "read"),
            _ => panic!("Wrong event type"),
        }
    }
}
