# Quick Start Guide

Create your first Cortex CLI plugin in minutes.

## Prerequisites

- Cortex CLI installed
- For WASM plugins: Rust with `wasm32-wasi` target

## Step 1: Create Plugin Directory

```bash
mkdir -p ~/.cortex/plugins/my-plugin
cd ~/.cortex/plugins/my-plugin
```

## Step 2: Create Plugin Manifest

Create a `plugin.toml` file:

```toml
[plugin]
id = "my-plugin"
name = "My First Plugin"
version = "1.0.0"
description = "A simple hello world plugin"
authors = ["Your Name <your@email.com>"]

# Declare what your plugin can do
capabilities = ["commands"]

# Define your custom command
[[commands]]
name = "hello"
aliases = ["hi"]
description = "Say hello to someone"
usage = "/hello [name]"

[[commands.args]]
name = "name"
description = "Name to greet"
required = false
default = "World"
```

## Step 3: Create the WASM Module (Optional)

For simple plugins, you may not need a WASM module. But for full functionality:

### Install Rust WASM target

```bash
rustup target add wasm32-wasi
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
opt-level = "s"
lto = true
```

### Create src/lib.rs

```rust
#![no_std]
extern crate alloc;

#[link(wasm_import_module = "cortex")]
extern "C" {
    fn log(level: i32, msg_ptr: i32, msg_len: i32);
}

fn log_info(msg: &str) {
    unsafe { log(2, msg.as_ptr() as i32, msg.len() as i32); }
}

#[no_mangle]
pub extern "C" fn init() -> i32 {
    log_info("My Plugin initialized!");
    0
}

#[no_mangle]
pub extern "C" fn shutdown() -> i32 {
    log_info("My Plugin shutting down");
    0
}

#[no_mangle]
pub extern "C" fn cmd_hello() -> i32 {
    log_info("Hello command executed!");
    0
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }

#[global_allocator]
static ALLOC: wee_alloc::WeeAlloc = wee_alloc::WeeAlloc::INIT;
```

### Build

```bash
cargo build --target wasm32-wasi --release
cp target/wasm32-wasi/release/my_plugin.wasm plugin.wasm
```

## Step 4: Verify Installation

```bash
# List installed plugins
cortex plugin list

# You should see your plugin:
# Installed Plugins:
# ------------------------------------------------------------
#   my-plugin v1.0.0 [enabled]
#     A simple hello world plugin
```

## Step 5: Test Your Plugin

```bash
# Start Cortex
cortex

# Use your command
> /hello
Hello command executed!

> /hi John
Hello command executed!
```

## Next Steps

- [Plugin Structure](plugin-structure.md) - Understand the file layout
- [Commands Reference](../reference/commands.md) - Advanced command features
- [Hooks Reference](../reference/hooks.md) - Intercept operations
- [Development Guide](../guides/development.md) - Full development workflow

## Troubleshooting

### Plugin Not Showing

1. Check the manifest is valid TOML:
   ```bash
   cat ~/.cortex/plugins/my-plugin/plugin.toml
   ```

2. Verify the directory structure:
   ```
   ~/.cortex/plugins/my-plugin/
   ├── plugin.toml    # Required
   └── plugin.wasm    # Optional
   ```

3. Check for errors:
   ```bash
   cortex plugin list --json
   ```

### Command Not Found

- Ensure the command is in `[[commands]]` section
- The WASM function must be named `cmd_<command_name>`
- Hyphens in command names become underscores in function names

### Build Errors

- Ensure `wasm32-wasi` target is installed
- Check Cargo.toml has `crate-type = ["cdylib"]`
