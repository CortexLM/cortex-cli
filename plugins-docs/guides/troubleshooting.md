# Troubleshooting Guide

Common issues and solutions for Cortex CLI plugins.

## Plugin Not Loading

### Symptoms

- Plugin doesn't appear in `cortex plugin list`
- "No plugins installed" message

### Solutions

1. **Check manifest syntax**

   ```bash
   # Validate TOML syntax
   cat ~/.cortex/plugins/my-plugin/plugin.toml
   ```

   Common TOML errors:
   - Missing quotes around strings
   - Incorrect array syntax
   - Invalid characters

2. **Verify directory structure**

   ```
   ~/.cortex/plugins/my-plugin/
   ├── plugin.toml    # Required
   └── plugin.wasm    # Optional but needed for execution
   ```

3. **Check plugin is in search path**

   Default paths:
   - `~/.cortex/plugins/`
   - `~/.config/cortex/plugins/`
   - `./.cortex/plugins/`

4. **Check for disabled status**

   ```bash
   cortex plugin list --disabled
   ```

5. **View detailed errors**

   ```bash
   cortex plugin list --json
   ```

---

## Command Not Found

### Symptoms

- `/mycommand` shows "Unknown command"
- Command not in autocomplete

### Solutions

1. **Check command registration**

   Ensure command is in manifest:

   ```toml
   [[commands]]
   name = "mycommand"
   description = "My command"
   ```

2. **Check function naming**

   WASM function must be named correctly:

   | Command Name | Function Name |
   |--------------|---------------|
   | `mycommand` | `cmd_mycommand` |
   | `my-command` | `cmd_my_command` |
   | `do_thing` | `cmd_do_thing` |

   ```rust
   #[no_mangle]
   pub extern "C" fn cmd_mycommand() -> i32 {
       0
   }
   ```

3. **Verify WASM file exists**

   ```bash
   ls -la ~/.cortex/plugins/my-plugin/plugin.wasm
   ```

4. **Check capabilities**

   ```toml
   capabilities = ["commands"]  # Required for commands
   ```

5. **Rebuild WASM**

   ```bash
   cargo build --target wasm32-wasi --release
   cp target/wasm32-wasi/release/my_plugin.wasm ~/.cortex/plugins/my-plugin/plugin.wasm
   ```

---

## Permission Denied

### Symptoms

- "Access to path not allowed"
- "Command not allowed"
- "Domain not allowed"

### Solutions

1. **Check permissions in manifest**

   ```toml
   permissions = [
       { read_file = { paths = ["**/*.rs"] } },
       { execute = { commands = ["cargo"] } },
       { network = { domains = ["api.github.com"] } },
   ]
   ```

2. **Verify path patterns match**

   Pattern matching:
   - `*` matches anything except `/`
   - `**` matches anything including `/`
   - `?` matches single character

   ```toml
   # Match all .rs files in any subdirectory
   { read_file = { paths = ["**/*.rs"] } }
   
   # Match files in src/ only
   { read_file = { paths = ["src/*"] } }
   ```

3. **Check capability is declared**

   ```toml
   capabilities = ["filesystem"]  # For file access
   capabilities = ["shell"]       # For command execution
   capabilities = ["network"]     # For HTTP requests
   ```

---

## WASM Errors

### Memory Errors

**Symptom:** "Out of memory" or crashes

**Solutions:**

1. Increase memory limit:

   ```toml
   [wasm]
   memory_pages = 512  # 32 MB (default is 256 = 16 MB)
   ```

2. Optimize memory usage in code

3. Use smaller data structures

### Timeout Errors

**Symptom:** "Execution timeout"

**Solutions:**

1. Increase timeout:

   ```toml
   [wasm]
   timeout_ms = 60000  # 60 seconds
   ```

2. Optimize slow operations

3. Break large tasks into smaller chunks

### Compilation Errors

**Symptom:** "Failed to compile WASM module"

**Solutions:**

1. Check Rust code compiles:

   ```bash
   cargo build --target wasm32-wasi
   ```

2. Verify WASM file is valid:

   ```bash
   wasm-tools validate plugin.wasm
   ```

3. Rebuild from clean:

   ```bash
   cargo clean
   cargo build --target wasm32-wasi --release
   ```

---

## Build Errors

### Missing Target

**Error:** "error: target `wasm32-wasi` is not installed"

**Solution:**

```bash
rustup target add wasm32-wasi
```

### Missing wee_alloc

**Error:** "can't find crate for `wee_alloc`"

**Solution:**

Add to Cargo.toml:

```toml
[dependencies]
wee_alloc = "0.4"
```

### no_std Errors

**Error:** "can't find crate for `std`"

**Solution:**

Ensure your code is `no_std` compatible:

```rust
#![no_std]
extern crate alloc;

// Use alloc::string::String instead of std::string::String
use alloc::string::String;
```

### Function Signature Errors

**Error:** "Function not found or wrong signature"

**Solution:**

Functions must be:

```rust
#[no_mangle]
pub extern "C" fn function_name() -> i32 {
    0
}
```

---

## Common Error Messages

| Error | Cause | Solution |
|-------|-------|----------|
| "Plugin ID cannot be empty" | Empty `id` field | Set `id` in manifest |
| "Invalid semver version" | Bad version format | Use "X.Y.Z" format |
| "WASM file not found" | Missing plugin.wasm | Build and copy WASM |
| "Command not found" | Unregistered command | Add to `[[commands]]` |
| "Access denied" | Missing permission | Add to `permissions` |
| "Hook type unknown" | Invalid hook type | Check hook_type spelling |
| "Plugin already loaded" | Duplicate plugin ID | Change plugin ID |
| "Initialization failed" | init() returned non-zero | Debug init function |

---

## Debugging

### Enable Verbose Logging

In your plugin:

```rust
log_debug("Detailed information here");
log_trace("Very detailed trace info");
```

### Check Plugin State

```bash
cortex plugin show my-plugin --json
```

### Inspect WASM Exports

```bash
# List exported functions
wasm-tools print plugin.wasm | grep -E "^\s+\(export"
```

### Test in Isolation

Create a minimal test case:

```toml
# test-plugin/plugin.toml
[plugin]
id = "test"
name = "Test"
version = "0.1.0"
capabilities = ["commands"]

[[commands]]
name = "test"
description = "Test"
```

---

## Hot Reload Issues

### Changes Not Detected

**Solutions:**

1. Ensure hot reload is enabled:

   ```toml
   [plugins]
   hot_reload = true
   ```

2. Check file is saved

3. Verify file watcher is running

### Reload Causes Errors

**Solutions:**

1. Implement proper shutdown:

   ```rust
   #[no_mangle]
   pub extern "C" fn shutdown() -> i32 {
       // Clean up all resources
       0
   }
   ```

2. Disable hot reload for testing:

   ```toml
   [plugins]
   hot_reload = false
   ```

---

## Getting Help

1. **Check logs** - Look for error messages in Cortex output

2. **JSON output** - Use `--json` flag for detailed info:
   ```bash
   cortex plugin list --json
   cortex plugin show my-plugin --json
   ```

3. **Minimal reproduction** - Create smallest example that shows the issue

4. **File an issue** - Include:
   - Cortex version
   - Plugin manifest
   - Error messages
   - Steps to reproduce

## Next Steps

- [Best Practices](best-practices.md) - Prevent issues
- [Development Guide](development.md) - Build correctly
- [CLI Commands](../reference/cli-commands.md) - Debug commands
