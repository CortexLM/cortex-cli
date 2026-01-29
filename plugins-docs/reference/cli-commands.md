# CLI Commands Reference

Manage plugins using the `cortex plugin` command.

## Overview

```bash
cortex plugin <subcommand> [options]
```

## Subcommands

### list

List installed plugins.

```bash
cortex plugin list [options]
cortex plugin ls [options]
```

**Options:**

| Option | Description |
|--------|-------------|
| `--json` | Output as JSON |
| `--enabled` | Show only enabled plugins |
| `--disabled` | Show only disabled plugins |

**Examples:**

```bash
# List all plugins
cortex plugin list

# Output:
# Installed Plugins:
# ------------------------------------------------------------
#   my-plugin v1.0.0 [enabled]
#     A custom plugin
#   other-plugin v2.1.0 [disabled]
#     Another plugin
#
# Total: 2 plugin(s)

# JSON output
cortex plugin list --json

# Only enabled
cortex plugin list --enabled

# Only disabled
cortex plugin list --disabled
```

---

### install

Install a plugin.

```bash
cortex plugin install <name|path> [options]
cortex plugin add <name|path> [options]
```

**Arguments:**

| Argument | Description |
|----------|-------------|
| `name|path` | Plugin name or path to local directory |

**Options:**

| Option | Description |
|--------|-------------|
| `-v, --version` | Plugin version (default: latest) |
| `-f, --force` | Force reinstall if already installed |

**Examples:**

```bash
# Install from local directory
cortex plugin install /path/to/my-plugin

# Install with specific version
cortex plugin install my-plugin -v 1.2.0

# Force reinstall
cortex plugin install my-plugin --force
```

**From Local Directory:**

```bash
# The directory must contain plugin.toml
cortex plugin install ./my-plugin-dev

# This copies the plugin to ~/.cortex/plugins/
```

---

### remove

Remove a plugin.

```bash
cortex plugin remove <name> [options]
cortex plugin rm <name> [options]
cortex plugin uninstall <name> [options]
```

**Arguments:**

| Argument | Description |
|----------|-------------|
| `name` | Plugin name to remove |

**Options:**

| Option | Description |
|--------|-------------|
| `-y, --yes` | Skip confirmation prompt |

**Examples:**

```bash
# Remove with confirmation
cortex plugin remove my-plugin

# Are you sure you want to remove plugin 'my-plugin'? (y/N)
# y
# Plugin 'my-plugin' removed successfully.

# Skip confirmation
cortex plugin remove my-plugin --yes
```

---

### enable

Enable a disabled plugin.

```bash
cortex plugin enable <name>
```

**Arguments:**

| Argument | Description |
|----------|-------------|
| `name` | Plugin name to enable |

**Examples:**

```bash
cortex plugin enable my-plugin
# Plugin 'my-plugin' enabled.
```

---

### disable

Disable a plugin without removing it.

```bash
cortex plugin disable <name>
```

**Arguments:**

| Argument | Description |
|----------|-------------|
| `name` | Plugin name to disable |

**Examples:**

```bash
cortex plugin disable my-plugin
# Plugin 'my-plugin' disabled.
```

**Note:** Disabled plugins remain installed but don't load.

---

### show

Show plugin details.

```bash
cortex plugin show <name> [options]
cortex plugin info <name> [options]
```

**Arguments:**

| Argument | Description |
|----------|-------------|
| `name` | Plugin name to show |

**Options:**

| Option | Description |
|--------|-------------|
| `--json` | Output as JSON |

**Examples:**

```bash
cortex plugin show my-plugin

# Plugin: my-plugin
# ----------------------------------------
#   Version:     1.0.0
#   Description: A custom plugin
#   Enabled:     true
#   Author:      Jane Developer
#   Path:        /home/user/.cortex/plugins/my-plugin

# JSON output
cortex plugin show my-plugin --json
```

---

## Common Workflows

### Installing a New Plugin

```bash
# 1. Download or create plugin
cd ~/projects
git clone https://github.com/user/my-plugin

# 2. Install
cortex plugin install ./my-plugin

# 3. Verify
cortex plugin list
cortex plugin show my-plugin
```

### Updating a Plugin

```bash
# 1. Update source
cd ~/projects/my-plugin
git pull

# 2. Reinstall
cortex plugin install ./my-plugin --force
```

### Troubleshooting a Plugin

```bash
# Check plugin status
cortex plugin show problematic-plugin

# Temporarily disable
cortex plugin disable problematic-plugin

# Test without plugin
cortex

# Re-enable if needed
cortex plugin enable problematic-plugin
```

### Development Workflow

```bash
# 1. Create plugin directory
mkdir -p ~/.cortex/plugins/my-dev-plugin
cd ~/.cortex/plugins/my-dev-plugin

# 2. Create manifest
cat > plugin.toml << 'EOF'
[plugin]
id = "my-dev-plugin"
name = "My Dev Plugin"
version = "0.1.0"
description = "Development plugin"

capabilities = ["commands"]

[[commands]]
name = "dev-test"
description = "Test command"
EOF

# 3. Verify it loads
cortex plugin list

# 4. Make changes and reload
# (if hot_reload is enabled, or restart cortex)
```

---

## Output Formats

### Default Output

Human-readable format:

```
Installed Plugins:
------------------------------------------------------------
  my-plugin v1.0.0 [enabled]
    A custom plugin that does things
  other-plugin v2.1.0 [disabled]
    Another useful plugin

Total: 2 plugin(s)
```

### JSON Output

Machine-readable format:

```json
[
  {
    "name": "my-plugin",
    "version": "1.0.0",
    "description": "A custom plugin that does things",
    "enabled": true,
    "path": "/home/user/.cortex/plugins/my-plugin"
  },
  {
    "name": "other-plugin",
    "version": "2.1.0",
    "description": "Another useful plugin",
    "enabled": false,
    "path": "/home/user/.cortex/plugins/other-plugin"
  }
]
```

---

## Error Messages

| Error | Cause | Solution |
|-------|-------|----------|
| "Plugin not installed" | Plugin doesn't exist | Check plugin name spelling |
| "Already installed" | Plugin exists | Use `--force` to reinstall |
| "Invalid manifest" | Bad plugin.toml | Check manifest syntax |
| "Permission denied" | File permission issue | Check directory permissions |

---

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | General error |
| 2 | Plugin not found |
| 3 | Invalid arguments |

## Next Steps

- [Quick Start](../getting-started/quick-start.md) - Create a plugin
- [Configuration](configuration.md) - Configure plugins
- [Troubleshooting](../guides/troubleshooting.md) - Fix issues
