//! Collaboration modes for the Cortex CLI agent.
//!
//! This module defines different collaboration styles that control
//! how the AI agent interacts with the user:
//! - Plan: Conversational planning mode
//! - Code: Standard coding mode
//! - PairProgramming: Interactive pairing mode
//! - Execute: Autonomous execution mode

mod modes;

pub use modes::*;
