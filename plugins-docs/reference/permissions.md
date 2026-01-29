# Permissions Reference

Permissions control what resources a plugin can access. They work together with capabilities to provide fine-grained access control.

## Overview

Permissions are declared in the manifest's top-level `permissions` array:

```toml
permissions = [
    { read_file = { paths = ["**/*.rs"] } },
    { network = { domains = ["api.github.com"] } },
]
```

## Permission Types

### read_file

Read access to files matching specified patterns.

```toml
{ read_file = { paths = ["**/*.rs", "src/**/*", "Cargo.toml"] } }
```

**Pattern Syntax:**
- `*` - Match any characters except `/`
- `**` - Match any characters including `/`
- `?` - Match single character

**Examples:**
```toml
# All Rust files
{ read_file = { paths = ["**/*.rs"] } }

# Specific directory
{ read_file = { paths = ["src/**/*"] } }

# Multiple patterns
{ read_file = { paths = ["*.md", "*.txt", "docs/**/*"] } }

# All files (use with caution)
{ read_file = { paths = ["**/*"] } }
```

### write_file

Write access to files matching specified patterns.

```toml
{ write_file = { paths = ["output/**/*", "generated/*.json"] } }
```

**Examples:**
```toml
# Output directory only
{ write_file = { paths = ["output/**/*"] } }

# Specific file types
{ write_file = { paths = ["**/*.generated.rs"] } }

# Combined read/write
permissions = [
    { read_file = { paths = ["**/*.rs"] } },
    { write_file = { paths = ["**/*.rs"] } },
]
```

### execute

Execute specific shell commands.

```toml
{ execute = { commands = ["ls", "cat", "grep", "git"] } }
```

**Examples:**
```toml
# Specific commands
{ execute = { commands = ["cargo", "rustfmt", "clippy"] } }

# Git commands
{ execute = { commands = ["git"] } }

# Multiple tools
{ execute = { commands = ["npm", "node", "npx"] } }
```

**Security Note:** Be specific. Avoid wildcard command permissions.

### network

Network access to specified domains.

```toml
{ network = { domains = ["api.github.com", "*.example.com"] } }
```

**Examples:**
```toml
# Single domain
{ network = { domains = ["api.github.com"] } }

# Subdomain wildcard
{ network = { domains = ["*.github.com"] } }

# Multiple domains
{ network = { domains = ["api.github.com", "raw.githubusercontent.com"] } }

# All domains (use with extreme caution)
{ network = { domains = null } }
```

### environment

Access to environment variables.

```toml
{ environment = { vars = ["HOME", "PATH", "USER"] } }
```

**Examples:**
```toml
# Specific variables
{ environment = { vars = ["HOME", "CARGO_HOME"] } }

# API keys (common pattern)
{ environment = { vars = ["MY_PLUGIN_API_KEY"] } }

# All environment variables (use with caution)
{ environment = { vars = null } }
```

### config

Access to Cortex configuration values.

```toml
{ config = { keys = ["model", "agent", "theme"] } }
```

**Examples:**
```toml
# Read specific settings
{ config = { keys = ["model", "temperature"] } }

# All configuration (use with caution)
{ config = { keys = null } }
```

### clipboard

Access to system clipboard.

```toml
{ clipboard = {} }
```

Allows:
- Reading clipboard contents
- Writing to clipboard

### notifications

Permission to show system notifications.

```toml
{ notifications = {} }
```

Allows:
- Desktop notifications
- In-app notifications

## Combined Examples

### File Processing Plugin

```toml
capabilities = ["commands", "filesystem"]

permissions = [
    { read_file = { paths = ["**/*"] } },
    { write_file = { paths = ["output/**/*"] } },
]
```

### Code Formatter Plugin

```toml
capabilities = ["commands", "hooks", "filesystem", "shell"]

permissions = [
    { read_file = { paths = ["**/*.rs", "**/*.js", "**/*.py"] } },
    { write_file = { paths = ["**/*.rs", "**/*.js", "**/*.py"] } },
    { execute = { commands = ["rustfmt", "prettier", "black"] } },
]
```

### API Integration Plugin

```toml
capabilities = ["commands", "network", "config"]

permissions = [
    { network = { domains = ["api.example.com"] } },
    { config = { keys = ["api_key", "api_endpoint"] } },
    { environment = { vars = ["EXAMPLE_API_KEY"] } },
]
```

### Git Integration Plugin

```toml
capabilities = ["commands", "hooks", "filesystem", "shell"]

permissions = [
    { read_file = { paths = ["**/*"] } },
    { execute = { commands = ["git"] } },
]
```

### Full Development Plugin

```toml
capabilities = ["commands", "hooks", "events", "filesystem", "shell", "network"]

permissions = [
    { read_file = { paths = ["**/*"] } },
    { write_file = { paths = ["**/*"] } },
    { execute = { commands = ["cargo", "npm", "git", "docker"] } },
    { network = { domains = ["*.github.com", "registry.npmjs.org", "crates.io"] } },
    { clipboard = {} },
    { notifications = {} },
]
```

## Permission Validation

Permissions are validated at runtime:

1. **Path matching**: File operations check against allowed paths
2. **Command matching**: Shell execution checks allowed commands
3. **Domain matching**: Network requests check allowed domains

If a permission check fails, the operation is denied with an error.

## Security Best Practices

### 1. Minimal Permissions

Request only what you need:

```toml
# Good: Specific paths
{ read_file = { paths = ["src/**/*.rs"] } }

# Bad: All files
{ read_file = { paths = ["**/*"] } }
```

### 2. Specific Commands

List exact commands:

```toml
# Good: Specific commands
{ execute = { commands = ["cargo", "rustfmt"] } }

# Bad: Too broad (if it were allowed)
# Never request "all commands"
```

### 3. Domain Allowlisting

Specify exact domains:

```toml
# Good: Specific domain
{ network = { domains = ["api.github.com"] } }

# Bad: All domains
{ network = { domains = null } }
```

### 4. Document Permissions

Explain why each permission is needed in your README.

## Troubleshooting

### Permission Denied Errors

1. Check manifest has correct permission
2. Verify path pattern matches the file
3. Ensure capability is declared

### Common Issues

| Error | Cause | Solution |
|-------|-------|----------|
| "Access to path not allowed" | Missing `read_file`/`write_file` | Add path to permissions |
| "Command not allowed" | Missing `execute` permission | Add command to list |
| "Domain not allowed" | Missing `network` permission | Add domain to list |

## Next Steps

- [Capabilities Reference](capabilities.md) - Required capabilities
- [Commands Reference](commands.md) - Custom commands
- [Best Practices](../guides/best-practices.md) - Security guidelines
