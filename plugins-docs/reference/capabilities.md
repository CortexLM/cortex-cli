# Capabilities Reference

Capabilities declare what a plugin can do. They must be specified in the manifest's top-level `capabilities` array.

## Available Capabilities

| Capability | Description |
|------------|-------------|
| `commands` | Plugin can provide custom slash commands |
| `hooks` | Plugin can register hooks to intercept operations |
| `events` | Plugin can handle system events |
| `tools` | Plugin can provide MCP-style tools |
| `formatters` | Plugin can provide output formatters |
| `themes` | Plugin can provide custom themes |
| `config` | Plugin can access configuration |
| `filesystem` | Plugin can access file system (requires permissions) |
| `shell` | Plugin can execute shell commands (requires permissions) |
| `network` | Plugin can make network requests (requires permissions) |

## Usage

Declare capabilities in your `plugin.toml`:

```toml
capabilities = ["commands", "hooks", "filesystem"]
```

## Capability Details

### commands

Allows the plugin to define custom slash commands.

```toml
capabilities = ["commands"]

[[commands]]
name = "mycommand"
description = "My custom command"
```

**Required for:**
- Adding new `/command` entries
- Command autocompletion

### hooks

Allows the plugin to register hooks that intercept operations.

```toml
capabilities = ["hooks"]

[[hooks]]
hook_type = "tool_execute_before"
priority = 100
```

**Required for:**
- Intercepting tool execution
- Modifying chat messages
- Handling permission requests
- File operation hooks
- And all other hook types

### events

Allows the plugin to subscribe to system events.

```toml
capabilities = ["events"]
```

**Required for:**
- Reacting to session start/end
- Monitoring tool execution
- Tracking file changes
- Configuration change notifications

### tools

Allows the plugin to provide MCP-style tools.

```toml
capabilities = ["tools"]
```

**Required for:**
- Exposing tools to AI models
- MCP tool protocol integration

### formatters

Allows the plugin to provide custom output formatters.

```toml
capabilities = ["formatters"]
```

**Required for:**
- Custom message formatting
- Output transformation

### themes

Allows the plugin to provide custom UI themes.

```toml
capabilities = ["themes"]
```

**Required for:**
- Custom color schemes
- UI styling

### config

Allows the plugin to access system configuration.

```toml
capabilities = ["config"]
```

**Required for:**
- Reading configuration values
- Configuration change hooks
- Setting configuration (with permissions)

### filesystem

Allows the plugin to access the file system.

```toml
capabilities = ["filesystem"]

# Also requires permissions
permissions = [
    { read_file = { paths = ["**/*.md"] } },
    { write_file = { paths = ["output/**/*"] } },
]
```

**Required for:**
- Reading files
- Writing files
- Directory operations
- File existence checks

**Note:** Requires corresponding [permissions](permissions.md).

### shell

Allows the plugin to execute shell commands.

```toml
capabilities = ["shell"]

# Also requires permissions
permissions = [
    { execute = { commands = ["ls", "cat", "grep"] } },
]
```

**Required for:**
- Running shell commands
- Process execution

**Note:** Requires corresponding [permissions](permissions.md).

### network

Allows the plugin to make network requests.

```toml
capabilities = ["network"]

# Also requires permissions
permissions = [
    { network = { domains = ["api.github.com"] } },
]
```

**Required for:**
- HTTP requests
- API calls
- Remote data fetching

**Note:** Requires corresponding [permissions](permissions.md).

## Capability Combinations

Common capability combinations:

### Command Plugin

```toml
capabilities = ["commands"]
```

### Hook Plugin

```toml
capabilities = ["hooks"]
```

### Event Listener

```toml
capabilities = ["events"]
```

### File Processing Plugin

```toml
capabilities = ["commands", "filesystem"]

permissions = [
    { read_file = { paths = ["**/*"] } },
    { write_file = { paths = ["output/**/*"] } },
]
```

### API Integration Plugin

```toml
capabilities = ["commands", "network", "config"]

permissions = [
    { network = { domains = ["api.example.com"] } },
    { config = { keys = ["api_key"] } },
]
```

### Full-Featured Plugin

```toml
capabilities = ["commands", "hooks", "events", "filesystem", "shell", "network", "config"]

permissions = [
    { read_file = { paths = ["**/*"] } },
    { write_file = { paths = ["output/**/*"] } },
    { execute = { commands = ["git", "cargo"] } },
    { network = { domains = ["*.github.com"] } },
]
```

## Security Implications

| Capability | Security Level | Notes |
|------------|----------------|-------|
| `commands` | Low | User-initiated only |
| `hooks` | Medium | Can intercept operations |
| `events` | Low | Read-only system events |
| `tools` | Medium | Exposed to AI |
| `formatters` | Low | Output only |
| `themes` | Low | UI styling only |
| `config` | Low-Medium | Depends on permissions |
| `filesystem` | High | Requires permissions |
| `shell` | High | Requires permissions |
| `network` | High | Requires permissions |

## Best Practices

1. **Minimal Capabilities**: Request only what you need
2. **Document Usage**: Explain why each capability is needed
3. **Combine with Permissions**: High-risk capabilities need permissions
4. **Test Without**: Ensure plugin fails gracefully without capabilities

## Next Steps

- [Permissions Reference](permissions.md) - Configure resource access
- [Hooks Reference](hooks.md) - Available hook types
- [Events Reference](events.md) - System events
