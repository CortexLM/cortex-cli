//! Custom command system for Cortex CLI.
//!
//! This crate provides a system for loading and executing custom slash commands
//! defined in markdown files with YAML frontmatter, as well as built-in commands.
//!
//! # Command File Format
//!
//! Commands are defined in `.md` files with YAML frontmatter:
//!
//! ```markdown
//! ---
//! description: "Description of the command"
//! agent: "build"  # optional: specific agent
//! model: "gpt-4o" # optional: specific model
//! subtask: false  # optional: execute as subtask
//! ---
//!
//! Your command template here.
//! $ARGUMENTS will be replaced with all arguments.
//! $1 will be replaced with the first argument.
//! $2 will be replaced with the second argument.
//! ```
//!
//! # Search Paths
//!
//! Commands are loaded from:
//! 1. `.cortex/command/` (project-local)
//! 2. `~/.config/cortex/command/` (global)
//!
//! # Built-in Commands
//!
//! The following built-in commands are always available:
//!
//! - `/init` - Initialize a project with AGENTS.md
//!
//! ```rust,ignore
//! use cortex_commands::builtin::{InitCommand, InitResult};
//! use std::path::Path;
//!
//! let cmd = InitCommand::new();
//! let result = cmd.execute(Path::new("."))?;
//! println!("{}", result.message());
//! ```

pub mod builtin;
mod command;
mod executor;
mod loader;
mod registry;

pub use command::{Command, CommandConfig, CommandError, hints, substitute_placeholders};
pub use executor::{ExecutionContext, ExecutionResult, Executor, format_command, parse_invocation};
pub use loader::{CommandLoader, LoaderError};
pub use registry::CommandRegistry;

/// Synchronous loader utilities.
pub mod sync {
    pub use crate::loader::sync::*;
}

/// Re-export common types for convenience.
pub mod prelude {
    pub use crate::builtin::{
        InitCommand, InitError, InitOptions, InitResult, ProjectInfo, ProjectType,
    };
    pub use crate::{
        Command, CommandConfig, CommandError, CommandLoader, CommandRegistry, ExecutionContext,
        ExecutionResult, Executor, LoaderError,
    };
}
