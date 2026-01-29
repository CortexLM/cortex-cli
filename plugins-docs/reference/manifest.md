# Plugin Manifest Reference

The `plugin.toml` file is the manifest that defines all metadata, capabilities, and configuration for your plugin.

## Complete Example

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
arg_type = "string"

# Hooks the plugin registers
[[hooks]]
hook_type = "tool_execute_before"
priority = 50
pattern = "*.rs"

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
api_key = { description = "API key", type = "string", required = true }
max_items = { description = "Maximum items", type = "number", default = 10 }
enabled = { description = "Enable feature", type = "boolean", default = true }

# WASM runtime settings
[wasm]
memory_pages = 256
timeout_ms = 30000
wasi_enabled = true
wasi_caps = ["stdout", "stderr", "env"]
```

## [plugin] Section

Core plugin metadata.

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `id` | string | ✅ | Unique identifier (alphanumeric, hyphens, underscores) |
| `name` | string | ✅ | Human-readable name |
| `version` | string | ✅ | Semantic version (e.g., "1.0.0") |
| `description` | string | | Plugin description |
| `authors` | array | | List of author strings |
| `homepage` | string | | Plugin homepage URL |
| `license` | string | | License identifier (e.g., "MIT", "Apache-2.0") |
| `min_cortex_version` | string | | Minimum Cortex version required |
| `keywords` | array | | Keywords for discovery |
| `icon` | string | | Plugin icon (base64 or URL) |

### Example

```toml
[plugin]
id = "code-formatter"
name = "Code Formatter"
version = "2.1.0"
description = "Automatically format code files"
authors = ["Jane Developer <jane@example.com>"]
homepage = "https://github.com/jane/code-formatter"
license = "MIT"
min_cortex_version = "0.5.0"
keywords = ["formatting", "code", "lint"]
```

## capabilities

Top-level array declaring what the plugin can do.

```toml
capabilities = ["commands", "hooks", "events"]
```

See [Capabilities Reference](capabilities.md) for all options.

## permissions

Top-level array declaring required permissions.

```toml
permissions = [
    { read_file = { paths = ["**/*.rs"] } },
    { execute = { commands = ["cargo", "rustfmt"] } },
    { network = { domains = ["api.github.com"] } },
]
```

See [Permissions Reference](permissions.md) for all options.

## [[commands]]

Array of command definitions.

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `name` | string | ✅ | Command name (without `/`) |
| `aliases` | array | | Alternative names |
| `description` | string | ✅ | Help text description |
| `usage` | string | | Usage pattern |
| `category` | string | | Category for grouping |
| `hidden` | boolean | | Hide from help (default: false) |

### Command Arguments

```toml
[[commands.args]]
name = "filename"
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

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `name` | string | ✅ | Argument name |
| `description` | string | | Help text |
| `required` | boolean | | Is argument required (default: false) |
| `default` | string | | Default value |
| `arg_type` | string | | Type: "string", "number", "boolean" |

## [[hooks]]

Array of hook registrations.

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `hook_type` | string | ✅ | Type of hook (see [Hooks Reference](hooks.md)) |
| `priority` | integer | | Execution priority (lower = first, default: 100) |
| `pattern` | string | | Filter pattern |
| `function` | string | | WASM function name to call |

### Example

```toml
[[hooks]]
hook_type = "tool_execute_before"
priority = 50
pattern = "read*"
function = "on_tool_before"

[[hooks]]
hook_type = "file_operation_after"
priority = 100
pattern = "*.rs"
```

## [[dependencies]]

Array of plugin dependencies.

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `id` | string | ✅ | Dependency plugin ID |
| `version` | string | ✅ | Required version (semver range) |
| `optional` | boolean | | Is dependency optional (default: false) |

### Example

```toml
[[dependencies]]
id = "core-utils"
version = ">=1.0.0"

[[dependencies]]
id = "advanced-features"
version = "^2.0"
optional = true
```

## [config]

Configuration schema for the plugin.

```toml
[config]
field_name = { description = "...", type = "...", default = ..., required = ... }
```

### Field Properties

| Property | Type | Description |
|----------|------|-------------|
| `description` | string | Field description |
| `type` | string | "string", "number", "boolean", "array", "object" |
| `default` | any | Default value |
| `required` | boolean | Is field required |
| `validation` | object | Validation constraints |

### Validation Constraints

```toml
[config]
port = { 
    description = "Port number", 
    type = "number", 
    default = 8080,
    validation = { min = 1, max = 65535 }
}

name = {
    description = "Name",
    type = "string",
    validation = { pattern = "^[a-z]+$" }
}

level = {
    description = "Log level",
    type = "string",
    validation = { enum_values = ["debug", "info", "warn", "error"] }
}
```

## [wasm]

WASM runtime settings.

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `memory_pages` | integer | 256 | Memory limit (64KB per page) |
| `timeout_ms` | integer | 30000 | Execution timeout (ms) |
| `wasi_enabled` | boolean | true | Enable WASI preview1 |
| `wasi_caps` | array | [] | WASI capabilities |

### WASI Capabilities

- `stdin` - Standard input access
- `stdout` - Standard output access
- `stderr` - Standard error access
- `env` - Environment variables
- `preopened_dirs` - Preopened directories
- `random` - Random number generator
- `clocks` - Clock access

### Example

```toml
[wasm]
memory_pages = 512        # 32 MB
timeout_ms = 60000        # 60 seconds
wasi_enabled = true
wasi_caps = ["stdout", "stderr", "env", "random"]
```

## Validation

The manifest is validated when the plugin loads:

1. **Required fields**: `plugin.id`, `plugin.name`, `plugin.version`
2. **ID format**: Alphanumeric, hyphens, underscores only
3. **Version format**: Valid semver (e.g., "1.0.0")
4. **Command names**: Cannot be empty
5. **Hook types**: Must be valid hook type identifiers

## Next Steps

- [Capabilities Reference](capabilities.md)
- [Permissions Reference](permissions.md)
- [Commands Reference](commands.md)
- [Hooks Reference](hooks.md)
