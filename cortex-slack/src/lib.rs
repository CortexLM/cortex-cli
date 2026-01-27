//! Cortex Slack Integration - CLI-native Slack support.
//!
//! This crate provides comprehensive Slack integration for Cortex CLI:
//! - Terminal-based OAuth authentication flow (Device Authorization Grant)
//! - Secure token storage using OS keychain
//! - Slack Bot functionality with event handling
//! - Message syncing and formatting
//! - Slash command handlers
//! - Real-time notifications via WebSocket/Socket Mode
//!
//! # Security
//!
//! - Tokens are stored in the OS keychain (via cortex-keyring-store)
//! - All token transmissions use TLS
//! - Request signatures are validated using HMAC-SHA256
//! - Tokens are never logged or exposed in error messages
//!
//! # Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                      Cortex Slack Module                         │
//! ├─────────────────────────────────────────────────────────────────┤
//! │  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌──────────────────┐ │
//! │  │  OAuth   │  │   Bot    │  │ Events   │  │ Token Management │ │
//! │  │  Flow    │  │  Core    │  │ Handler  │  │ (Keyring Store)  │ │
//! │  └────┬─────┘  └────┬─────┘  └────┬─────┘  └────────┬─────────┘ │
//! │       │             │             │                  │           │
//! │       └─────────────┴─────────────┴──────────────────┘           │
//! │                            │                                     │
//! │                     ┌──────▼──────┐                              │
//! │                     │   Slack     │                              │
//! │                     │   Client    │                              │
//! │                     └─────────────┘                              │
//! └─────────────────────────────────────────────────────────────────┘
//! ```

#![deny(clippy::print_stdout, clippy::print_stderr)]

pub mod auth;
pub mod bot;
pub mod client;
pub mod commands;
pub mod config;
pub mod error;
pub mod events;
pub mod messages;
pub mod oauth;
pub mod tokens;
pub mod types;
pub mod validation;

pub use auth::{SlackAuth, SlackAuthStatus};
pub use bot::SlackBot;
pub use client::SlackClient;
pub use config::SlackConfig;
pub use error::{SlackError, SlackResult};
pub use events::{EventHandler, SlackEvent};
pub use messages::{SlackMessage, SlackMessageBuilder, format_response, markdown_to_mrkdwn};
pub use oauth::{DeviceCodeAuth, OAuthFlow};
pub use tokens::{SlackTokens, TokenManager};
pub use types::*;
pub use validation::{SignatureValidator, validate_signature};

/// Crate version for user-agent strings.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// User-agent string for API requests.
pub const USER_AGENT: &str = concat!("cortex-slack/", env!("CARGO_PKG_VERSION"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version() {
        assert!(!VERSION.is_empty());
    }

    #[test]
    fn test_user_agent() {
        assert!(USER_AGENT.starts_with("cortex-slack/"));
    }
}
