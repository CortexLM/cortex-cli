//! Bridge module for connecting cortex engine events to Tauri frontend.
//!
//! This module provides the event streaming infrastructure that forwards
//! cortex protocol events to the Tauri frontend via the event system.

pub mod events;

pub use events::spawn_event_listener;
