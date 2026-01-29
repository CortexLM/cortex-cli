# Plugin System Overview

The Cortex CLI plugin system provides a secure and extensible way to add custom functionality to the CLI. Plugins run in isolated WebAssembly (WASM) sandboxes, ensuring security while providing powerful capabilities.

## What Are Plugins?

Plugins are self-contained extensions that add new features to Cortex CLI. Each plugin:

- Runs in an isolated WASM sandbox for security
- Defines its capabilities and required permissions
- Can add custom slash commands
- Can hook into various system operations
- Can react to system events

## Key Features

### WASM Runtime
Plugins execute in isolated WebAssembly sandboxes. This provides:
- **Security**: Plugins can only access what they're explicitly permitted
- **Portability**: Same plugin binary works across platforms
- **Performance**: Near-native execution speed

### Hook System
Intercept and modify operations:
- Tool execution (before/after)
- Chat messages
- Permission requests
- File operations
- AI responses
- And many more...

### Custom Commands
Add new slash commands:
- Full argument parsing support
- Autocomplete integration
- Category organization
- Alias support

### Event Bus
React to system events:
- Session start/end
- Tool execution
- File changes
- Configuration changes
- And more...

### Configuration
Plugins can:
- Define their own configuration schema
- Store persistent data
- Access system configuration (with permission)

### Hot Reload
During development:
- Automatic plugin reloading on changes
- Fast iteration cycle
- No restart required

## Architecture

```
┌─────────────────────────────────────────────────┐
│                  Cortex CLI                      │
├─────────────────────────────────────────────────┤
│                 Plugin Manager                   │
│  ┌──────────┐ ┌──────────┐ ┌──────────────────┐ │
│  │ Commands │ │  Hooks   │ │   Event Bus      │ │
│  └──────────┘ └──────────┘ └──────────────────┘ │
├─────────────────────────────────────────────────┤
│                 WASM Runtime                     │
│  ┌──────────────────────────────────────────┐   │
│  │           Plugin Sandbox                  │   │
│  │  ┌────────┐ ┌────────┐ ┌────────┐        │   │
│  │  │Plugin A│ │Plugin B│ │Plugin C│        │   │
│  │  └────────┘ └────────┘ └────────┘        │   │
│  └──────────────────────────────────────────┘   │
├─────────────────────────────────────────────────┤
│                  Host Functions                  │
│  ┌─────┐ ┌─────────┐ ┌─────────┐ ┌──────────┐  │
│  │ FS  │ │ Network │ │  Shell  │ │ Logging  │  │
│  └─────┘ └─────────┘ └─────────┘ └──────────┘  │
└─────────────────────────────────────────────────┘
```

## Plugin Lifecycle

1. **Discovery**: Cortex scans plugin directories for `plugin.toml` manifests
2. **Loading**: Valid plugins are compiled and loaded into the WASM runtime
3. **Initialization**: Each plugin's `init()` function is called
4. **Active**: Plugin commands/hooks/events are available
5. **Shutdown**: Plugin's `shutdown()` function is called on exit

## Security Model

Plugins operate under a strict permission model:

- **Capability Declaration**: Plugins must declare what they can do
- **Permission Requests**: Specific resources require explicit permissions
- **Sandbox Isolation**: Each plugin runs in its own WASM sandbox
- **Resource Limits**: Memory and execution time are bounded

## Next Steps

- [Quick Start](quick-start.md) - Create your first plugin
- [Plugin Structure](plugin-structure.md) - Understand plugin anatomy
- [Development Guide](../guides/development.md) - Build with Rust/WASM
