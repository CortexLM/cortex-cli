//! OpenTUI-RS: A high-performance terminal UI framework for Rust
//!
//! > **⚠️ DEPRECATED**: This crate is deprecated. The Fabric CLI has migrated to
//! > [`cortex-tui`](../cortex_tui) which uses `ratatui` + `crossterm` directly for
//! > a simpler, more maintainable architecture. This crate will be removed in a
//! > future release.
//!
//! This crate provides a complete terminal UI framework with:
//! - Flexbox-based layout system
//! - Double-buffered rendering at 60 FPS
//! - Full Unicode and grapheme cluster support
//! - Syntax highlighting via tree-sitter
//! - Comprehensive input handling (keyboard, mouse)
//!
//! # Example
//!
//! ```ignore
//! use opentui_rs::prelude::*;
//! use opentui_rs::terminal::CrosstermBackend;
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let backend = CrosstermBackend::new(std::io::stdout())?;
//!     let mut app = Application::new(backend)?;
//!     
//!     let text = TextWidget::builder()
//!         .text("Hello, OpenTUI!")
//!         .build();
//!     
//!     let root = BoxWidget::builder()
//!         .direction(FlexDirection::Column)
//!         .child(text)
//!         .build();
//!     
//!     app.run()?;
//!     Ok(())
//! }
//! ```

pub use opentui_buffer as buffer;
pub use opentui_core as core;
pub use opentui_input as input;
pub use opentui_layout as layout;
pub use opentui_syntax as syntax;
pub use opentui_terminal as terminal;
pub use opentui_text as text;
pub use opentui_widgets as widgets;

pub mod prelude {
    pub use opentui_core::{Color, Point, Rect, Size, Style, TextAttributes};
    pub use opentui_input::{Event, KeyCode, KeyModifiers, MouseButton, MouseEvent};
    pub use opentui_layout::{AlignContent, AlignItems, FlexDirection, FlexWrap, JustifyContent};
    pub use opentui_terminal::Application;
    pub use opentui_widgets::{BoxWidget, Input, ScrollBox, TextWidget, Widget};
}
