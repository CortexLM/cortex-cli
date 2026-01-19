//! Terminal backend for OpenTUI.
//!
//! This crate provides the terminal abstraction layer for OpenTUI, including:
//! - [`TerminalBackend`] trait for terminal operations
//! - [`CrosstermBackend`] implementation using crossterm
//! - [`Renderer`] for efficient double-buffered rendering
//! - [`Application`] for managing the main event loop
//! - [`Capabilities`] for terminal capability detection
//!
//! # Example
//!
//! ```no_run
//! use opentui_terminal::{Application, CrosstermBackend, Style};
//!
//! fn main() -> opentui_core::Result<()> {
//!     let backend = CrosstermBackend::new()?;
//!     let mut app = Application::new(backend)?;
//!     
//!     app.run(|buffer, _dt| {
//!         // Render your UI to the buffer
//!         buffer.draw_str(0, 0, "Hello, OpenTUI!", Style::default());
//!         true // Return false to exit
//!     })?;
//!     
//!     Ok(())
//! }
//! ```

mod application;
mod backend;
mod capabilities;
mod renderer;

pub use application::{AppState, Application, ApplicationBuilder};
pub use backend::{CrosstermBackend, CursorStyle, TerminalBackend};
pub use capabilities::{Capabilities, ColorMode, UnicodeMode};
pub use renderer::{FramePacer, Renderer};

/// Re-export core types for convenience.
pub use opentui_core::{Color, Error, Point, Rect, Result, Size, Style, TextAttributes};

/// Re-export buffer types for convenience.
pub use opentui_buffer::{Buffer, BufferDiff, Cell, CellChange, DiffOptions, DoubleBuffer};

/// Re-export input types for convenience.
pub use opentui_input::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
