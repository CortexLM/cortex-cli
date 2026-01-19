//! UI module for the minimalist Cortex TUI.
//!
//! This module provides the core UI infrastructure:
//! - Adaptive colors that detect terminal background
//! - Shimmer animation effects for status text
//! - Layout constants for consistent spacing
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────┐
//! │                      Terminal                                │
//! ├─────────────────────────────────────────────────────────────┤
//! │  [Chat History - Terminal Scrollback]                       │
//! ├─────────────────────────────────────────────────────────────┤
//! │  ● Status Indicator (shimmer) · Working...                  │
//! ├─────────────────────────────────────────────────────────────┤
//! │  ╭─────────────────────────────────────────────────────────╮│
//! │  │ Input Composer                                          ││
//! │  ╰─────────────────────────────────────────────────────────╯│
//! │  / commands · Ctrl+K palette · ? help                       │
//! └─────────────────────────────────────────────────────────────┘
//! ```

pub mod colors;
pub mod consts;
pub mod shimmer;

// Re-export commonly used items
pub use colors::AdaptiveColors;
pub use consts::*;
pub use shimmer::shimmer_spans;
