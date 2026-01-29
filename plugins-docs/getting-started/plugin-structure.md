# Plugin Structure

This document describes the file structure and layout of a Cortex CLI plugin.

## Directory Layout

A minimal plugin:

```
my-plugin/
└── plugin.toml      # Plugin manifest (required)
```

A complete plugin:

```
my-plugin/
├── plugin.toml      # Plugin manifest (required)
├── plugin.wasm      # Compiled WASM module
├── README.md        # Documentation
├── LICENSE          # License file
├── Cargo.toml       # Rust project manifest
└── src/
    └── lib.rs       # Plugin source code
```

## Required Files

### plugin.toml

The manifest file is the only required file. It contains:

- Plugin metadata (id, name, version)
- Capabilities declaration
- Permission requests
- Command definitions
- Hook registrations
- Configuration schema

See [Manifest Reference](../reference/manifest.md) for full documentation.

### plugin.wasm

The compiled WebAssembly module containing your plugin code. Required if your plugin:

- Provides commands with custom logic
- Registers hook handlers
- Handles events

## Installation Paths

Plugins are discovered from these directories (in order):

| Priority | Path | Scope |
|----------|------|-------|
| 1 | `~/.cortex/plugins/` | Global (user) |
| 2 | `~/.config/cortex/plugins/` | Config directory |
| 3 | `./.cortex/plugins/` | Project-local |

Project-local plugins take precedence over global plugins with the same ID.

## Plugin ID Requirements

The plugin ID must:

- Be unique across all installed plugins
- Contain only alphanumeric characters, hyphens, and underscores
- Not be empty
- Match the directory name (recommended)

Examples:
- ✅ `my-plugin`
- ✅ `code_formatter`
- ✅ `plugin123`
- ❌ `my plugin` (spaces not allowed)
- ❌ `plugin@2.0` (special characters not allowed)

## Version Format

Plugin versions must follow [Semantic Versioning](https://semver.org/):

```
MAJOR.MINOR.PATCH
```

Examples:
- `1.0.0` - Initial release
- `1.1.0` - Added features (backward compatible)
- `2.0.0` - Breaking changes

## File Conventions

### Source Code

If building with Rust:

```
my-plugin/
├── Cargo.toml
├── Cargo.lock
└── src/
    └── lib.rs
```

### Documentation

```
my-plugin/
├── README.md        # Plugin overview
├── CHANGELOG.md     # Version history
└── docs/
    └── *.md         # Additional documentation
```

### Configuration Files

```
my-plugin/
├── plugin.toml      # Manifest
└── config/
    └── defaults.toml  # Default configuration values
```

## Multiple Plugin Installation

You can install multiple plugins:

```
~/.cortex/plugins/
├── plugin-a/
│   └── plugin.toml
├── plugin-b/
│   ├── plugin.toml
│   └── plugin.wasm
└── plugin-c/
    ├── plugin.toml
    ├── plugin.wasm
    └── README.md
```

## Development Setup

For plugin development, use this structure:

```
my-plugin-dev/
├── plugin.toml        # Manifest
├── Cargo.toml         # Rust project
├── Cargo.lock
├── src/
│   └── lib.rs         # Source code
├── target/            # Build output (gitignored)
├── tests/
│   └── *.rs           # Tests
├── .gitignore
└── README.md
```

Example `.gitignore`:

```gitignore
target/
Cargo.lock
*.wasm
```

## Next Steps

- [Manifest Reference](../reference/manifest.md) - Full manifest documentation
- [Development Guide](../guides/development.md) - Build and test plugins
- [Quick Start](quick-start.md) - Create your first plugin
