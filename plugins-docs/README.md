# Cortex CLI Plugin System Documentation

This document provides comprehensive documentation for the Cortex CLI WASM-based plugin system. Plugins allow users to extend Cortex CLI functionality through custom commands, hooks, event handlers, and more.

## Table of Contents

- [Overview](#overview)
- [Quick Start](#quick-start)
- [Plugin Structure](#plugin-structure)
- [Plugin Manifest](#plugin-manifest)
- [Capabilities](#capabilities)
- [Permissions](#permissions)
- [Commands](#commands)
- [Hooks](#hooks)
- [Events](#events)
- [Plugin API](#plugin-api)
- [Configuration](#configuration)
- [CLI Commands](#cli-commands)
- [Development Guide](#development-guide)
- [Best Practices](#best-practices)
- [Troubleshooting](#troubleshooting)

---

## Overview

The Cortex CLI plugin system provides a secure and extensible way to add custom functionality to the CLI. Plugins run in isolated WebAssembly (WASM) sandboxes, ensuring security while providing powerful capabilities.

### Key Features

- **WASM Runtime**: Plugins execute in isolated WebAssembly sandboxes for security
- **Hook System**: Intercept and modify tool execution, chat messages, permissions, and more
- **Custom Commands**: Add new slash commands to the CLI
- **Event Bus**: Subscribe to system events (session start/end, tool execution, etc.)
- **Configuration**: Plugins can define and access their own configuration
- **Hot Reload**: Development mode supports automatic plugin reloading

---

## Quick Start

### 1. Create a Plugin Directory

```bash
mkdir -p ~/.cortex/plugins/my-plugin
cd ~/.cortex/plugins/my-plugin
```

### 2. Create the Plugin Manifest (`plugin.toml`)

```toml
[plugin]
id = "my-plugin"
name = "My Plugin"
version = "1.0.0"
description = "A simple example plugin"
authors = ["Your Name <your@email.com>"]

capabilities = ["commands"]

[[commands]]
name = "hello"
description = "Say hello"
usage = "/hello [name]"
```

### 3. Create the WASM Module

See the [Development Guide](#development-guide) for detailed instructions on building WASM plugins.

### 4. Install and Test

```bash
# List installed plugins
cortex plugin list

# Test your command
cortex
> /hello World
```

---

## Plugin Structure

A plugin consists of a directory containing at minimum a manifest file, and optionally a compiled WASM module:

```
my-plugin/
├── plugin.toml      # Plugin manifest (required)
├── plugin.wasm      # Compiled WASM module
└── README.md        # Optional documentation
```

### Installation Paths

Plugins are discovered from these locations (in order):

1. **Global plugins**: `~/.cortex/plugins/`
2. **Config directory**: `~/.config/cortex/plugins/` (Linux/macOS)
3. **Project-local plugins**: `./.cortex/plugins/`

---

## Plugin Manifest

The `plugin.toml` file defines all metadata about your plugin.

### Complete Example

```toml
# Top-level arrays (before sections)
capabilities = ["commands", "hooks", "events"]
permissions = [
    { read_file = { paths = ["**/*.rs"] } },
    { network = { domains = ["api.example.com"] } },
]

[plugin]
id = "my-awesome-plugin"
name = "My Awesome Plugin"
version = "1.0.0"
description = "An awesome plugin that does awesome things"
authors = ["Your Name <your@email.com>"]
homepage = "https://github.com/you/my-awesome-plugin"
license = "MIT"
min_cortex_version = "0.1.0"
keywords = ["utility", "automation"]

# Commands provided by the plugin
[[commands]]
name = "awesome"
aliases = ["aw", "a"]
description = "Do something awesome"
usage = "/awesome [arg]"
category = "utilities"
hidden = false

[[commands.args]]
name = "arg"
description = "An optional argument"
required = false
default = "default_value"
arg_type = "string"  # string, number, boolean

# Hooks the plugin registers
[[hooks]]
hook_type = "tool_execute_before"
priority = 50  # Lower runs first
pattern = "*.rs"  # Tool pattern filter

[[hooks]]
hook_type = "session_start"
priority = 100

# Plugin dependencies
[[dependencies]]
id = "other-plugin"
version = ">=1.0.0"
optional = false

# Configuration schema
[config]
api_key = { description = "API key for the service", type = "string", required = true }
max_items = { description = "Maximum items to process", type = "number", default = 10 }
enabled = { description = "Enable feature", type = "boolean", default = true }

# WASM runtime settings
[wasm]
memory_pages = 256     # 64KB per page (256 = 16MB)
timeout_ms = 30000     # 30 seconds
wasi_enabled = true
wasi_caps = ["stdout", "stderr", "env"]
```

### Plugin Metadata Fields

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `id` | string | Yes | Unique identifier (alphanumeric, hyphens, underscores) |
| `name` | string | Yes | Human-readable name |
| `version` | string | Yes | Semantic version (e.g., "1.0.0") |
| `description` | string | No | Plugin description |
| `authors` | array | No | List of authors |
| `homepage` | string | No | Plugin homepage URL |
| `license` | string | No | License identifier |
| `min_cortex_version` | string | No | Minimum Cortex version required |
| `keywords` | array | No | Keywords for discovery |
| `icon` | string | No | Plugin icon (base64 or URL) |

---

## Capabilities

Capabilities declare what a plugin can do. Must be specified in the manifest.

| Capability | Description |
|------------|-------------|
| `commands` | Plugin can provide custom slash commands |
| `hooks` | Plugin can register hooks to intercept operations |
| `events` | Plugin can handle system events |
| `tools` | Plugin can provide MCP-style tools |
| `formatters` | Plugin can provide output formatters |
| `themes` | Plugin can provide custom themes |
| `config` | Plugin can access configuration |
| `filesystem` | Plugin can access file system (with permissions) |
| `shell` | Plugin can execute shell commands (with permissions) |
| `network` | Plugin can make network requests (with permissions) |

### Example

```toml
capabilities = ["commands", "hooks", "filesystem"]
```

---

## Permissions

Permissions control what resources a plugin can access.

### Permission Types

#### Read File
```toml
{ read_file = { paths = ["**/*.rs", "src/**/*"] } }
```

#### Write File
```toml
{ write_file = { paths = ["output/**/*"] } }
```

#### Execute Commands
```toml
{ execute = { commands = ["ls", "cat", "git"] } }
```

#### Network Access
```toml
{ network = { domains = ["api.github.com", "*.example.com"] } }
# Or allow all:
{ network = { domains = null } }
```

#### Environment Variables
```toml
{ environment = { vars = ["HOME", "PATH"] } }
# Or allow all:
{ environment = { vars = null } }
```

#### Configuration Access
```toml
{ config = { keys = ["model", "agent"] } }
```

#### Other Permissions
```toml
{ clipboard = {} }       # Clipboard access
{ notifications = {} }   # Show notifications
```

---

## Commands

Plugins can add custom slash commands to Cortex CLI.

### Command Definition

```toml
[[commands]]
name = "mycommand"
aliases = ["mc", "my"]
description = "Description shown in help"
usage = "/mycommand <required> [optional]"
category = "custom"
hidden = false

[[commands.args]]
name = "required_arg"
description = "A required argument"
required = true
arg_type = "string"

[[commands.args]]
name = "optional_arg"
description = "An optional argument"
required = false
default = "default"
arg_type = "number"
```

### Argument Types

- `string` - Text values
- `number` - Numeric values (integers or floats)
- `boolean` - True/false values

### Command Handler (WASM)

In your WASM module, implement a handler function:

```rust
// Function name must be cmd_<command_name> with hyphens replaced by underscores
#[no_mangle]
pub extern "C" fn cmd_mycommand() -> i32 {
    // Return 0 for success
    0
}
```

---

## Hooks

Hooks allow plugins to intercept and modify Cortex operations.

### Hook Types

#### Tool Hooks

| Hook Type | Description |
|-----------|-------------|
| `tool_execute_before` | Before tool execution - can modify args or abort |
| `tool_execute_after` | After tool execution - can modify output |

#### Chat/Message Hooks

| Hook Type | Description |
|-----------|-------------|
| `chat_message` | Process chat messages |

#### Permission Hooks

| Hook Type | Description |
|-----------|-------------|
| `permission_ask` | Handle permission requests |

#### Prompt/AI Hooks

| Hook Type | Description |
|-----------|-------------|
| `prompt_inject` | Modify prompts before AI processing |
| `ai_response_before` | Before AI starts generating |
| `ai_response_stream` | During AI streaming response |
| `ai_response_after` | After AI response completes |

#### Session Hooks

| Hook Type | Description |
|-----------|-------------|
| `session_start` | When a session starts |
| `session_end` | When a session ends |

#### File Operation Hooks

| Hook Type | Description |
|-----------|-------------|
| `file_operation_before` | Before file create/read/write/delete |
| `file_operation_after` | After file operation completes |

#### Command Hooks

| Hook Type | Description |
|-----------|-------------|
| `command_execute_before` | Before slash command execution |
| `command_execute_after` | After slash command execution |

#### Input Hooks

| Hook Type | Description |
|-----------|-------------|
| `input_intercept` | Intercept user input |

#### Error Hooks

| Hook Type | Description |
|-----------|-------------|
| `error_handle` | Handle errors |

#### Config Hooks

| Hook Type | Description |
|-----------|-------------|
| `config_changed` | Configuration changed |
| `model_changed` | Model changed |

#### Workspace Hooks

| Hook Type | Description |
|-----------|-------------|
| `workspace_changed` | Working directory changed |

#### Clipboard Hooks

| Hook Type | Description |
|-----------|-------------|
| `clipboard_copy` | Before clipboard copy |
| `clipboard_paste` | Before clipboard paste |

#### UI Hooks

| Hook Type | Description |
|-----------|-------------|
| `ui_render` | UI render customization |

#### Focus Hooks

| Hook Type | Description |
|-----------|-------------|
| `focus_change` | Application focus gained/lost |

### Hook Priority

Hooks are executed in priority order (lowest value first):

| Priority | Value | Use Case |
|----------|-------|----------|
| `HIGHEST` | 0 | Critical interceptors |
| `HIGH` | 25 | Important modifications |
| `NORMAL` | 100 | Default priority |
| `LOW` | 175 | Non-critical handlers |
| `LOWEST` | 255 | Final handlers |

### Hook Results

Hook handlers can return different results:

- **Continue**: Allow the operation and next hooks to run
- **Skip**: Skip remaining hooks but allow the operation  
- **Abort**: Cancel the operation entirely
- **Replace**: Replace the result with custom data

### Hook Definition Example

```toml
[[hooks]]
hook_type = "tool_execute_before"
priority = 50
pattern = "read*"  # Only intercept read-related tools
function = "on_tool_before"  # WASM function to call
```

---

## Events

The event system allows plugins to react to various system events.

### Event Types

#### Session Events
- `SessionStarted` - Session started
- `SessionEnded` - Session ended
- `SessionResumed` - Session resumed

#### Tool Events
- `ToolExecutionStarted` - Tool execution began
- `ToolExecutionCompleted` - Tool execution finished
- `ToolExecutionAborted` - Tool execution was cancelled

#### Chat/AI Events
- `ChatMessageReceived` - Message received
- `ChatMessageSent` - Message sent
- `AiResponseStarted` - AI response began
- `AiResponseChunk` - AI streaming chunk received
- `AiResponseCompleted` - AI response finished
- `AiResponseError` - AI response error

#### File Events
- `FileEdited` - File was edited
- `FileCreated` - File was created
- `FileDeleted` - File was deleted
- `FileRenamed` - File was renamed

#### Command Events
- `CommandStarted` - Command execution started
- `CommandCompleted` - Command execution completed

#### Config Events
- `ModelChanged` - Model was changed
- `ConfigChanged` - Configuration changed
- `AgentChanged` - Agent was changed

#### Workspace Events
- `WorkspaceChanged` - Working directory changed
- `ProjectDetected` - Project type detected

#### Plugin Events
- `PluginLoaded` - Plugin was loaded
- `PluginUnloaded` - Plugin was unloaded
- `PluginError` - Plugin error occurred
- `PluginInitialized` - Plugin initialized
- `PluginDisabled` - Plugin disabled
- `PluginEnabled` - Plugin enabled

#### Other Events
- `ErrorOccurred` - Error occurred
- `ClipboardCopy` - Clipboard copy
- `ClipboardPaste` - Clipboard paste
- `FocusGained` - Application gained focus
- `FocusLost` - Application lost focus
- `PermissionRequested` - Permission requested
- `PermissionGranted` - Permission granted
- `PermissionDenied` - Permission denied
- `Custom` - Custom plugin event
- `PluginMessage` - Inter-plugin message

### Subscribing to Events

Events are subscribed to through the event handler trait implementation in your plugin code.

---

## Plugin API

The Plugin API provides host functions that plugins can call.

### File System API

| Function | Description |
|----------|-------------|
| `read_file(path)` | Read file contents |
| `write_file(path, content)` | Write content to file |
| `file_exists(path)` | Check if file exists |
| `list_dir(path)` | List directory contents |
| `create_dir(path)` | Create directory |
| `delete_file(path)` | Delete file |

### Shell API

| Function | Description |
|----------|-------------|
| `execute(command)` | Execute shell command |

### Network API

| Function | Description |
|----------|-------------|
| `http_request(request)` | Make HTTP request |

### Logging API

| Function | Description |
|----------|-------------|
| `log(level, message)` | Log a message |

Log levels: `trace`, `debug`, `info`, `warn`, `error`

### Configuration API

| Function | Description |
|----------|-------------|
| `get_config(key)` | Get configuration value |
| `set_config(key, value)` | Set configuration value |

### Storage API

| Function | Description |
|----------|-------------|
| `storage_get(key)` | Get stored value |
| `storage_set(key, value)` | Set stored value |
| `storage_delete(key)` | Delete stored value |

### UI API

| Function | Description |
|----------|-------------|
| `show_notification(title, message)` | Show notification |
| `copy_to_clipboard(text)` | Copy to clipboard |

---

## Configuration

### Plugin System Configuration

The plugin system can be configured in your Cortex configuration:

```toml
[plugins]
# Search paths for plugins
search_paths = [
    "~/.cortex/plugins",
    "~/.config/cortex/plugins"
]

# Enable hot-reload during development
hot_reload = false

# Enable sandboxing (recommended)
sandbox_enabled = true

# Default memory limit (64KB per page)
default_memory_pages = 256

# Default execution timeout (ms)
default_timeout_ms = 30000

# Disabled plugins
disabled_plugins = ["plugin-to-disable"]

# Explicitly enabled plugins (empty = all enabled)
enabled_plugins = []

# Load built-in plugins
load_builtin_plugins = true

# Maximum concurrent plugin operations
max_concurrent = 4
```

### Per-Plugin Configuration

Configure individual plugins:

```toml
[plugins.plugin_configs.my-plugin]
api_key = "your-api-key"
max_items = 20
```

---

## CLI Commands

Manage plugins using the `cortex plugin` command.

### List Plugins

```bash
# List all installed plugins
cortex plugin list
cortex plugin ls

# Output as JSON
cortex plugin list --json

# Show only enabled plugins
cortex plugin list --enabled

# Show only disabled plugins
cortex plugin list --disabled
```

### Install Plugin

```bash
# Install from local directory
cortex plugin install /path/to/plugin

# Install with version
cortex plugin install my-plugin -v 1.0.0

# Force reinstall
cortex plugin install my-plugin --force
```

### Remove Plugin

```bash
# Remove a plugin
cortex plugin remove my-plugin
cortex plugin rm my-plugin

# Skip confirmation
cortex plugin remove my-plugin --yes
```

### Enable/Disable Plugin

```bash
# Enable a plugin
cortex plugin enable my-plugin

# Disable a plugin
cortex plugin disable my-plugin
```

### Show Plugin Info

```bash
# Show plugin details
cortex plugin show my-plugin
cortex plugin info my-plugin

# Output as JSON
cortex plugin show my-plugin --json
```

---

## Development Guide

### Prerequisites

1. **Rust toolchain** with wasm32-wasi target:
   ```bash
   rustup target add wasm32-wasi
   ```

2. **wee_alloc** for minimal WASM allocator

### Scaffold a New Plugin

Create a new plugin project manually or use the SDK:

```bash
mkdir my-plugin
cd my-plugin
```

### Create Cargo.toml

```toml
[package]
name = "my-plugin"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
wee_alloc = "0.4"

[profile.release]
opt-level = "s"
lto = true
```

### Create Plugin Code (src/lib.rs)

```rust
//! My Plugin - A Cortex plugin

#![no_std]

extern crate alloc;

// ============================================================================
// Host function imports
// ============================================================================

#[link(wasm_import_module = "cortex")]
extern "C" {
    /// Log a message: level (0=trace, 1=debug, 2=info, 3=warn, 4=error)
    fn log(level: i32, msg_ptr: i32, msg_len: i32);
}

// ============================================================================
// Logging helpers
// ============================================================================

fn log_message(level: i32, msg: &str) {
    unsafe {
        log(level, msg.as_ptr() as i32, msg.len() as i32);
    }
}

fn log_info(msg: &str) { log_message(2, msg); }

// ============================================================================
// Plugin lifecycle
// ============================================================================

/// Called when the plugin is initialized.
#[no_mangle]
pub extern "C" fn init() -> i32 {
    log_info("My Plugin initialized");
    0 // Return 0 for success
}

/// Called when the plugin is shutting down.
#[no_mangle]
pub extern "C" fn shutdown() -> i32 {
    log_info("My Plugin shutting down");
    0
}

// ============================================================================
// Command handlers
// ============================================================================

/// Handler for /hello command
#[no_mangle]
pub extern "C" fn cmd_hello() -> i32 {
    log_info("Hello command executed!");
    0
}

// ============================================================================
// Panic handler (required for no_std)
// ============================================================================

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

// ============================================================================
// Global allocator
// ============================================================================

#[global_allocator]
static ALLOC: wee_alloc::WeeAlloc = wee_alloc::WeeAlloc::INIT;
```

### Build the Plugin

```bash
cargo build --target wasm32-wasi --release
```

### Install the Plugin

```bash
mkdir -p ~/.cortex/plugins/my-plugin
cp target/wasm32-wasi/release/my_plugin.wasm ~/.cortex/plugins/my-plugin/plugin.wasm
cp plugin.toml ~/.cortex/plugins/my-plugin/
```

### Test the Plugin

```bash
# List plugins to verify installation
cortex plugin list

# Test your command
cortex
> /hello
```

---

## Best Practices

### Security

1. **Minimal Permissions**: Request only the permissions you need
2. **Sandboxing**: Always enable sandbox mode in production
3. **Input Validation**: Validate all inputs from users and external sources
4. **No Secrets in Code**: Use configuration for sensitive data

### Performance

1. **Efficient Memory Use**: Use appropriate memory page limits
2. **Timeout Handling**: Set reasonable timeouts
3. **Lazy Initialization**: Initialize resources only when needed
4. **Cleanup**: Always implement proper shutdown handling

### Compatibility

1. **Version Constraints**: Specify `min_cortex_version` if needed
2. **Dependencies**: Declare all plugin dependencies
3. **Semantic Versioning**: Follow semver for your plugin versions
4. **Backward Compatibility**: Maintain API compatibility in minor versions

### User Experience

1. **Clear Descriptions**: Provide helpful command descriptions
2. **Usage Examples**: Include usage patterns in command definitions
3. **Error Messages**: Provide clear, actionable error messages
4. **Documentation**: Include a README with your plugin

---

## Troubleshooting

### Plugin Not Loading

1. **Check manifest syntax**: Ensure `plugin.toml` is valid TOML
2. **Verify paths**: Check plugin is in a valid search path
3. **Check permissions**: Ensure files are readable
4. **View logs**: Check Cortex logs for error messages

```bash
# List plugins with verbose output
cortex plugin list --json
```

### Command Not Found

1. **Check registration**: Ensure command is in manifest `[[commands]]`
2. **Check naming**: Command handler function must be `cmd_<name>`
3. **Verify WASM**: Ensure `plugin.wasm` is compiled and present

### Permission Denied

1. **Check permissions**: Ensure required permissions are in manifest
2. **Check paths**: Verify file paths match permission patterns
3. **Check domains**: Verify network domains are allowed

### WASM Errors

1. **Memory limits**: Increase `memory_pages` if running out of memory
2. **Timeout**: Increase `timeout_ms` for long operations
3. **Compile errors**: Check Rust code compiles without errors

### Common Error Messages

| Error | Cause | Solution |
|-------|-------|----------|
| "Plugin ID cannot be empty" | Empty `id` in manifest | Set a valid plugin ID |
| "Invalid semver version" | Invalid version format | Use semantic versioning (e.g., "1.0.0") |
| "WASM file not found" | Missing `plugin.wasm` | Build and copy WASM file |
| "Command not found" | Unregistered command | Add to manifest `[[commands]]` |
| "Access denied" | Missing permission | Add required permission to manifest |

---

## API Reference

For detailed API documentation, see the Rust documentation:

```bash
cargo doc --package cortex-plugins --open
```

---

## Examples

### Example: File Counter Plugin

A plugin that counts files in the current directory.

**plugin.toml:**
```toml
[plugin]
id = "file-counter"
name = "File Counter"
version = "1.0.0"
description = "Count files in a directory"

capabilities = ["commands", "filesystem"]

permissions = [
    { read_file = { paths = ["**/*"] } }
]

[[commands]]
name = "count-files"
aliases = ["cf"]
description = "Count files in current directory"
usage = "/count-files [path]"
```

### Example: Auto-Formatter Hook

A plugin that auto-formats code after file edits.

**plugin.toml:**
```toml
[plugin]
id = "auto-formatter"
name = "Auto Formatter"
version = "1.0.0"
description = "Auto-format code after edits"

capabilities = ["hooks", "shell"]

permissions = [
    { execute = { commands = ["rustfmt", "prettier"] } }
]

[[hooks]]
hook_type = "file_operation_after"
priority = 100
pattern = "*.rs"
```

---

## Support

For issues and feature requests, please file an issue on the Cortex CLI repository.
