# Hooks Reference

Hooks allow plugins to intercept and modify Cortex operations.

## Overview

Hooks are registered in your manifest:

```toml
capabilities = ["hooks"]

[[hooks]]
hook_type = "tool_execute_before"
priority = 50
pattern = "read*"
function = "on_tool_before"
```

## Hook Definition

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `hook_type` | string | ✅ | Type of hook |
| `priority` | integer | | Execution order (lower = first, default: 100) |
| `pattern` | string | | Filter pattern |
| `function` | string | | WASM function name |

## Hook Priority

Hooks execute in priority order (lowest value first):

| Priority | Value | Use Case |
|----------|-------|----------|
| `HIGHEST` | 0 | Critical interceptors |
| `HIGH` | 25 | Important modifications |
| `NORMAL` | 100 | Default priority |
| `LOW` | 175 | Non-critical handlers |
| `LOWEST` | 255 | Final handlers |

## Hook Results

Hook handlers can return:

| Result | Effect |
|--------|--------|
| **Continue** | Allow operation, run next hooks |
| **Skip** | Skip remaining hooks, allow operation |
| **Abort** | Cancel operation entirely |
| **Replace** | Replace result with custom data |

---

## Hook Types

### Tool Hooks

#### tool_execute_before

Runs before tool execution. Can modify arguments or abort.

```toml
[[hooks]]
hook_type = "tool_execute_before"
priority = 50
pattern = "read*"
```

**Input:**
- `tool` - Tool name
- `session_id` - Session ID
- `call_id` - Call ID
- `args` - Tool arguments (JSON)

**Can modify:**
- Tool arguments
- Abort the operation

#### tool_execute_after

Runs after tool execution. Can modify output.

```toml
[[hooks]]
hook_type = "tool_execute_after"
priority = 100
```

**Input:**
- `tool` - Tool name
- `session_id` - Session ID
- `call_id` - Call ID
- `success` - Whether execution succeeded
- `duration_ms` - Execution time

**Can modify:**
- Output content
- Metadata

---

### Chat/Message Hooks

#### chat_message

Process chat messages.

```toml
[[hooks]]
hook_type = "chat_message"
priority = 100
```

**Input:**
- `session_id` - Session ID
- `message_id` - Message ID
- `role` - Message role (user, assistant, system)
- `agent` - Agent name
- `model` - Model name

**Can modify:**
- Message content
- Message parts

---

### Permission Hooks

#### permission_ask

Handle permission requests.

```toml
[[hooks]]
hook_type = "permission_ask"
priority = 100
```

**Input:**
- `session_id` - Session ID
- `permission` - Permission type
- `resource` - Resource being accessed
- `reason` - Reason for request

**Can set:**
- `Allow` - Auto-allow
- `Deny` - Auto-deny
- `Ask` - Prompt user (default)

---

### Prompt/AI Hooks

#### prompt_inject

Modify prompts before AI processing.

```toml
[[hooks]]
hook_type = "prompt_inject"
priority = 50
```

**Input:**
- `session_id` - Session ID
- `agent` - Current agent
- `model` - Current model
- `user_message` - User's message
- `history_length` - Conversation length
- `cwd` - Working directory

**Can modify:**
- System prompt (prepend/append)
- Context (prepend/append)
- User message
- Add context documents

#### ai_response_before

Before AI starts generating.

```toml
[[hooks]]
hook_type = "ai_response_before"
priority = 100
```

**Input:**
- `session_id`, `request_id`
- `model` - Model being used
- `temperature`, `max_tokens`
- `streaming` - Is streaming enabled

**Can modify:**
- Model selection
- Temperature, max tokens
- Extra parameters

#### ai_response_stream

During streaming response.

```toml
[[hooks]]
hook_type = "ai_response_stream"
priority = 100
```

**Input:**
- `session_id`, `request_id`
- `chunk_index` - Chunk number
- `is_final` - Is last chunk

**Can modify:**
- Chunk content

#### ai_response_after

After AI response completes.

```toml
[[hooks]]
hook_type = "ai_response_after"
priority = 100
```

**Input:**
- `session_id`, `request_id`
- `model` - Model used
- `usage` - Token usage stats
- `duration_ms` - Response time
- `success` - Whether successful

**Can modify:**
- Response content
- Save to history flag
- Metadata

---

### Session Hooks

#### session_start

When a session starts.

```toml
[[hooks]]
hook_type = "session_start"
priority = 100
```

**Input:**
- `session_id` - Session ID
- `agent` - Agent name
- `model` - Model name
- `cwd` - Working directory
- `resumed` - Is resumed session

**Can provide:**
- System prompt additions
- Initial context documents
- Greeting message

#### session_end

When a session ends.

```toml
[[hooks]]
hook_type = "session_end"
priority = 100
```

**Input:**
- `session_id` - Session ID
- `duration_secs` - Session duration
- `total_messages` - Message count
- `total_tokens` - Token usage
- `saved` - Was session saved

**Can trigger:**
- Summary generation
- Export actions
- Statistics display

---

### File Operation Hooks

#### file_operation_before

Before file operations.

```toml
[[hooks]]
hook_type = "file_operation_before"
priority = 50
pattern = "*.rs"
```

**Operations:** `Create`, `Read`, `Write`, `Delete`, `Rename`, `Move`, `Copy`

**Input:**
- `session_id` - Session ID
- `operation` - Operation type
- `path` - Source path
- `dest_path` - Destination (if applicable)
- `tool` - Initiating tool

**Can:**
- Modify paths
- Allow/deny operation

#### file_operation_after

After file operations.

```toml
[[hooks]]
hook_type = "file_operation_after"
priority = 100
```

**Input:**
- `session_id` - Session ID
- `operation` - Operation type
- `path` - File path
- `success` - Whether successful
- `error` - Error message (if failed)

**Can trigger:**
- Refresh file in editor
- Run linter/formatter
- Show notification

---

### Command Hooks

#### command_execute_before

Before slash command execution.

```toml
[[hooks]]
hook_type = "command_execute_before"
priority = 50
```

**Input:**
- `session_id` - Session ID
- `command` - Command name
- `args` - Arguments
- `raw_input` - Original input

**Can:**
- Modify command/args
- Provide alternative output
- Block execution

#### command_execute_after

After slash command execution.

```toml
[[hooks]]
hook_type = "command_execute_after"
priority = 100
```

**Input:**
- `session_id` - Session ID
- `command` - Command name
- `args` - Arguments
- `success` - Whether successful
- `duration_ms` - Execution time

**Can modify:**
- Output content
- Add messages

---

### Input Hooks

#### input_intercept

Intercept user input before processing.

```toml
[[hooks]]
hook_type = "input_intercept"
priority = 100
```

**Input:**
- `session_id` - Session ID
- `text` - Input text
- `is_command` - Starts with `/`
- `cursor_position` - Cursor position

**Can:**
- Modify text
- Block processing
- Trigger actions (expand, quick pick, etc.)
- Provide suggestions

---

### Error Hooks

#### error_handle

Handle errors.

```toml
[[hooks]]
hook_type = "error_handle"
priority = 100
```

**Error sources:** `Tool`, `Ai`, `Command`, `Plugin`, `File`, `Network`, `Permission`, `Parse`, `Unknown`

**Input:**
- `session_id` - Session ID
- `source` - Error source
- `code` - Error code
- `message` - Error message
- `stack` - Stack trace
- `context` - Context data

**Can:**
- Handle error
- Provide user message
- Suggest recovery
- Suppress error

---

### Config Hooks

#### config_changed

Configuration changed.

```toml
[[hooks]]
hook_type = "config_changed"
priority = 100
```

**Input:**
- `key` - Changed key
- `old_value` - Previous value
- `new_value` - New value
- `source` - Change source (User, File, Plugin, System)

**Can trigger:**
- Component reload
- Notification
- Restart required

#### model_changed

Model was changed.

```toml
[[hooks]]
hook_type = "model_changed"
priority = 100
```

---

### Workspace Hooks

#### workspace_changed

Working directory changed.

```toml
[[hooks]]
hook_type = "workspace_changed"
priority = 100
```

**Input:**
- `session_id` - Session ID
- `old_cwd` - Previous directory
- `new_cwd` - New directory
- `project_type` - Detected type (Rust, JavaScript, Python, etc.)

**Can provide:**
- Additional context
- Config overrides
- Suggested agent

---

### Clipboard Hooks

#### clipboard_copy

Before clipboard copy.

```toml
[[hooks]]
hook_type = "clipboard_copy"
priority = 100
```

**Input:**
- `session_id` - Session ID
- `content` - Content being copied
- `source` - Source (Output, Code, Selection, CommandResult)

**Can:**
- Modify content
- Block copy

#### clipboard_paste

Before clipboard paste.

```toml
[[hooks]]
hook_type = "clipboard_paste"
priority = 100
```

**Input:**
- `session_id` - Session ID
- `content` - Pasted content

**Can:**
- Modify content
- Detect language
- Process as file

---

### UI Hooks

#### ui_render

UI render customization.

```toml
[[hooks]]
hook_type = "ui_render"
priority = 100
```

**Components:** `ChatMessage`, `ToolOutput`, `StatusBar`, `InputArea`, `Header`, `Sidebar`

**Can provide:**
- Custom styles
- Extra content
- Widgets (progress bars, badges, buttons)

---

### Focus Hooks

#### focus_change

Application focus gained/lost.

```toml
[[hooks]]
hook_type = "focus_change"
priority = 100
```

**Input:**
- `session_id` - Session ID
- `gained` - true if gained, false if lost
- `previous_state_duration` - Time in previous state

**Can trigger:**
- Refresh workspace
- Check file changes
- Pause/resume operations

---

## Pattern Matching

Patterns filter when hooks run:

```toml
# All tools
pattern = "*"

# Tools starting with "read"
pattern = "read*"

# Specific file types
pattern = "*.rs"

# Multiple patterns (if supported)
pattern = "*.rs,*.toml"
```

## Implementation Example

```rust
#[no_mangle]
pub extern "C" fn hook_tool_execute_before() -> i32 {
    // Return: 0 = continue, 1 = skip, 2 = abort
    0
}

#[no_mangle]
pub extern "C" fn hook_session_start() -> i32 {
    log_info("Session started!");
    0
}
```

## Next Steps

- [Events Reference](events.md) - System events
- [Plugin API](api.md) - Available functions
- [Development Guide](../guides/development.md) - Build plugins
