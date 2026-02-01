//! Remote Development (SSH) support for Cortex Desktop
//!
//! This module provides SSH-based remote development capabilities including:
//! - SSH connection management with key and password authentication
//! - Remote file system operations (list, read, write, delete)
//! - Remote command execution
//! - Port forwarding
//! - Connection profile persistence
//!
//! Security features:
//! - Passwords and passphrases stored in OS keychain (never on disk)
//! - Secure memory handling with secrecy crate
//! - Automatic memory zeroization
//! - File permissions enforcement (0600)

pub mod commands;
pub mod connection;
pub mod credentials;
pub mod error;
pub mod manager;
pub mod types;

// Re-export main types for backwards compatibility
pub use commands::*;
pub use connection::{set_file_permissions, SshConnection};
pub use credentials::{SecureAuthCredentials, SecureSshCredentials};
pub use error::RemoteError;
pub use manager::RemoteManager;
pub use types::{
    AuthMethod, CommandResult, ConnectionInfo, ConnectionProfile, ConnectionStatus, PortForward,
    RemoteFileEntry, RemoteFileNode,
};
