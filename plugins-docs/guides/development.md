# Plugin Development Guide

This guide covers building Cortex CLI plugins using Rust and WebAssembly.

## Prerequisites

### Required Tools

1. **Rust Toolchain**
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

2. **WASM Target**
   ```bash
   rustup target add wasm32-wasi
   ```

### Optional Tools

- **wasm-opt** - Optimize WASM size
- **wasm-tools** - Inspect WASM modules

---

## Project Setup

### Create Project Directory

```bash
mkdir my-plugin
cd my-plugin
```

### Create Cargo.toml

```toml
[package]
name = "my-plugin"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
wee_alloc = "0.4"

[profile.release]
opt-level = "s"      # Optimize for size
lto = true           # Link-time optimization
codegen-units = 1    # Better optimization
panic = "abort"      # Smaller binary
```

### Create src/lib.rs

```rust
//! My Plugin - A Cortex CLI plugin

#![no_std]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

// ============================================================================
// Host Function Imports
// ============================================================================

#[link(wasm_import_module = "cortex")]
extern "C" {
    /// Log a message at the specified level.
    /// Level: 0=trace, 1=debug, 2=info, 3=warn, 4=error
    fn log(level: i32, msg_ptr: i32, msg_len: i32);

    /// Get context as JSON (returns length, data in shared memory)
    fn get_context() -> i64;
}

// ============================================================================
// Logging Helpers
// ============================================================================

fn log_message(level: i32, msg: &str) {
    unsafe {
        log(level, msg.as_ptr() as i32, msg.len() as i32);
    }
}

fn log_trace(msg: &str) { log_message(0, msg); }
fn log_debug(msg: &str) { log_message(1, msg); }
fn log_info(msg: &str) { log_message(2, msg); }
fn log_warn(msg: &str) { log_message(3, msg); }
fn log_error(msg: &str) { log_message(4, msg); }

// ============================================================================
// Plugin Lifecycle
// ============================================================================

/// Called when the plugin is loaded and initialized.
#[no_mangle]
pub extern "C" fn init() -> i32 {
    log_info("My Plugin initialized");
    0 // Return 0 for success
}

/// Called when the plugin is being unloaded.
#[no_mangle]
pub extern "C" fn shutdown() -> i32 {
    log_info("My Plugin shutting down");
    0
}

// ============================================================================
// Command Handlers
// ============================================================================

/// Handler for /hello command
#[no_mangle]
pub extern "C" fn cmd_hello() -> i32 {
    log_info("Hello from my plugin!");
    0
}

/// Handler for /greet command
#[no_mangle]
pub extern "C" fn cmd_greet() -> i32 {
    log_info("Greetings!");
    0
}

// ============================================================================
// Hook Handlers (optional)
// ============================================================================

/// Called before tool execution
/// Return: 0 = continue, 1 = skip, 2 = abort
#[no_mangle]
pub extern "C" fn hook_tool_execute_before() -> i32 {
    log_debug("Tool execution intercepted");
    0 // Continue
}

// ============================================================================
// Required no_std Setup
// ============================================================================

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[global_allocator]
static ALLOC: wee_alloc::WeeAlloc = wee_alloc::WeeAlloc::INIT;
```

### Create plugin.toml

```toml
[plugin]
id = "my-plugin"
name = "My Plugin"
version = "0.1.0"
description = "A sample Cortex CLI plugin"
authors = ["Your Name <your@email.com>"]
license = "MIT"

capabilities = ["commands", "hooks"]

[[commands]]
name = "hello"
aliases = ["hi"]
description = "Say hello"
usage = "/hello"

[[commands]]
name = "greet"
description = "Greet the user"
usage = "/greet [name]"

[[hooks]]
hook_type = "tool_execute_before"
priority = 100

[wasm]
memory_pages = 256
timeout_ms = 30000
```

---

## Building

### Debug Build

```bash
cargo build --target wasm32-wasi
```

Output: `target/wasm32-wasi/debug/my_plugin.wasm`

### Release Build

```bash
cargo build --target wasm32-wasi --release
```

Output: `target/wasm32-wasi/release/my_plugin.wasm`

### Optimize Size (Optional)

```bash
# Install wasm-opt
cargo install wasm-opt

# Optimize
wasm-opt -Os target/wasm32-wasi/release/my_plugin.wasm -o plugin.wasm
```

---

## Installing

### Copy to Plugins Directory

```bash
mkdir -p ~/.cortex/plugins/my-plugin
cp plugin.toml ~/.cortex/plugins/my-plugin/
cp target/wasm32-wasi/release/my_plugin.wasm ~/.cortex/plugins/my-plugin/plugin.wasm
```

### Using the CLI

```bash
cortex plugin install ./my-plugin
```

---

## Development Workflow

### 1. Edit-Build-Test Cycle

```bash
# 1. Edit source
vim src/lib.rs

# 2. Build
cargo build --target wasm32-wasi --release

# 3. Copy
cp target/wasm32-wasi/release/my_plugin.wasm ~/.cortex/plugins/my-plugin/plugin.wasm

# 4. Test (restart cortex or enable hot_reload)
cortex
> /hello
```

### 2. Using Hot Reload

Enable in configuration:

```toml
[plugins]
hot_reload = true
```

Now changes are detected automatically.

### 3. Development Script

Create `dev.sh`:

```bash
#!/bin/bash
set -e

cargo build --target wasm32-wasi --release
cp target/wasm32-wasi/release/my_plugin.wasm ~/.cortex/plugins/my-plugin/plugin.wasm
echo "Plugin updated"
```

---

## Testing

### Unit Tests

```rust
// In src/lib.rs
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_something() {
        // Test logic
        assert!(true);
    }
}
```

Run tests:

```bash
cargo test
```

### Integration Testing

```bash
# Start cortex and test commands manually
cortex
> /hello
> /greet World
```

---

## Advanced Topics

### Using alloc

For heap allocations without std:

```rust
#![no_std]
extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use alloc::format;

fn example() {
    let s = String::from("Hello");
    let v: Vec<i32> = vec![1, 2, 3];
    let formatted = format!("Value: {}", 42);
}
```

### Handling Arguments

Arguments are passed via shared memory:

```rust
#[no_mangle]
pub extern "C" fn cmd_process(arg_ptr: i32, arg_len: i32) -> i32 {
    // Read argument from memory
    let arg = unsafe {
        let slice = core::slice::from_raw_parts(arg_ptr as *const u8, arg_len as usize);
        core::str::from_utf8_unchecked(slice)
    };
    
    log_info(&format!("Processing: {}", arg));
    0
}
```

### Error Handling

```rust
#[no_mangle]
pub extern "C" fn cmd_risky() -> i32 {
    if let Err(e) = do_something() {
        log_error(&format!("Error: {:?}", e));
        return 1; // Non-zero = error
    }
    0
}

fn do_something() -> Result<(), &'static str> {
    // ...
    Ok(())
}
```

### Return Values

| Return Value | Meaning |
|--------------|---------|
| 0 | Success |
| 1 | General error |
| 2 | Permission denied |
| 3 | Not found |
| Other | Custom error |

---

## Project Structure

Recommended layout:

```
my-plugin/
├── Cargo.toml
├── Cargo.lock
├── plugin.toml
├── README.md
├── LICENSE
├── src/
│   ├── lib.rs          # Main entry point
│   ├── commands.rs     # Command handlers
│   ├── hooks.rs        # Hook handlers
│   └── utils.rs        # Utilities
├── tests/
│   └── integration.rs
└── .gitignore
```

### Modular Code

```rust
// src/lib.rs
#![no_std]
extern crate alloc;

mod commands;
mod hooks;

#[no_mangle]
pub extern "C" fn init() -> i32 { 0 }

#[no_mangle]
pub extern "C" fn shutdown() -> i32 { 0 }

// Re-export command handlers
pub use commands::*;
pub use hooks::*;
```

```rust
// src/commands.rs
use crate::log_info;

#[no_mangle]
pub extern "C" fn cmd_hello() -> i32 {
    log_info("Hello!");
    0
}
```

---

## Debugging

### Logging

Use log levels appropriately:

```rust
log_trace("Detailed debug info");
log_debug("Debug information");
log_info("General information");
log_warn("Warning message");
log_error("Error occurred");
```

### Inspecting WASM

```bash
# List exports
wasm-tools print plugin.wasm | grep export

# Full dump
wasm-tools print plugin.wasm
```

### Common Issues

| Issue | Solution |
|-------|----------|
| "Function not found" | Check function is `#[no_mangle] pub extern "C"` |
| "Module too large" | Enable LTO and size optimization |
| "Out of memory" | Increase `memory_pages` in manifest |
| "Timeout" | Increase `timeout_ms` or optimize code |

---

## Publishing

### Prepare for Distribution

1. Update version in `plugin.toml` and `Cargo.toml`
2. Build release: `cargo build --target wasm32-wasi --release`
3. Optimize: `wasm-opt -Os ...`
4. Create distribution package

### Distribution Package

```
my-plugin-v1.0.0/
├── plugin.toml
├── plugin.wasm
├── README.md
└── LICENSE
```

## Next Steps

- [Best Practices](best-practices.md) - Security and performance
- [Hooks Reference](../reference/hooks.md) - Available hooks
- [API Reference](../reference/api.md) - Host functions
