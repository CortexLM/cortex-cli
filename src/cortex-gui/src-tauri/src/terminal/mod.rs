//! Terminal PTY module for Cortex Desktop
//!
//! Provides pseudo-terminal (PTY) support for running shell processes.
//! Uses portable-pty for cross-platform support.
//!
//! Performance optimizations:
//! - Uses parking_lot::Mutex for faster locking
//! - Buffered I/O with BufReader/BufWriter for reduced syscalls
//! - Batched output events (16ms intervals) to reduce IPC overhead
//! - Output throttling for fast-scrolling content
//!
//! # Module Structure
//!
//! - `types`: Data structures for terminal info, options, and events
//! - `constants`: Performance tuning constants
//! - `flow_control`: Backpressure management for terminal output
//! - `shell_integration`: Shell integration script injection
//! - `process`: Process management utilities
//! - `state`: Core terminal state and PTY management
//! - `commands`: Tauri IPC commands

pub mod commands;
mod constants;
mod flow_control;
mod process;
mod shell_integration;
mod state;
mod types;

// Re-export public types for external use
pub use types::{
    CreateTerminalOptions, PortProcess, TerminalInfo, TerminalOutput, TerminalStatus,
    UpdateTerminalOptions,
};

// Re-export state
pub use state::TerminalState;

// Re-export all Tauri commands for the invoke_handler
pub use commands::{
    get_process_on_port, kill_process_on_port, list_listening_ports, path_exists,
    terminal_ack, terminal_close, terminal_close_all, terminal_create, terminal_detect_shells,
    terminal_get, terminal_get_default_shell, terminal_list, terminal_resize, terminal_send_eof,
    terminal_send_interrupt, terminal_update, terminal_write,
};
