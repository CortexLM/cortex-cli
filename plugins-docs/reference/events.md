# Events Reference

The event system allows plugins to react to system events without intercepting operations.

## Overview

Events are published by the system. Plugins with the `events` capability can subscribe to them.

```toml
capabilities = ["events"]
```

## Event Categories

### Session Events

#### SessionStarted

A new session began.

```json
{
  "type": "session_started",
  "session_id": "abc123",
  "agent": "default",
  "model": "gpt-4"
}
```

#### SessionEnded

A session ended.

```json
{
  "type": "session_ended",
  "session_id": "abc123",
  "duration_ms": 300000
}
```

#### SessionResumed

A session was resumed.

```json
{
  "type": "session_resumed",
  "session_id": "abc123",
  "message_count": 15
}
```

---

### Tool Events

#### ToolExecutionStarted

Tool execution began.

```json
{
  "type": "tool_execution_started",
  "session_id": "abc123",
  "tool_name": "read",
  "call_id": "call-456"
}
```

#### ToolExecutionCompleted

Tool execution finished.

```json
{
  "type": "tool_execution_completed",
  "session_id": "abc123",
  "tool_name": "read",
  "call_id": "call-456",
  "success": true,
  "duration_ms": 50
}
```

#### ToolExecutionAborted

Tool execution was cancelled.

```json
{
  "type": "tool_execution_aborted",
  "session_id": "abc123",
  "tool_name": "execute",
  "call_id": "call-456",
  "reason": "User cancelled"
}
```

---

### Chat/AI Events

#### ChatMessageReceived

Message received.

```json
{
  "type": "chat_message_received",
  "session_id": "abc123",
  "message_id": "msg-789",
  "role": "user"
}
```

#### ChatMessageSent

Message sent.

```json
{
  "type": "chat_message_sent",
  "session_id": "abc123",
  "message_id": "msg-790"
}
```

#### AiResponseStarted

AI response generation began.

```json
{
  "type": "ai_response_started",
  "session_id": "abc123",
  "request_id": "req-111",
  "model": "gpt-4"
}
```

#### AiResponseChunk

Streaming chunk received.

```json
{
  "type": "ai_response_chunk",
  "session_id": "abc123",
  "request_id": "req-111",
  "chunk_index": 5
}
```

#### AiResponseCompleted

AI response finished.

```json
{
  "type": "ai_response_completed",
  "session_id": "abc123",
  "request_id": "req-111",
  "model": "gpt-4",
  "duration_ms": 2500,
  "tokens_used": 1500
}
```

#### AiResponseError

AI response failed.

```json
{
  "type": "ai_response_error",
  "session_id": "abc123",
  "request_id": "req-111",
  "error": "Rate limit exceeded"
}
```

---

### File Events

#### FileEdited

File was edited.

```json
{
  "type": "file_edited",
  "session_id": "abc123",
  "file_path": "/project/src/main.rs",
  "change_type": "modified"
}
```

Change types: `created`, `modified`, `deleted`, `renamed`

#### FileCreated

File was created.

```json
{
  "type": "file_created",
  "session_id": "abc123",
  "file_path": "/project/src/new_module.rs"
}
```

#### FileDeleted

File was deleted.

```json
{
  "type": "file_deleted",
  "session_id": "abc123",
  "file_path": "/project/src/old_file.rs"
}
```

#### FileRenamed

File was renamed.

```json
{
  "type": "file_renamed",
  "session_id": "abc123",
  "old_path": "/project/src/old.rs",
  "new_path": "/project/src/new.rs"
}
```

---

### Command Events

#### CommandStarted

Command execution started.

```json
{
  "type": "command_started",
  "session_id": "abc123",
  "command": "help",
  "args": ["commands"]
}
```

#### CommandCompleted

Command execution completed.

```json
{
  "type": "command_completed",
  "session_id": "abc123",
  "command": "help",
  "success": true,
  "duration_ms": 10
}
```

---

### Config Events

#### ModelChanged

Model was changed.

```json
{
  "type": "model_changed",
  "session_id": "abc123",
  "old_model": "gpt-3.5-turbo",
  "new_model": "gpt-4"
}
```

#### ConfigChanged

Configuration was changed.

```json
{
  "type": "config_changed",
  "key": "temperature",
  "old_value": 0.7,
  "new_value": 0.9
}
```

#### AgentChanged

Agent was changed.

```json
{
  "type": "agent_changed",
  "session_id": "abc123",
  "old_agent": "default",
  "new_agent": "coder"
}
```

---

### Workspace Events

#### WorkspaceChanged

Working directory changed.

```json
{
  "type": "workspace_changed",
  "session_id": "abc123",
  "old_cwd": "/home/user",
  "new_cwd": "/home/user/project"
}
```

#### ProjectDetected

Project type detected.

```json
{
  "type": "project_detected",
  "session_id": "abc123",
  "project_type": "rust",
  "root_path": "/home/user/project"
}
```

---

### Plugin Events

#### PluginLoaded

Plugin was loaded.

```json
{
  "type": "plugin_loaded",
  "plugin_id": "my-plugin"
}
```

#### PluginUnloaded

Plugin was unloaded.

```json
{
  "type": "plugin_unloaded",
  "plugin_id": "my-plugin"
}
```

#### PluginError

Plugin error occurred.

```json
{
  "type": "plugin_error",
  "plugin_id": "my-plugin",
  "error": "Initialization failed"
}
```

#### PluginInitialized

Plugin initialized successfully.

```json
{
  "type": "plugin_initialized",
  "plugin_id": "my-plugin"
}
```

#### PluginDisabled

Plugin was disabled.

```json
{
  "type": "plugin_disabled",
  "plugin_id": "my-plugin"
}
```

#### PluginEnabled

Plugin was enabled.

```json
{
  "type": "plugin_enabled",
  "plugin_id": "my-plugin"
}
```

---

### Error Events

#### ErrorOccurred

An error occurred.

```json
{
  "type": "error_occurred",
  "session_id": "abc123",
  "error_type": "network",
  "message": "Connection timeout",
  "recoverable": true
}
```

---

### Clipboard Events

#### ClipboardCopy

Content was copied.

```json
{
  "type": "clipboard_copy",
  "session_id": "abc123",
  "content_length": 256
}
```

#### ClipboardPaste

Content was pasted.

```json
{
  "type": "clipboard_paste",
  "session_id": "abc123",
  "content_length": 128
}
```

---

### Focus Events

#### FocusGained

Application gained focus.

```json
{
  "type": "focus_gained",
  "session_id": "abc123"
}
```

#### FocusLost

Application lost focus.

```json
{
  "type": "focus_lost",
  "session_id": "abc123"
}
```

---

### Permission Events

#### PermissionRequested

Permission was requested.

```json
{
  "type": "permission_requested",
  "session_id": "abc123",
  "permission": "write_file",
  "resource": "/project/output.txt"
}
```

#### PermissionGranted

Permission was granted.

```json
{
  "type": "permission_granted",
  "session_id": "abc123",
  "permission": "write_file",
  "resource": "/project/output.txt"
}
```

#### PermissionDenied

Permission was denied.

```json
{
  "type": "permission_denied",
  "session_id": "abc123",
  "permission": "execute",
  "resource": "rm -rf"
}
```

---

### Custom Events

#### Custom

Custom plugin event.

```json
{
  "type": "custom",
  "plugin_id": "my-plugin",
  "event_type": "custom_action",
  "data": { "key": "value" }
}
```

#### PluginMessage

Inter-plugin message.

```json
{
  "type": "plugin_message",
  "source_plugin": "sender-plugin",
  "target_plugin": "receiver-plugin",
  "message_type": "notification",
  "payload": { "info": "data" }
}
```

---

## Event Subscription

Events are subscribed through the event handler implementation:

```rust
// In your plugin code
pub trait EventHandler {
    fn handle(&self, event: &Event) -> Result<()>;
    fn event_types(&self) -> Vec<EventType>;
}
```

### Event Types

```rust
pub enum EventType {
    // Session
    SessionStarted, SessionEnded, SessionResumed,
    // Tool
    ToolExecutionStarted, ToolExecutionCompleted, ToolExecutionAborted,
    // Chat/AI
    ChatMessageReceived, ChatMessageSent,
    AiResponseStarted, AiResponseChunk, AiResponseCompleted, AiResponseError,
    // File
    FileEdited, FileCreated, FileDeleted, FileRenamed,
    // Command
    CommandStarted, CommandCompleted,
    // Config
    ModelChanged, ConfigChanged, AgentChanged,
    // Workspace
    WorkspaceChanged, ProjectDetected,
    // Plugin
    PluginLoaded, PluginUnloaded, PluginError,
    PluginInitialized, PluginDisabled, PluginEnabled,
    // Error
    ErrorOccurred,
    // Clipboard
    ClipboardCopy, ClipboardPaste,
    // Focus
    FocusGained, FocusLost,
    // Permission
    PermissionRequested, PermissionGranted, PermissionDenied,
    // Custom
    Custom, PluginMessage,
    // Wildcard (matches all)
    All,
}
```

## Hooks vs Events

| Aspect | Hooks | Events |
|--------|-------|--------|
| Timing | Before/during operations | After operations |
| Can modify | Yes | No (read-only) |
| Can abort | Yes | No |
| Use case | Intercept, modify | React, log, notify |
| Priority | Has priority order | No priority |

## Next Steps

- [Hooks Reference](hooks.md) - Intercept operations
- [Plugin API](api.md) - Available functions
- [Development Guide](../guides/development.md) - Build plugins
