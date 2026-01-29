# Commands Reference

Plugins can add custom slash commands to Cortex CLI.

## Defining Commands

Commands are defined in the `[[commands]]` array in your manifest:

```toml
capabilities = ["commands"]

[[commands]]
name = "mycommand"
aliases = ["mc", "my"]
description = "Description shown in help"
usage = "/mycommand <required> [optional]"
category = "custom"
hidden = false
```

## Command Fields

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `name` | string | ✅ | Command name (without `/`) |
| `aliases` | array | | Alternative command names |
| `description` | string | ✅ | Help text shown in command list |
| `usage` | string | | Usage pattern for help |
| `category` | string | | Category for grouping in help |
| `hidden` | boolean | | Hide from help (default: false) |

## Command Arguments

Define arguments with `[[commands.args]]`:

```toml
[[commands]]
name = "process"
description = "Process files"
usage = "/process <file> [--count N]"

[[commands.args]]
name = "file"
description = "File to process"
required = true
arg_type = "string"

[[commands.args]]
name = "count"
description = "Number of items"
required = false
default = "10"
arg_type = "number"
```

### Argument Fields

| Field | Type | Required | Default | Description |
|-------|------|----------|---------|-------------|
| `name` | string | ✅ | | Argument name |
| `description` | string | | "" | Help text |
| `required` | boolean | | false | Is argument required |
| `default` | string | | | Default value |
| `arg_type` | string | | "string" | Type: "string", "number", "boolean" |

### Argument Types

#### string
Text values. Default type.

```toml
[[commands.args]]
name = "message"
arg_type = "string"
```

#### number
Numeric values (integers or floats).

```toml
[[commands.args]]
name = "count"
arg_type = "number"
default = "5"
```

#### boolean
True/false values.

```toml
[[commands.args]]
name = "verbose"
arg_type = "boolean"
default = "false"
```

## Implementing Command Handlers

In your WASM module, implement handler functions:

```rust
// Function name: cmd_<command_name>
// Hyphens become underscores

#[no_mangle]
pub extern "C" fn cmd_mycommand() -> i32 {
    // Command logic here
    0 // Return 0 for success
}

#[no_mangle]
pub extern "C" fn cmd_process() -> i32 {
    // Handler for /process command
    0
}
```

### Naming Convention

| Command Name | Function Name |
|--------------|---------------|
| `mycommand` | `cmd_mycommand` |
| `my-command` | `cmd_my_command` |
| `do_thing` | `cmd_do_thing` |

### Return Values

| Value | Meaning |
|-------|---------|
| 0 | Success |
| Non-zero | Error |

## Command Examples

### Simple Command

```toml
[[commands]]
name = "hello"
description = "Say hello"
usage = "/hello"
```

```rust
#[no_mangle]
pub extern "C" fn cmd_hello() -> i32 {
    log_info("Hello, World!");
    0
}
```

### Command with Aliases

```toml
[[commands]]
name = "format"
aliases = ["fmt", "f"]
description = "Format current file"
usage = "/format"
category = "editing"
```

### Command with Arguments

```toml
[[commands]]
name = "search"
aliases = ["s", "find"]
description = "Search for text in files"
usage = "/search <pattern> [--path PATH]"

[[commands.args]]
name = "pattern"
description = "Search pattern (regex)"
required = true
arg_type = "string"

[[commands.args]]
name = "path"
description = "Path to search in"
required = false
default = "."
arg_type = "string"
```

### Hidden Command

```toml
[[commands]]
name = "debug-info"
description = "Show debug information"
hidden = true
```

### Categorized Commands

```toml
[[commands]]
name = "git-status"
description = "Show git status"
category = "git"

[[commands]]
name = "git-commit"
description = "Commit changes"
category = "git"

[[commands]]
name = "lint"
description = "Run linter"
category = "code-quality"

[[commands]]
name = "test"
description = "Run tests"
category = "code-quality"
```

## Command Actions

Command handlers can trigger UI actions through return values and API calls:

### Display Message

```rust
#[no_mangle]
pub extern "C" fn cmd_hello() -> i32 {
    log_info("Message to display");
    0
}
```

### Copy to Clipboard

```rust
// Using the host API
copy_to_clipboard("Text to copy");
```

### Show Notification

```rust
// Using the host API
show_notification("Title", "Notification message");
```

## Usage Patterns

Document usage with clear patterns:

```toml
# Required argument
usage = "/command <required>"

# Optional argument
usage = "/command [optional]"

# Combined
usage = "/command <required> [optional]"

# Flags
usage = "/command [--flag]"

# Named arguments
usage = "/command [--name VALUE]"

# Multiple options
usage = "/command <file> [--format FORMAT] [--output PATH]"
```

## Best Practices

### 1. Clear Descriptions

```toml
# Good
description = "Format the current file using the configured formatter"

# Bad
description = "format"
```

### 2. Helpful Usage Patterns

```toml
# Good
usage = "/search <pattern> [--path PATH] [--ignore-case]"

# Bad
usage = "/search"
```

### 3. Intuitive Aliases

```toml
# Common patterns
aliases = ["ls"]       # for list
aliases = ["rm"]       # for remove
aliases = ["q"]        # for quit
```

### 4. Logical Categories

Group related commands:

- `git` - Git operations
- `file` - File operations
- `edit` - Editing commands
- `debug` - Development tools

### 5. Graceful Errors

Return non-zero on errors and log helpful messages:

```rust
#[no_mangle]
pub extern "C" fn cmd_process() -> i32 {
    if !file_exists("input.txt") {
        log_error("File 'input.txt' not found");
        return 1;
    }
    // Process file...
    0
}
```

## Next Steps

- [Hooks Reference](hooks.md) - Intercept operations
- [Plugin API](api.md) - Available functions
- [Development Guide](../guides/development.md) - Build your plugin
