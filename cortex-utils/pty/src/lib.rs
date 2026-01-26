//! PTY utilities for Cortex CLI.
//!
//! This module provides a cross-platform PTY (pseudo-terminal) abstraction
//! that works on both Unix (using standard PTY) and Windows (using ConPTY).

#[cfg(unix)]
mod pty;
#[cfg(windows)]
mod conpty;
mod process;

pub use process::{ProcessHandle, PtyConfig, SpawnResult};

/// Re-export common types
pub use std::io::{Error as IoError, Result as IoResult};
