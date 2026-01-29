# Configuration Reference

This document covers plugin system configuration and per-plugin settings.

## Plugin System Configuration

Configure the plugin system in your Cortex configuration file.

### Full Configuration

```toml
[plugins]
# Plugin search paths
search_paths = [
    "~/.cortex/plugins",
    "~/.config/cortex/plugins",
    "./.cortex/plugins"
]

# Enable hot-reload during development
hot_reload = false

# Enable sandboxing (recommended)
sandbox_enabled = true

# Default memory limit for plugins (64KB per page)
default_memory_pages = 256

# Default execution timeout (milliseconds)
default_timeout_ms = 30000

# Plugins to disable
disabled_plugins = ["plugin-to-disable"]

# Plugins to enable (empty = all enabled)
enabled_plugins = []

# Load built-in plugins
load_builtin_plugins = true

# WASM cache directory
cache_dir = "~/.cache/cortex/plugins"

# Maximum concurrent plugin operations
max_concurrent = 4
```

### Configuration Options

#### search_paths

Directories to search for plugins.

```toml
search_paths = [
    "~/.cortex/plugins",
    "/usr/share/cortex/plugins"
]
```

**Default:**
- `~/.cortex/plugins/`
- `~/.config/cortex/plugins/`
- `./.cortex/plugins/`

#### hot_reload

Enable automatic plugin reloading when files change.

```toml
hot_reload = true  # Development mode
hot_reload = false # Production (default)
```

**Note:** Only recommended for development.

#### sandbox_enabled

Enable WASM sandbox isolation.

```toml
sandbox_enabled = true  # Recommended (default)
sandbox_enabled = false # Disable sandboxing
```

**Warning:** Disabling sandbox reduces security.

#### default_memory_pages

Default memory limit for plugins (64KB per page).

```toml
default_memory_pages = 256  # 16 MB (default)
default_memory_pages = 512  # 32 MB
default_memory_pages = 1024 # 64 MB
```

#### default_timeout_ms

Default execution timeout in milliseconds.

```toml
default_timeout_ms = 30000  # 30 seconds (default)
default_timeout_ms = 60000  # 60 seconds
default_timeout_ms = 120000 # 2 minutes
```

#### disabled_plugins

List of plugin IDs to disable.

```toml
disabled_plugins = ["problematic-plugin", "deprecated-plugin"]
```

#### enabled_plugins

Explicitly enable only these plugins. Empty means all plugins are enabled.

```toml
# Enable all plugins (default)
enabled_plugins = []

# Enable only specific plugins
enabled_plugins = ["essential-plugin", "required-plugin"]
```

#### load_builtin_plugins

Whether to load built-in plugins.

```toml
load_builtin_plugins = true  # Default
load_builtin_plugins = false # Disable built-ins
```

#### cache_dir

Directory for WASM compilation cache.

```toml
cache_dir = "~/.cache/cortex/plugins"
```

#### max_concurrent

Maximum number of concurrent plugin operations.

```toml
max_concurrent = 4  # Default
max_concurrent = 8  # More parallelism
max_concurrent = 1  # Sequential only
```

---

## Per-Plugin Configuration

Configure individual plugins under `[plugins.plugin_configs]`.

### Example

```toml
[plugins.plugin_configs.my-plugin]
api_key = "your-api-key"
max_items = 20
debug_mode = false

[plugins.plugin_configs.code-formatter]
indent_size = 4
use_tabs = false
line_width = 100
```

### Accessing Configuration

Plugins access their configuration via the API:

```rust
// In your plugin
if let Some(api_key) = api.get_config("api_key").await {
    // Use the API key
}
```

### Configuration Schema

Plugins define their configuration schema in the manifest:

```toml
[config]
api_key = { description = "API key", type = "string", required = true }
max_items = { description = "Max items", type = "number", default = 10 }
debug_mode = { description = "Debug mode", type = "boolean", default = false }
```

**Field Properties:**

| Property | Type | Description |
|----------|------|-------------|
| `description` | string | Field description |
| `type` | string | "string", "number", "boolean", "array", "object" |
| `default` | any | Default value |
| `required` | boolean | Is field required |
| `validation` | object | Validation constraints |

### Validation

```toml
[config]
port = {
    description = "Port number",
    type = "number",
    default = 8080,
    validation = { min = 1, max = 65535 }
}

format = {
    description = "Output format",
    type = "string",
    validation = { enum_values = ["json", "yaml", "toml"] }
}

pattern = {
    description = "File pattern",
    type = "string",
    validation = { pattern = "^[a-zA-Z*]+$" }
}
```

---

## Environment Variables

Plugin configuration can reference environment variables:

```toml
[plugins.plugin_configs.my-plugin]
api_key = "${MY_PLUGIN_API_KEY}"
```

---

## Configuration Precedence

Configuration is resolved in order (later overrides earlier):

1. Plugin default values (from manifest)
2. System configuration file
3. Project-local configuration
4. Environment variables
5. Runtime overrides

---

## Runtime Configuration

Plugins can modify their configuration at runtime:

```rust
// Read current value
let value = api.get_config("setting").await;

// Update value
api.set_config("setting", serde_json::json!("new_value")).await?;
```

**Note:** Runtime changes may not persist across sessions.

---

## Configuration Files Location

| Platform | System Config | User Config |
|----------|---------------|-------------|
| Linux | `/etc/cortex/config.toml` | `~/.config/cortex/config.toml` |
| macOS | `/etc/cortex/config.toml` | `~/Library/Application Support/cortex/config.toml` |
| Windows | `%ProgramData%\cortex\config.toml` | `%AppData%\cortex\config.toml` |

Project-local: `./.cortex/config.toml`

---

## Example Configurations

### Development Setup

```toml
[plugins]
hot_reload = true
sandbox_enabled = true
default_timeout_ms = 60000

search_paths = [
    "~/.cortex/plugins",
    "./dev-plugins"  # Local development
]

[plugins.plugin_configs.my-dev-plugin]
debug_mode = true
verbose_logging = true
```

### Production Setup

```toml
[plugins]
hot_reload = false
sandbox_enabled = true
default_memory_pages = 256
default_timeout_ms = 30000
max_concurrent = 4

disabled_plugins = ["debug-tools", "dev-helpers"]

[plugins.plugin_configs.production-plugin]
debug_mode = false
cache_enabled = true
```

### Minimal Setup

```toml
[plugins]
enabled_plugins = ["essential-plugin"]
load_builtin_plugins = false
```

## Next Steps

- [CLI Commands](cli-commands.md) - Manage plugins via CLI
- [Best Practices](../guides/best-practices.md) - Configuration tips
- [Troubleshooting](../guides/troubleshooting.md) - Config issues
