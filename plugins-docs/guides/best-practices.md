# Plugin Best Practices

Guidelines for building secure, performant, and user-friendly plugins.

## Security

### 1. Minimal Permissions

Request only the permissions you need:

```toml
# ✅ Good: Specific paths
permissions = [
    { read_file = { paths = ["src/**/*.rs"] } }
]

# ❌ Bad: All files
permissions = [
    { read_file = { paths = ["**/*"] } }
]
```

### 2. Specific Commands

List exact shell commands:

```toml
# ✅ Good: Specific commands
permissions = [
    { execute = { commands = ["cargo", "rustfmt"] } }
]

# ❌ Bad: Would be dangerous if allowed
# { execute = { commands = ["*"] } }
```

### 3. Domain Allowlisting

Specify exact network domains:

```toml
# ✅ Good: Specific domain
permissions = [
    { network = { domains = ["api.github.com"] } }
]

# ❌ Bad: All domains
permissions = [
    { network = { domains = null } }
]
```

### 4. No Secrets in Code

Use configuration for sensitive data:

```rust
// ✅ Good: Read from config
let api_key = api.get_config("api_key").await?;

// ❌ Bad: Hardcoded secret
let api_key = "sk-abc123...";
```

### 5. Validate Inputs

Always validate external data:

```rust
fn process_path(path: &str) -> Result<(), &'static str> {
    // Check for path traversal
    if path.contains("..") {
        return Err("Invalid path");
    }
    
    // Check extension
    if !path.ends_with(".rs") {
        return Err("Only .rs files allowed");
    }
    
    Ok(())
}
```

### 6. Use Sandbox Mode

Always enable sandboxing in production:

```toml
[plugins]
sandbox_enabled = true  # Always recommended
```

---

## Performance

### 1. Efficient Memory Use

Set appropriate memory limits:

```toml
[wasm]
# Only request what you need
memory_pages = 128  # 8 MB for light plugins
memory_pages = 256  # 16 MB for typical plugins
memory_pages = 512  # 32 MB for heavy processing
```

### 2. Set Reasonable Timeouts

```toml
[wasm]
# Short operations
timeout_ms = 5000   # 5 seconds

# Network operations
timeout_ms = 30000  # 30 seconds

# Heavy processing
timeout_ms = 60000  # 60 seconds
```

### 3. Lazy Initialization

Initialize resources only when needed:

```rust
static mut CACHE: Option<Cache> = None;

fn get_cache() -> &'static Cache {
    unsafe {
        if CACHE.is_none() {
            CACHE = Some(Cache::new());
        }
        CACHE.as_ref().unwrap()
    }
}
```

### 4. Clean Up Resources

Always implement proper shutdown:

```rust
#[no_mangle]
pub extern "C" fn shutdown() -> i32 {
    // Clean up resources
    cleanup_cache();
    close_connections();
    log_info("Plugin shutdown complete");
    0
}
```

### 5. Avoid Blocking Operations

Use async operations where possible and handle timeouts:

```rust
// Set timeout for HTTP requests
let request = HttpRequest {
    url: url.to_string(),
    timeout_ms: 10000,  // 10 second timeout
    ..Default::default()
};
```

### 6. Optimize WASM Size

In Cargo.toml:

```toml
[profile.release]
opt-level = "s"      # Optimize for size
lto = true           # Link-time optimization
codegen-units = 1    # Better optimization
panic = "abort"      # Smaller binary
strip = true         # Strip symbols
```

---

## Compatibility

### 1. Specify Version Requirements

```toml
[plugin]
min_cortex_version = "0.5.0"
```

### 2. Declare Dependencies

```toml
[[dependencies]]
id = "required-plugin"
version = ">=1.0.0"

[[dependencies]]
id = "optional-feature"
version = "^2.0"
optional = true
```

### 3. Follow Semantic Versioning

- **Major** (1.0.0 → 2.0.0): Breaking changes
- **Minor** (1.0.0 → 1.1.0): New features, backward compatible
- **Patch** (1.0.0 → 1.0.1): Bug fixes

### 4. Maintain Backward Compatibility

In minor versions, don't:
- Remove commands
- Change command behavior
- Remove configuration options
- Change default values

### 5. Handle Missing Features Gracefully

```rust
fn use_optional_feature() {
    if let Some(value) = api.get_config("optional_setting").await {
        // Use the feature
    } else {
        // Fall back to default behavior
        log_debug("Optional feature not configured, using defaults");
    }
}
```

---

## User Experience

### 1. Clear Descriptions

```toml
# ✅ Good
description = "Format code files using the configured formatter (rustfmt, prettier, etc.)"

# ❌ Bad
description = "format"
```

### 2. Helpful Usage Patterns

```toml
# ✅ Good
usage = "/search <pattern> [--path PATH] [--ignore-case]"

# ❌ Bad
usage = "/search"
```

### 3. Intuitive Aliases

```toml
[[commands]]
name = "format"
aliases = ["fmt", "f"]

[[commands]]
name = "list-files"
aliases = ["ls", "lf"]
```

### 4. Logical Categories

Group related commands:

```toml
[[commands]]
name = "git-status"
category = "git"

[[commands]]
name = "git-commit"
category = "git"
```

### 5. Actionable Error Messages

```rust
// ✅ Good
log_error("File 'config.toml' not found. Create it with: cortex init");

// ❌ Bad
log_error("Error 404");
```

### 6. Provide Feedback

```rust
#[no_mangle]
pub extern "C" fn cmd_process() -> i32 {
    log_info("Starting processing...");
    
    // Do work
    let count = process_files();
    
    log_info(&format!("Processed {} files successfully", count));
    0
}
```

---

## Documentation

### 1. Include a README

Document:
- What the plugin does
- Installation instructions
- Configuration options
- Command reference
- Examples

### 2. Document Configuration

```toml
[config]
api_key = { 
    description = "API key for authentication. Get one at https://example.com/keys",
    type = "string",
    required = true
}

max_results = {
    description = "Maximum number of results to return (1-100)",
    type = "number",
    default = 10
}
```

### 3. Provide Examples

```toml
# Example usage in README:
# /search "function" --path src/
# /search "TODO" --ignore-case
```

---

## Error Handling

### 1. Return Proper Exit Codes

```rust
#[no_mangle]
pub extern "C" fn cmd_process() -> i32 {
    match do_work() {
        Ok(_) => 0,           // Success
        Err(NotFound) => 2,   // Not found
        Err(Permission) => 3, // Permission denied
        Err(_) => 1,          // General error
    }
}
```

### 2. Log Errors Appropriately

```rust
match operation() {
    Ok(result) => {
        log_info(&format!("Success: {}", result));
    }
    Err(e) => {
        log_error(&format!("Operation failed: {}", e));
        // Optionally log debug info
        log_debug(&format!("Error details: {:?}", e));
    }
}
```

### 3. Fail Gracefully

```rust
#[no_mangle]
pub extern "C" fn cmd_optional_feature() -> i32 {
    if !is_feature_available() {
        log_warn("Feature not available, skipping");
        return 0; // Still return success
    }
    
    run_feature()
}
```

---

## Testing

### 1. Unit Tests

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_path_validation() {
        assert!(validate_path("src/main.rs").is_ok());
        assert!(validate_path("../etc/passwd").is_err());
    }
}
```

### 2. Integration Tests

Test in a real Cortex environment:

```bash
# Test command execution
cortex
> /mycommand arg1 arg2

# Verify expected output
```

### 3. Test Edge Cases

- Empty inputs
- Very long inputs
- Invalid characters
- Missing files
- Network failures

---

## Checklist

Before releasing your plugin:

- [ ] Minimal permissions requested
- [ ] No hardcoded secrets
- [ ] Input validation implemented
- [ ] Proper error handling
- [ ] Shutdown cleanup implemented
- [ ] README documentation
- [ ] Version number set correctly
- [ ] Dependencies declared
- [ ] Tested on target platforms
- [ ] WASM size optimized

## Next Steps

- [Troubleshooting](troubleshooting.md) - Fix common issues
- [Development Guide](development.md) - Build plugins
- [API Reference](../reference/api.md) - Available functions
