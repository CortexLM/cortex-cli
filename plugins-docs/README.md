# Cortex CLI Plugin System Documentation

This documentation covers the Cortex CLI WASM-based plugin system. Plugins allow you to extend Cortex CLI functionality through custom commands, hooks, event handlers, and more.

## 📚 Documentation Structure

### Getting Started
- [Overview](getting-started/overview.md) - Introduction to the plugin system
- [Quick Start](getting-started/quick-start.md) - Create your first plugin in minutes
- [Plugin Structure](getting-started/plugin-structure.md) - Directory layout and files

### Reference
- [Plugin Manifest](reference/manifest.md) - Complete `plugin.toml` reference
- [Capabilities](reference/capabilities.md) - Available plugin capabilities
- [Permissions](reference/permissions.md) - Permission types and usage
- [Commands](reference/commands.md) - Custom slash commands
- [Hooks](reference/hooks.md) - Hook types and usage
- [Events](reference/events.md) - Event system reference
- [Plugin API](reference/api.md) - Host functions for plugins
- [Configuration](reference/configuration.md) - System and plugin configuration
- [CLI Commands](reference/cli-commands.md) - Plugin management commands

### Guides
- [Development Guide](guides/development.md) - Building plugins with Rust/WASM
- [Best Practices](guides/best-practices.md) - Security, performance, and UX
- [Troubleshooting](guides/troubleshooting.md) - Common issues and solutions

### Examples
- [Example Plugins](examples/README.md) - Sample plugin implementations

---

## Key Features

- **WASM Runtime**: Plugins execute in isolated WebAssembly sandboxes for security
- **Hook System**: Intercept and modify tool execution, chat messages, permissions, and more
- **Custom Commands**: Add new slash commands to the CLI
- **Event Bus**: Subscribe to system events (session start/end, tool execution, etc.)
- **Configuration**: Plugins can define and access their own configuration
- **Hot Reload**: Development mode supports automatic plugin reloading

## Quick Links

| Task | Documentation |
|------|---------------|
| Create a plugin | [Quick Start](getting-started/quick-start.md) |
| Define commands | [Commands Reference](reference/commands.md) |
| Use hooks | [Hooks Reference](reference/hooks.md) |
| Request permissions | [Permissions Reference](reference/permissions.md) |
| Build WASM plugin | [Development Guide](guides/development.md) |
| Manage plugins | [CLI Commands](reference/cli-commands.md) |

## Installation Paths

Plugins are discovered from:

1. `~/.cortex/plugins/` - Global plugins
2. `~/.config/cortex/plugins/` - Config directory (Linux/macOS)
3. `./.cortex/plugins/` - Project-local plugins

## Support

For issues and feature requests, please file an issue on the Cortex CLI repository.
