//! Built-in commands for Cortex CLI.
//!
//! This module provides built-in slash commands that are always available
//! regardless of custom command configuration.
//!
//! # Available Commands
//!
//! - `/init` - Initialize a project with AGENTS.md
//! - `cleanup` - Clean up old temporary files
//!
//! # Usage
//!
//! ```rust,ignore
//! use cortex_commands::builtin::{InitCommand, InitResult};
//! use std::path::Path;
//!
//! let cmd = InitCommand::new();
//! match cmd.execute(Path::new(".")) {
//!     Ok(InitResult::Created(path)) => println!("Created {}", path.display()),
//!     Ok(InitResult::AlreadyExists(path)) => println!("Already exists at {}", path.display()),
//!     Ok(InitResult::Updated(path)) => println!("Updated {}", path.display()),
//!     Err(e) => eprintln!("Error: {}", e),
//! }
//! ```

mod cleanup;
mod init;
mod templates;

pub use cleanup::{
    CleanupCommand, CleanupError, CleanupOptions, CleanupResult, DEFAULT_MAX_AGE_DAYS,
};
pub use init::{
    InitCommand, InitError, InitOptions, InitResult, KeyFile, ProjectInfo, ProjectType,
};
pub use templates::{
    AGENTS_MD_MINIMAL_TEMPLATE, AGENTS_MD_TEMPLATE, GO_PROJECT_DEFAULTS, NODE_PROJECT_DEFAULTS,
    PYTHON_PROJECT_DEFAULTS, ProjectDefaults, RUST_PROJECT_DEFAULTS,
};

/// Trait for built-in commands.
pub trait BuiltinCommand {
    /// The command name (without leading slash).
    const NAME: &'static str;

    /// Human-readable description.
    const DESCRIPTION: &'static str;

    /// Usage example.
    const USAGE: &'static str;
}

impl BuiltinCommand for InitCommand {
    const NAME: &'static str = "init";
    const DESCRIPTION: &'static str = "Initialize AGENTS.md in the current directory";
    const USAGE: &'static str = "/init [--force]";
}

impl BuiltinCommand for CleanupCommand {
    const NAME: &'static str = "cleanup";
    const DESCRIPTION: &'static str = "Clean up old temporary files from the Cortex temp directory";
    const USAGE: &'static str = "cortex cleanup [--older-than DAYS] [--dry-run] [--verbose]";
}

/// Registry of all built-in commands.
#[derive(Debug, Default)]
pub struct BuiltinRegistry {
    /// Init command handler.
    pub init: InitCommand,
    /// Cleanup command handler.
    pub cleanup: CleanupCommand,
}

impl BuiltinRegistry {
    /// Create a new builtin registry with default handlers.
    pub fn new() -> Self {
        Self::default()
    }

    /// Get the names of all built-in commands.
    pub fn command_names() -> &'static [&'static str] {
        &["init", "cleanup"]
    }

    /// Check if a command name is a built-in command.
    pub fn is_builtin(name: &str) -> bool {
        matches!(name.to_lowercase().as_str(), "init" | "cleanup")
    }

    /// Get information about all built-in commands.
    pub fn command_info() -> Vec<BuiltinCommandInfo> {
        vec![
            BuiltinCommandInfo {
                name: InitCommand::NAME,
                description: InitCommand::DESCRIPTION,
                usage: InitCommand::USAGE,
            },
            BuiltinCommandInfo {
                name: CleanupCommand::NAME,
                description: CleanupCommand::DESCRIPTION,
                usage: CleanupCommand::USAGE,
            },
        ]
    }
}

/// Information about a built-in command.
#[derive(Debug, Clone)]
pub struct BuiltinCommandInfo {
    /// Command name.
    pub name: &'static str,
    /// Description.
    pub description: &'static str,
    /// Usage example.
    pub usage: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_builtin() {
        assert!(BuiltinRegistry::is_builtin("init"));
        assert!(BuiltinRegistry::is_builtin("INIT"));
        assert!(BuiltinRegistry::is_builtin("Init"));
        assert!(BuiltinRegistry::is_builtin("cleanup"));
        assert!(BuiltinRegistry::is_builtin("CLEANUP"));
        assert!(BuiltinRegistry::is_builtin("Cleanup"));
        assert!(!BuiltinRegistry::is_builtin("unknown"));
    }

    #[test]
    fn test_command_names() {
        let names = BuiltinRegistry::command_names();
        assert!(names.contains(&"init"));
        assert!(names.contains(&"cleanup"));
    }

    #[test]
    fn test_command_info() {
        let info = BuiltinRegistry::command_info();
        assert!(!info.is_empty());
        assert!(info.iter().any(|i| i.name == "init"));
        assert!(info.iter().any(|i| i.name == "cleanup"));
    }

    #[test]
    fn test_init_command_trait() {
        assert_eq!(InitCommand::NAME, "init");
        assert!(!InitCommand::DESCRIPTION.is_empty());
        assert!(InitCommand::USAGE.contains("/init"));
    }

    #[test]
    fn test_cleanup_command_trait() {
        assert_eq!(CleanupCommand::NAME, "cleanup");
        assert!(!CleanupCommand::DESCRIPTION.is_empty());
        assert!(CleanupCommand::USAGE.contains("cleanup"));
    }
}
