# Example Plugins

This directory contains example plugin implementations demonstrating various features.

## Quick Examples

### Minimal Command Plugin

A simple plugin with one command.

**plugin.toml:**

```toml
[plugin]
id = "hello-world"
name = "Hello World"
version = "1.0.0"
description = "A minimal hello world plugin"

capabilities = ["commands"]

[[commands]]
name = "hello"
description = "Say hello"
usage = "/hello [name]"
```

**src/lib.rs:**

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
pub extern "C" fn init() -> i32 { 0 }

#[no_mangle]
pub extern "C" fn shutdown() -> i32 { 0 }

#[no_mangle]
pub extern "C" fn cmd_hello() -> i32 {
    log_info("Hello, World!");
    0
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }

#[global_allocator]
static ALLOC: wee_alloc::WeeAlloc = wee_alloc::WeeAlloc::INIT;
```

---

### File Counter Plugin

Count files in a directory.

**plugin.toml:**

```toml
[plugin]
id = "file-counter"
name = "File Counter"
version = "1.0.0"
description = "Count files in directories"

capabilities = ["commands", "filesystem"]

permissions = [
    { read_file = { paths = ["**/*"] } }
]

[[commands]]
name = "count-files"
aliases = ["cf"]
description = "Count files in current directory"
usage = "/count-files [path]"
category = "utilities"
```

---

### Code Formatter Hook

Auto-format code after file edits.

**plugin.toml:**

```toml
[plugin]
id = "auto-formatter"
name = "Auto Formatter"
version = "1.0.0"
description = "Auto-format code after edits"

capabilities = ["hooks", "shell"]

permissions = [
    { execute = { commands = ["rustfmt", "prettier", "black"] } }
]

[[hooks]]
hook_type = "file_operation_after"
priority = 100
pattern = "*.rs"
```

---

### Session Logger

Log session events for analysis.

**plugin.toml:**

```toml
[plugin]
id = "session-logger"
name = "Session Logger"
version = "1.0.0"
description = "Log session events"

capabilities = ["events", "filesystem"]

permissions = [
    { write_file = { paths = ["~/.cortex/logs/**/*"] } }
]
```

---

### API Integration

Integrate with external APIs.

**plugin.toml:**

```toml
[plugin]
id = "github-integration"
name = "GitHub Integration"
version = "1.0.0"
description = "Integrate with GitHub API"

capabilities = ["commands", "network", "config"]

permissions = [
    { network = { domains = ["api.github.com"] } }
]

[[commands]]
name = "gh-issues"
description = "List GitHub issues"
usage = "/gh-issues [repo]"

[[commands]]
name = "gh-prs"
description = "List pull requests"
usage = "/gh-prs [repo]"

[config]
github_token = { description = "GitHub personal access token", type = "string", required = true }
```

---

### Context Provider

Inject context into AI prompts.

**plugin.toml:**

```toml
[plugin]
id = "context-provider"
name = "Context Provider"
version = "1.0.0"
description = "Provide additional context to AI"

capabilities = ["hooks", "filesystem"]

permissions = [
    { read_file = { paths = ["**/*.md", "**/README*"] } }
]

[[hooks]]
hook_type = "prompt_inject"
priority = 50
```

---

### Tool Monitor

Monitor and log tool executions.

**plugin.toml:**

```toml
[plugin]
id = "tool-monitor"
name = "Tool Monitor"
version = "1.0.0"
description = "Monitor tool executions"

capabilities = ["hooks"]

[[hooks]]
hook_type = "tool_execute_before"
priority = 1  # Run first

[[hooks]]
hook_type = "tool_execute_after"
priority = 255  # Run last
```

---

### Permission Guard

Enforce custom permission policies.

**plugin.toml:**

```toml
[plugin]
id = "permission-guard"
name = "Permission Guard"
version = "1.0.0"
description = "Enforce permission policies"

capabilities = ["hooks"]

[[hooks]]
hook_type = "permission_ask"
priority = 0  # Highest priority

[config]
auto_deny_patterns = { description = "Patterns to auto-deny", type = "array", default = [] }
auto_allow_patterns = { description = "Patterns to auto-allow", type = "array", default = [] }
```

---

### UI Customization

Customize UI appearance.

**plugin.toml:**

```toml
[plugin]
id = "ui-customizer"
name = "UI Customizer"
version = "1.0.0"
description = "Customize UI appearance"

capabilities = ["hooks", "themes"]

[[hooks]]
hook_type = "ui_render"
priority = 100
```

---

## Full Project Examples

### Complete Plugin Template

For a complete, working plugin template with all files:

```
my-complete-plugin/
├── Cargo.toml
├── Cargo.lock
├── plugin.toml
├── README.md
├── LICENSE
├── src/
│   ├── lib.rs
│   ├── commands.rs
│   └── hooks.rs
├── tests/
│   └── integration.rs
└── .gitignore
```

**Cargo.toml:**

```toml
[package]
name = "my-complete-plugin"
version = "1.0.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
wee_alloc = "0.4"

[profile.release]
opt-level = "s"
lto = true
codegen-units = 1
panic = "abort"
```

**.gitignore:**

```gitignore
target/
Cargo.lock
*.wasm
```

---

## Building Examples

```bash
# Clone or create example
cd my-plugin

# Build
cargo build --target wasm32-wasi --release

# Install
mkdir -p ~/.cortex/plugins/my-plugin
cp plugin.toml ~/.cortex/plugins/my-plugin/
cp target/wasm32-wasi/release/my_plugin.wasm ~/.cortex/plugins/my-plugin/plugin.wasm

# Test
cortex plugin list
cortex
> /hello
```

## Next Steps

- [Quick Start](../getting-started/quick-start.md) - Create your first plugin
- [Development Guide](../guides/development.md) - Full development workflow
- [API Reference](../reference/api.md) - Available functions
