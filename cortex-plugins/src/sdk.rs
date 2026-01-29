//! Plugin SDK for developing Cortex plugins.
//!
//! This module provides utilities and documentation for plugin developers.
//!
//! # Creating a Plugin
//!
//! ## 1. Create a plugin manifest (`plugin.toml`)
//!
//! ```toml
//! [plugin]
//! id = "my-awesome-plugin"
//! name = "My Awesome Plugin"
//! version = "1.0.0"
//! description = "An awesome plugin that does awesome things"
//! authors = ["Your Name <your@email.com>"]
//!
//! # Capabilities your plugin needs
//! capabilities = ["commands", "hooks"]
//!
//! # Permissions your plugin requires
//! permissions = [
//!     { read_file = { paths = ["**/*.rs"] } },
//! ]
//!
//! # Commands provided by your plugin
//! [[commands]]
//! name = "awesome"
//! aliases = ["aw"]
//! description = "Do something awesome"
//! usage = "/awesome [arg]"
//!
//! [[commands.args]]
//! name = "arg"
//! description = "An optional argument"
//! required = false
//!
//! # Hooks your plugin registers
//! [[hooks]]
//! hook_type = "tool_execute_before"
//! priority = 50
//!
//! # Plugin configuration schema
//! [config]
//! api_key = { description = "API key for the service", type = "string", required = true }
//! max_items = { description = "Maximum items to process", type = "number", default = 10 }
//!
//! # WASM settings
//! [wasm]
//! memory_pages = 128
//! timeout_ms = 5000
//! ```
//!
//! ## 2. Write your plugin in Rust (compiles to WASM)
//!
//! ```rust,ignore
//! use cortex_plugin_sdk::*;
//!
//! // Plugin initialization
//! #[no_mangle]
//! pub extern "C" fn init() -> i32 {
//!     log_info("Plugin initialized!");
//!     0 // Return 0 for success
//! }
//!
//! // Plugin shutdown
//! #[no_mangle]
//! pub extern "C" fn shutdown() -> i32 {
//!     log_info("Plugin shutting down");
//!     0
//! }
//!
//! // Command handler
//! #[no_mangle]
//! pub extern "C" fn cmd_awesome() -> i32 {
//!     log_info("Awesome command executed!");
//!     0
//! }
//! ```
//!
//! ## 3. Build your plugin
//!
//! ```bash
//! # Add wasm32 target
//! rustup target add wasm32-wasi
//!
//! # Build
//! cargo build --target wasm32-wasi --release
//!
//! # Copy to plugin directory
//! cp target/wasm32-wasi/release/my_plugin.wasm ~/.cortex/plugins/my-awesome-plugin/plugin.wasm
//! ```
//!
//! ## 4. Install your plugin
//!
//! ```text
//! ~/.cortex/plugins/my-awesome-plugin/
//! ├── plugin.toml
//! └── plugin.wasm
//! ```

/// Example plugin manifest template.
pub const MANIFEST_TEMPLATE: &str = r#"[plugin]
id = "{{plugin_id}}"
name = "{{plugin_name}}"
version = "0.1.0"
description = "{{description}}"
authors = ["{{author}}"]

# Capabilities your plugin needs
# Available: commands, hooks, events, tools, formatters, themes, config, filesystem, shell, network
capabilities = ["commands"]

# Permissions your plugin requires (optional)
# permissions = [
#     { read_file = { paths = ["**/*"] } },
#     { execute = { commands = ["ls", "cat"] } },
#     { network = { domains = ["api.example.com"] } },
# ]

# Commands provided by your plugin
[[commands]]
name = "{{command_name}}"
description = "{{command_description}}"
usage = "/{{command_name}} [args]"

# Command arguments (optional)
# [[commands.args]]
# name = "arg"
# description = "An argument"
# required = false
# default = "default_value"

# Hooks your plugin registers (optional)
# [[hooks]]
# hook_type = "tool_execute_before"  # or: tool_execute_after, chat_message, permission_ask, etc.
# priority = 100                     # Lower runs first
# pattern = "*"                      # Tool pattern filter

# Plugin configuration schema (optional)
# [config]
# setting_name = { description = "Description", type = "string", default = "value" }

# WASM settings (optional)
[wasm]
memory_pages = 256    # 64KB per page, 256 = 16MB
timeout_ms = 30000    # 30 seconds
"#;

/// Example Rust code template for a plugin.
pub const RUST_TEMPLATE: &str = r#"//! {{plugin_name}} - A Cortex plugin
//!
//! Build with: cargo build --target wasm32-wasi --release

#![no_std]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

// ============================================================================
// Host function imports
// ============================================================================

#[link(wasm_import_module = "cortex")]
extern "C" {
    /// Log a message at the specified level.
    /// level: 0=trace, 1=debug, 2=info, 3=warn, 4=error
    fn log(level: i32, msg_ptr: i32, msg_len: i32);

    /// Get context JSON (returns length)
    fn get_context() -> i64;
}

// ============================================================================
// Logging helpers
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
// Plugin lifecycle
// ============================================================================

/// Called when the plugin is initialized.
#[no_mangle]
pub extern "C" fn init() -> i32 {
    log_info("{{plugin_name}} initialized");
    0 // Return 0 for success
}

/// Called when the plugin is shutting down.
#[no_mangle]
pub extern "C" fn shutdown() -> i32 {
    log_info("{{plugin_name}} shutting down");
    0
}

// ============================================================================
// Command handlers
// ============================================================================

/// Handler for the /{{command_name}} command.
#[no_mangle]
pub extern "C" fn cmd_{{command_name_snake}}() -> i32 {
    log_info("{{command_name}} command executed");
    0
}

// ============================================================================
// Hook handlers (if using hooks)
// ============================================================================

// /// Called before a tool is executed.
// #[no_mangle]
// pub extern "C" fn hook_tool_execute_before() -> i32 {
//     log_debug("Tool execute before hook triggered");
//     0 // 0 = continue, 1 = skip, 2 = abort
// }

// ============================================================================
// Panic handler (required for no_std)
// ============================================================================

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

// ============================================================================
// Global allocator (required for alloc)
// ============================================================================

#[global_allocator]
static ALLOC: wee_alloc::WeeAlloc = wee_alloc::WeeAlloc::INIT;
"#;

/// Cargo.toml template for a plugin.
pub const CARGO_TEMPLATE: &str = r#"[package]
name = "{{plugin_id}}"
version = "0.1.0"
edition = "2021"

# Build for WASM target: cargo build --target wasm32-wasi --release

[lib]
crate-type = ["cdylib"]

[dependencies]
wee_alloc = "0.4"

[profile.release]
opt-level = "s"
lto = true
"#;

/// Generate a plugin manifest from a template.
pub fn generate_manifest(
    plugin_id: &str,
    plugin_name: &str,
    description: &str,
    author: &str,
    command_name: &str,
    command_description: &str,
) -> String {
    MANIFEST_TEMPLATE
        .replace("{{plugin_id}}", plugin_id)
        .replace("{{plugin_name}}", plugin_name)
        .replace("{{description}}", description)
        .replace("{{author}}", author)
        .replace("{{command_name}}", command_name)
        .replace("{{command_description}}", command_description)
}

/// Generate plugin Rust code from a template.
pub fn generate_rust_code(plugin_name: &str, command_name: &str) -> String {
    let command_name_snake = command_name.replace('-', "_");

    RUST_TEMPLATE
        .replace("{{plugin_name}}", plugin_name)
        .replace("{{command_name}}", command_name)
        .replace("{{command_name_snake}}", &command_name_snake)
}

/// Generate Cargo.toml from a template.
pub fn generate_cargo_toml(plugin_id: &str) -> String {
    CARGO_TEMPLATE.replace("{{plugin_id}}", plugin_id)
}

/// Plugin development commands and utilities.
pub struct PluginDev;

impl PluginDev {
    /// Scaffold a new plugin project.
    pub fn scaffold(
        output_dir: &std::path::Path,
        plugin_id: &str,
        plugin_name: &str,
        description: &str,
        author: &str,
    ) -> std::io::Result<()> {
        use std::fs;

        // Create directory structure
        let plugin_dir = output_dir.join(plugin_id);
        let src_dir = plugin_dir.join("src");

        fs::create_dir_all(&src_dir)?;

        // Generate files
        let manifest = generate_manifest(
            plugin_id,
            plugin_name,
            description,
            author,
            "example",
            "An example command",
        );

        let rust_code = generate_rust_code(plugin_name, "example");
        let cargo_toml = generate_cargo_toml(plugin_id);

        // Write files
        fs::write(plugin_dir.join("plugin.toml"), manifest)?;
        fs::write(src_dir.join("lib.rs"), rust_code)?;
        fs::write(plugin_dir.join("Cargo.toml"), cargo_toml)?;

        // Write README
        let readme = format!(
            "# {}\n\n{}\n\n## Building\n\n```bash\ncargo build --target wasm32-wasi --release\n```\n\n## Installing\n\nCopy the compiled WASM and manifest to your Cortex plugins directory:\n\n```bash\nmkdir -p ~/.cortex/plugins/{}\ncp target/wasm32-wasi/release/{}.wasm ~/.cortex/plugins/{}/plugin.wasm\ncp plugin.toml ~/.cortex/plugins/{}/\n```\n",
            plugin_name,
            description,
            plugin_id,
            plugin_id.replace('-', "_"),
            plugin_id,
            plugin_id,
        );
        fs::write(plugin_dir.join("README.md"), readme)?;

        // Write .gitignore
        fs::write(plugin_dir.join(".gitignore"), "target/\n")?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_manifest() {
        let manifest = generate_manifest(
            "test-plugin",
            "Test Plugin",
            "A test plugin",
            "Test Author",
            "test",
            "A test command",
        );

        assert!(manifest.contains("test-plugin"));
        assert!(manifest.contains("Test Plugin"));
        assert!(manifest.contains("A test plugin"));
    }

    #[test]
    fn test_generate_rust_code() {
        let code = generate_rust_code("Test Plugin", "my-command");

        assert!(code.contains("Test Plugin"));
        assert!(code.contains("my-command"));
        assert!(code.contains("cmd_my_command"));
    }

    #[test]
    fn test_generate_cargo_toml() {
        let cargo = generate_cargo_toml("my-plugin");

        assert!(cargo.contains("my-plugin"));
        assert!(cargo.contains("wasm32-wasi"));
    }
}
