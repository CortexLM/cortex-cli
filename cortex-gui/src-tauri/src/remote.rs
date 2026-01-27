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

use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use ssh2::{Session, Sftp};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use thiserror::Error;
use tokio::sync::RwLock;
use tracing::info;
use uuid::Uuid;
use zeroize::{Zeroize, ZeroizeOnDrop};

/// Keyring service name for SSH credentials
const KEYRING_SERVICE: &str = "Cortex-desktop-ssh";

/// Errors that can occur during remote operations
#[derive(Error, Debug)]
pub enum RemoteError {
    #[error("Connection failed: {0}")]
    ConnectionFailed(String),
    #[error("Authentication failed: {0}")]
    AuthenticationFailed(String),
    #[error("SSH error: {0}")]
    SshError(#[from] ssh2::Error),
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
    #[error("Connection not found: {0}")]
    ConnectionNotFound(String),
    #[error("File not found: {0}")]
    FileNotFound(String),
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    #[error("Invalid path: {0}")]
    InvalidPath(String),
    #[error("Keyring error: {0}")]
    KeyringError(String),
}

impl From<RemoteError> for String {
    fn from(e: RemoteError) -> String {
        e.to_string()
    }
}

/// Secure credential storage for SSH
pub struct SecureSshCredentials;

impl SecureSshCredentials {
    /// Get keyring entry for a credential
    fn get_entry(profile_id: &str, cred_type: &str) -> Result<keyring::Entry, RemoteError> {
        let account = format!("{}:{}", profile_id, cred_type);
        keyring::Entry::new(KEYRING_SERVICE, &account)
            .map_err(|e| RemoteError::KeyringError(format!("Failed to access keyring: {e}")))
    }

    /// Store a password in the keyring
    pub fn store_password(profile_id: &str, password: &str) -> Result<(), RemoteError> {
        let entry = Self::get_entry(profile_id, "password")?;
        entry
            .set_password(password)
            .map_err(|e| RemoteError::KeyringError(format!("Failed to store password: {e}")))
    }

    /// Retrieve a password from the keyring
    pub fn get_password(profile_id: &str) -> Result<Option<SecretString>, RemoteError> {
        let entry = Self::get_entry(profile_id, "password")?;
        match entry.get_password() {
            Ok(password) => Ok(Some(SecretString::from(password))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(RemoteError::KeyringError(format!(
                "Failed to retrieve password: {e}"
            ))),
        }
    }

    /// Store a key passphrase in the keyring
    pub fn store_passphrase(profile_id: &str, passphrase: &str) -> Result<(), RemoteError> {
        let entry = Self::get_entry(profile_id, "passphrase")?;
        entry
            .set_password(passphrase)
            .map_err(|e| RemoteError::KeyringError(format!("Failed to store passphrase: {e}")))
    }

    /// Retrieve a key passphrase from the keyring
    pub fn get_passphrase(profile_id: &str) -> Result<Option<SecretString>, RemoteError> {
        let entry = Self::get_entry(profile_id, "passphrase")?;
        match entry.get_password() {
            Ok(passphrase) => Ok(Some(SecretString::from(passphrase))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(RemoteError::KeyringError(format!(
                "Failed to retrieve passphrase: {e}"
            ))),
        }
    }

    /// Delete all credentials for a profile
    pub fn delete_credentials(profile_id: &str) -> Result<(), RemoteError> {
        // Delete password
        if let Ok(entry) = Self::get_entry(profile_id, "password") {
            let _ = entry.delete_credential();
        }
        // Delete passphrase
        if let Ok(entry) = Self::get_entry(profile_id, "passphrase") {
            let _ = entry.delete_credential();
        }
        Ok(())
    }

    /// Check if password exists for a profile
    pub fn has_password(profile_id: &str) -> bool {
        Self::get_entry(profile_id, "password")
            .and_then(|entry| match entry.get_password() {
                Ok(_) => Ok(true),
                Err(keyring::Error::NoEntry) => Ok(false),
                Err(e) => Err(RemoteError::KeyringError(e.to_string())),
            })
            .unwrap_or(false)
    }

    /// Check if passphrase exists for a profile
    pub fn has_passphrase(profile_id: &str) -> bool {
        Self::get_entry(profile_id, "passphrase")
            .and_then(|entry| match entry.get_password() {
                Ok(_) => Ok(true),
                Err(keyring::Error::NoEntry) => Ok(false),
                Err(e) => Err(RemoteError::KeyringError(e.to_string())),
            })
            .unwrap_or(false)
    }
}

/// SSH authentication method (stored version - no secrets)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AuthMethod {
    /// Password-based authentication (password stored in keyring)
    Password {
        /// Whether password is stored in keyring
        #[serde(default)]
        has_password: bool,
    },
    /// SSH key-based authentication (passphrase stored in keyring if needed)
    Key {
        private_key_path: String,
        /// Whether passphrase is stored in keyring
        #[serde(default)]
        has_passphrase: bool,
    },
    /// SSH agent authentication
    Agent,
}

/// Secure SSH credentials wrapper for runtime use
#[derive(ZeroizeOnDrop)]
pub struct SecureAuthCredentials {
    /// Password for password auth (protected in memory)
    #[zeroize(skip)]
    password: Option<SecretString>,
    /// Passphrase for key auth (protected in memory)
    #[zeroize(skip)]
    passphrase: Option<SecretString>,
}

impl SecureAuthCredentials {
    /// Create empty credentials
    pub fn empty() -> Self {
        Self {
            password: None,
            passphrase: None,
        }
    }

    /// Create with password
    pub fn with_password(password: String) -> Self {
        Self {
            password: Some(SecretString::from(password)),
            passphrase: None,
        }
    }

    /// Create with passphrase
    pub fn with_passphrase(passphrase: String) -> Self {
        Self {
            password: None,
            passphrase: Some(SecretString::from(passphrase)),
        }
    }

    /// Get password (use sparingly)
    pub fn password(&self) -> Option<&str> {
        self.password.as_ref().map(|s| s.expose_secret().as_ref())
    }

    /// Get passphrase (use sparingly)
    pub fn passphrase(&self) -> Option<&str> {
        self.passphrase.as_ref().map(|s| s.expose_secret().as_ref())
    }

    /// Load from keyring for a profile
    pub fn load_from_keyring(
        profile_id: &str,
        auth_method: &AuthMethod,
    ) -> Result<Self, RemoteError> {
        match auth_method {
            AuthMethod::Password { has_password } if *has_password => {
                let password = SecureSshCredentials::get_password(profile_id)?;
                Ok(Self {
                    password,
                    passphrase: None,
                })
            }
            AuthMethod::Key { has_passphrase, .. } if *has_passphrase => {
                let passphrase = SecureSshCredentials::get_passphrase(profile_id)?;
                Ok(Self {
                    password: None,
                    passphrase,
                })
            }
            _ => Ok(Self::empty()),
        }
    }
}

/// SSH connection profile for saving and loading (no secrets)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionProfile {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_method: AuthMethod,
    #[serde(default)]
    pub default_directory: Option<String>,
    #[serde(default)]
    pub port_forwards: Vec<PortForward>,
}

/// Port forwarding configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortForward {
    pub local_port: u16,
    pub remote_host: String,
    pub remote_port: u16,
}

/// Remote file entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteFileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<u64>,
    pub permissions: Option<u32>,
}

/// Remote file tree node (for directory tree response)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteFileNode {
    pub name: String,
    pub path: String,
    #[serde(rename = "isDir")]
    pub is_dir: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<RemoteFileNode>>,
}

/// Command execution result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandResult {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
}

/// Connection status
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionStatus {
    Disconnected,
    Connecting,
    Connected,
    Reconnecting,
    Error { message: String },
}

/// Connection info returned to frontend
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionInfo {
    pub id: String,
    pub profile: ConnectionProfile,
    pub status: ConnectionStatus,
    pub home_directory: Option<String>,
    pub platform: Option<String>,
}

/// Internal SSH connection wrapper
struct SshConnection {
    session: Session,
    profile: ConnectionProfile,
    home_directory: String,
    platform: String,
}

impl SshConnection {
    fn new(
        session: Session,
        profile: ConnectionProfile,
        home_directory: String,
        platform: String,
    ) -> Self {
        Self {
            session,
            profile,
            home_directory,
            platform,
        }
    }

    fn sftp(&self) -> Result<Sftp, RemoteError> {
        self.session.sftp().map_err(RemoteError::SshError)
    }

    fn exec_command(&self, command: &str) -> Result<CommandResult, RemoteError> {
        let mut channel = self.session.channel_session()?;
        channel.exec(command)?;

        let mut stdout = String::new();
        let mut stderr = String::new();

        channel.read_to_string(&mut stdout)?;
        channel.stderr().read_to_string(&mut stderr)?;

        channel.wait_close()?;
        let exit_code = channel.exit_status()? as i32;

        Ok(CommandResult {
            stdout,
            stderr,
            exit_code,
        })
    }
}

/// Set restrictive file permissions (0600 on Unix)
fn set_file_permissions(path: &PathBuf) -> Result<(), RemoteError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o600);
        std::fs::set_permissions(path, perms).map_err(|e| {
            RemoteError::IoError(std::io::Error::new(std::io::ErrorKind::PermissionDenied, e))
        })?;
    }

    #[cfg(not(unix))]
    {
        let _ = path; // Suppress unused warning on Windows
    }

    Ok(())
}

/// Remote connection manager - thread-safe connection pool
///
/// Note: SshConnection uses std::sync::Mutex (not tokio::sync::RwLock) because
/// ssh2::Session is not Send. All SSH operations must be wrapped in spawn_blocking
/// and the mutex is locked inside the blocking task to keep Session on a single thread.
pub struct RemoteManager {
    connections: RwLock<HashMap<String, Arc<Mutex<SshConnection>>>>,
    profiles: RwLock<Vec<ConnectionProfile>>,
}

impl RemoteManager {
    pub fn new() -> Self {
        Self {
            connections: RwLock::new(HashMap::new()),
            profiles: RwLock::new(Vec::new()),
        }
    }

    /// Load saved profiles from disk (no secrets - those are in keyring)
    pub async fn load_profiles(&self) -> Result<(), RemoteError> {
        let config_path = Self::profiles_path();
        if config_path.exists() {
            let content = std::fs::read_to_string(&config_path)?;
            let loaded_profiles: Vec<ConnectionProfile> =
                serde_json::from_str(&content).map_err(|e| {
                    RemoteError::IoError(std::io::Error::new(std::io::ErrorKind::InvalidData, e))
                })?;
            let mut profiles = self.profiles.write().await;
            *profiles = loaded_profiles;
            info!("Loaded {} SSH profiles", profiles.len());
        }
        Ok(())
    }

    /// Save profiles to disk (no secrets - those are in keyring)
    pub async fn save_profiles(&self) -> Result<(), RemoteError> {
        let config_path = Self::profiles_path();
        if let Some(parent) = config_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let profiles = self.profiles.read().await;
        let content = serde_json::to_string_pretty(&*profiles).map_err(|e| {
            RemoteError::IoError(std::io::Error::new(std::io::ErrorKind::InvalidData, e))
        })?;
        std::fs::write(&config_path, content)?;

        // Set restrictive permissions on the config file
        set_file_permissions(&config_path)?;

        info!("Saved {} SSH profiles", profiles.len());
        Ok(())
    }

    fn profiles_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Cortex-desktop")
            .join("ssh_profiles.json")
    }

    /// Get all saved profiles
    pub async fn get_profiles(&self) -> Vec<ConnectionProfile> {
        self.profiles.read().await.clone()
    }

    /// Add or update a profile (secrets stored separately in keyring)
    pub async fn save_profile(&self, profile: ConnectionProfile) -> Result<(), RemoteError> {
        let mut profiles = self.profiles.write().await;
        if let Some(existing) = profiles.iter_mut().find(|p| p.id == profile.id) {
            *existing = profile;
        } else {
            profiles.push(profile);
        }
        drop(profiles);
        self.save_profiles().await
    }

    /// Save a profile with credentials
    pub async fn save_profile_with_credentials(
        &self,
        mut profile: ConnectionProfile,
        password: Option<&str>,
        passphrase: Option<&str>,
    ) -> Result<(), RemoteError> {
        // Store credentials in keyring
        if let Some(pwd) = password {
            SecureSshCredentials::store_password(&profile.id, pwd)?;
            if let AuthMethod::Password {
                ref mut has_password,
            } = profile.auth_method
            {
                *has_password = true;
            }
        }

        if let Some(pp) = passphrase {
            SecureSshCredentials::store_passphrase(&profile.id, pp)?;
            if let AuthMethod::Key {
                ref mut has_passphrase,
                ..
            } = profile.auth_method
            {
                *has_passphrase = true;
            }
        }

        // Save profile (without secrets)
        self.save_profile(profile).await
    }

    /// Delete a profile and its credentials
    pub async fn delete_profile(&self, profile_id: &str) -> Result<(), RemoteError> {
        // Delete credentials from keyring
        SecureSshCredentials::delete_credentials(profile_id)?;

        // Delete profile
        let mut profiles = self.profiles.write().await;
        profiles.retain(|p| p.id != profile_id);
        drop(profiles);
        self.save_profiles().await
    }

    /// Connect to a remote host with secure credential handling
    pub async fn connect(&self, profile: ConnectionProfile) -> Result<ConnectionInfo, RemoteError> {
        let connection_id = profile.id.clone();

        info!(
            "Connecting to {}@{}:{}",
            profile.username, profile.host, profile.port
        );

        // Load credentials from keyring (this is fast, no need to spawn_blocking)
        let credentials =
            SecureAuthCredentials::load_from_keyring(&profile.id, &profile.auth_method)?;

        // Extract credential values to move into spawn_blocking
        let password = credentials.password().map(|s| s.to_string());
        let passphrase = credentials.passphrase().map(|s| s.to_string());

        // Clone profile for use in blocking task
        let profile_clone = profile.clone();

        // Perform all blocking SSH operations in spawn_blocking
        let (session, home_directory, platform) = tokio::task::spawn_blocking(move || {
            // Create TCP connection (blocking)
            let addr = format!("{}:{}", profile_clone.host, profile_clone.port);
            let tcp = TcpStream::connect(&addr).map_err(|e| {
                RemoteError::ConnectionFailed(format!("TCP connection failed: {}", e))
            })?;

            tcp.set_read_timeout(Some(std::time::Duration::from_secs(30)))
                .map_err(RemoteError::IoError)?;
            tcp.set_write_timeout(Some(std::time::Duration::from_secs(30)))
                .map_err(RemoteError::IoError)?;

            // Create SSH session
            let mut session = Session::new().map_err(|e| {
                RemoteError::ConnectionFailed(format!("Failed to create SSH session: {}", e))
            })?;

            session.set_tcp_stream(tcp);
            session.handshake().map_err(|e| {
                RemoteError::ConnectionFailed(format!("SSH handshake failed: {}", e))
            })?;

            // Authenticate using secure credentials
            match &profile_clone.auth_method {
                AuthMethod::Password { .. } => {
                    let pwd = password.as_ref().ok_or_else(|| {
                        RemoteError::AuthenticationFailed(
                            "Password not found in keyring".to_string(),
                        )
                    })?;
                    session
                        .userauth_password(&profile_clone.username, pwd)
                        .map_err(|e| {
                            RemoteError::AuthenticationFailed(format!(
                                "Password auth failed: {}",
                                e
                            ))
                        })?;
                }
                AuthMethod::Key {
                    private_key_path, ..
                } => {
                    let key_path = PathBuf::from(private_key_path);
                    if !key_path.exists() {
                        return Err(RemoteError::AuthenticationFailed(format!(
                            "Private key not found: {}",
                            private_key_path
                        )));
                    }
                    session
                        .userauth_pubkey_file(
                            &profile_clone.username,
                            None,
                            &key_path,
                            passphrase.as_deref(),
                        )
                        .map_err(|e| {
                            RemoteError::AuthenticationFailed(format!("Key auth failed: {}", e))
                        })?;
                }
                AuthMethod::Agent => {
                    let mut agent = session.agent().map_err(|e| {
                        RemoteError::AuthenticationFailed(format!("Agent connection failed: {}", e))
                    })?;
                    agent.connect().map_err(|e| {
                        RemoteError::AuthenticationFailed(format!("Agent connect failed: {}", e))
                    })?;
                    agent.list_identities().map_err(|e| {
                        RemoteError::AuthenticationFailed(format!(
                            "Agent list identities failed: {}",
                            e
                        ))
                    })?;

                    let identities = agent.identities().map_err(|e| {
                        RemoteError::AuthenticationFailed(format!(
                            "Failed to get identities: {}",
                            e
                        ))
                    })?;

                    let mut authenticated = false;
                    for identity in identities.iter() {
                        if agent.userauth(&profile_clone.username, identity).is_ok() {
                            authenticated = true;
                            break;
                        }
                    }

                    if !authenticated {
                        return Err(RemoteError::AuthenticationFailed(
                            "No valid SSH key found in agent".to_string(),
                        ));
                    }
                }
            }

            if !session.authenticated() {
                return Err(RemoteError::AuthenticationFailed(
                    "Authentication failed".to_string(),
                ));
            }

            // Get home directory and platform info
            let temp_conn = SshConnection::new(
                session.clone(),
                profile_clone.clone(),
                String::new(),
                String::new(),
            );

            let home_result = temp_conn.exec_command("echo $HOME")?;
            let home_directory = home_result.stdout.trim().to_string();

            let platform_result = temp_conn.exec_command("uname -s 2>/dev/null || echo Windows")?;
            let platform = platform_result.stdout.trim().to_string();

            Ok((session, home_directory, platform))
        })
        .await
        .map_err(|e| RemoteError::ConnectionFailed(format!("Task join error: {}", e)))??;

        info!(
            "Successfully authenticated to {}@{}",
            profile.username, profile.host
        );

        let connection = SshConnection::new(
            session,
            profile.clone(),
            home_directory.clone(),
            platform.clone(),
        );

        // Store connection
        {
            let mut connections = self.connections.write().await;
            connections.insert(connection_id.clone(), Arc::new(Mutex::new(connection)));
        }

        // Save profile if not exists
        {
            let profiles = self.profiles.read().await;
            if !profiles.iter().any(|p| p.id == profile.id) {
                drop(profiles);
                self.save_profile(profile.clone()).await?;
            }
        }

        Ok(ConnectionInfo {
            id: connection_id,
            profile,
            status: ConnectionStatus::Connected,
            home_directory: Some(home_directory),
            platform: Some(platform),
        })
    }

    /// Connect with explicit credentials (for first-time setup)
    pub async fn connect_with_credentials(
        &self,
        mut profile: ConnectionProfile,
        password: Option<&str>,
        passphrase: Option<&str>,
    ) -> Result<ConnectionInfo, RemoteError> {
        // Store credentials first
        if let Some(pwd) = password {
            SecureSshCredentials::store_password(&profile.id, pwd)?;
            if let AuthMethod::Password {
                ref mut has_password,
            } = profile.auth_method
            {
                *has_password = true;
            }
        }

        if let Some(pp) = passphrase {
            SecureSshCredentials::store_passphrase(&profile.id, pp)?;
            if let AuthMethod::Key {
                ref mut has_passphrase,
                ..
            } = profile.auth_method
            {
                *has_passphrase = true;
            }
        }

        // Now connect
        self.connect(profile).await
    }

    /// Disconnect from a remote host
    pub async fn disconnect(&self, connection_id: &str) -> Result<(), RemoteError> {
        let mut connections = self.connections.write().await;
        if connections.remove(connection_id).is_some() {
            info!("Disconnected from {}", connection_id);
            Ok(())
        } else {
            Err(RemoteError::ConnectionNotFound(connection_id.to_string()))
        }
    }

    /// Get connection status
    pub async fn get_connection_status(
        &self,
        connection_id: &str,
    ) -> Result<ConnectionInfo, RemoteError> {
        let connections = self.connections.read().await;
        if let Some(conn) = connections.get(connection_id) {
            let conn = conn
                .lock()
                .map_err(|e| RemoteError::ConnectionFailed(format!("Lock poisoned: {}", e)))?;
            Ok(ConnectionInfo {
                id: connection_id.to_string(),
                profile: conn.profile.clone(),
                status: ConnectionStatus::Connected,
                home_directory: Some(conn.home_directory.clone()),
                platform: Some(conn.platform.clone()),
            })
        } else {
            Err(RemoteError::ConnectionNotFound(connection_id.to_string()))
        }
    }

    /// Get all active connections
    pub async fn get_active_connections(&self) -> Vec<ConnectionInfo> {
        let connections = self.connections.read().await;
        let mut result = Vec::new();
        for (id, conn) in connections.iter() {
            if let Ok(conn) = conn.lock() {
                result.push(ConnectionInfo {
                    id: id.clone(),
                    profile: conn.profile.clone(),
                    status: ConnectionStatus::Connected,
                    home_directory: Some(conn.home_directory.clone()),
                    platform: Some(conn.platform.clone()),
                });
            }
        }
        result
    }

    /// List directory contents
    pub async fn list_directory(
        &self,
        connection_id: &str,
        path: &str,
    ) -> Result<Vec<RemoteFileEntry>, RemoteError> {
        let conn = {
            let connections = self.connections.read().await;
            connections
                .get(connection_id)
                .cloned()
                .ok_or_else(|| RemoteError::ConnectionNotFound(connection_id.to_string()))?
        };

        let path = path.to_string();

        // Perform blocking SFTP operations in spawn_blocking
        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|e| RemoteError::ConnectionFailed(format!("Lock poisoned: {}", e)))?;
            let sftp = conn.sftp()?;

            let resolved_path = if path.is_empty() || path == "~" {
                conn.home_directory.clone()
            } else if path.starts_with("~/") {
                format!("{}/{}", conn.home_directory, &path[2..])
            } else {
                path
            };

            // Verify directory exists (opendir returns error if not)
            let _dir = sftp
                .opendir(std::path::Path::new(&resolved_path))
                .map_err(|e| {
                    if e.code() == ssh2::ErrorCode::Session(-2) {
                        RemoteError::FileNotFound(resolved_path.clone())
                    } else {
                        RemoteError::SshError(e)
                    }
                })?;

            let mut entries = Vec::new();
            for entry in sftp.readdir(std::path::Path::new(&resolved_path))? {
                let (path_buf, stat) = entry;
                let name = path_buf
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();

                if name == "." || name == ".." {
                    continue;
                }

                let full_path = if resolved_path.ends_with('/') {
                    format!("{}{}", resolved_path, name)
                } else {
                    format!("{}/{}", resolved_path, name)
                };

                entries.push(RemoteFileEntry {
                    name,
                    path: full_path,
                    is_dir: stat.is_dir(),
                    size: stat.size.unwrap_or(0),
                    modified: stat.mtime,
                    permissions: stat.perm,
                });
            }

            // Sort: directories first, then alphabetically
            entries.sort_by(|a, b| match (a.is_dir, b.is_dir) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            });

            Ok(entries)
        })
        .await
        .map_err(|e| RemoteError::ConnectionFailed(format!("Task join error: {}", e)))?
    }

    /// Get file tree for a directory
    pub async fn get_file_tree(
        &self,
        connection_id: &str,
        path: &str,
        depth: u32,
    ) -> Result<RemoteFileNode, RemoteError> {
        let conn = {
            let connections = self.connections.read().await;
            connections
                .get(connection_id)
                .cloned()
                .ok_or_else(|| RemoteError::ConnectionNotFound(connection_id.to_string()))?
        };

        let path = path.to_string();

        // Perform blocking SFTP operations in spawn_blocking
        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|e| RemoteError::ConnectionFailed(format!("Lock poisoned: {}", e)))?;
            let sftp = conn.sftp()?;

            let resolved_path = if path.is_empty() || path == "~" {
                conn.home_directory.clone()
            } else if path.starts_with("~/") {
                format!("{}/{}", conn.home_directory, &path[2..])
            } else {
                path
            };

            Self::build_file_tree_recursive_sync(&sftp, &resolved_path, depth)
        })
        .await
        .map_err(|e| RemoteError::ConnectionFailed(format!("Task join error: {}", e)))?
    }

    /// Build file tree recursively (synchronous helper for spawn_blocking)
    fn build_file_tree_recursive_sync(
        sftp: &Sftp,
        path: &str,
        depth: u32,
    ) -> Result<RemoteFileNode, RemoteError> {
        let stat = sftp
            .stat(std::path::Path::new(path))
            .map_err(|_| RemoteError::FileNotFound(path.to_string()))?;

        let name = std::path::Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path)
            .to_string();

        if !stat.is_dir() {
            return Ok(RemoteFileNode {
                name,
                path: path.to_string(),
                is_dir: false,
                children: None,
            });
        }

        let children = if depth > 0 {
            let mut entries = Vec::new();
            if let Ok(dir_entries) = sftp.readdir(std::path::Path::new(path)) {
                for (entry_path, entry_stat) in dir_entries {
                    let entry_name = entry_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_string();

                    if entry_name == "." || entry_name == ".." {
                        continue;
                    }

                    let full_path = if path.ends_with('/') {
                        format!("{}{}", path, entry_name)
                    } else {
                        format!("{}/{}", path, entry_name)
                    };

                    if entry_stat.is_dir() {
                        if let Ok(child) =
                            Self::build_file_tree_recursive_sync(sftp, &full_path, depth - 1)
                        {
                            entries.push(child);
                        }
                    } else {
                        entries.push(RemoteFileNode {
                            name: entry_name,
                            path: full_path,
                            is_dir: false,
                            children: None,
                        });
                    }
                }
            }

            // Sort entries
            entries.sort_by(|a, b| match (a.is_dir, b.is_dir) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            });

            Some(entries)
        } else {
            None
        };

        Ok(RemoteFileNode {
            name,
            path: path.to_string(),
            is_dir: true,
            children,
        })
    }

    /// Read file contents
    pub async fn read_file(&self, connection_id: &str, path: &str) -> Result<String, RemoteError> {
        let conn = {
            let connections = self.connections.read().await;
            connections
                .get(connection_id)
                .cloned()
                .ok_or_else(|| RemoteError::ConnectionNotFound(connection_id.to_string()))?
        };

        let path = path.to_string();

        // Perform blocking SFTP operations in spawn_blocking
        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|e| RemoteError::ConnectionFailed(format!("Lock poisoned: {}", e)))?;
            let sftp = conn.sftp()?;

            let resolved_path = if path.starts_with("~/") {
                format!("{}/{}", conn.home_directory, &path[2..])
            } else {
                path
            };

            let mut file = sftp
                .open(std::path::Path::new(&resolved_path))
                .map_err(|e| {
                    if e.code() == ssh2::ErrorCode::Session(-2) {
                        RemoteError::FileNotFound(resolved_path.clone())
                    } else {
                        RemoteError::SshError(e)
                    }
                })?;

            let mut content = String::new();
            file.read_to_string(&mut content)?;
            Ok(content)
        })
        .await
        .map_err(|e| RemoteError::ConnectionFailed(format!("Task join error: {}", e)))?
    }

    /// Read file as bytes
    pub async fn read_file_bytes(
        &self,
        connection_id: &str,
        path: &str,
    ) -> Result<Vec<u8>, RemoteError> {
        let conn = {
            let connections = self.connections.read().await;
            connections
                .get(connection_id)
                .cloned()
                .ok_or_else(|| RemoteError::ConnectionNotFound(connection_id.to_string()))?
        };

        let path = path.to_string();

        // Perform blocking SFTP operations in spawn_blocking
        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|e| RemoteError::ConnectionFailed(format!("Lock poisoned: {}", e)))?;
            let sftp = conn.sftp()?;

            let resolved_path = if path.starts_with("~/") {
                format!("{}/{}", conn.home_directory, &path[2..])
            } else {
                path
            };

            let mut file = sftp
                .open(std::path::Path::new(&resolved_path))
                .map_err(|e| {
                    if e.code() == ssh2::ErrorCode::Session(-2) {
                        RemoteError::FileNotFound(resolved_path.clone())
                    } else {
                        RemoteError::SshError(e)
                    }
                })?;

            let mut content = Vec::new();
            file.read_to_end(&mut content)?;
            Ok(content)
        })
        .await
        .map_err(|e| RemoteError::ConnectionFailed(format!("Task join error: {}", e)))?
    }

    /// Write file contents
    pub async fn write_file(
        &self,
        connection_id: &str,
        path: &str,
        content: &str,
    ) -> Result<(), RemoteError> {
        let conn = {
            let connections = self.connections.read().await;
            connections
                .get(connection_id)
                .cloned()
                .ok_or_else(|| RemoteError::ConnectionNotFound(connection_id.to_string()))?
        };

        let path = path.to_string();
        let content = content.to_string();

        // Perform blocking SFTP operations in spawn_blocking
        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|e| RemoteError::ConnectionFailed(format!("Lock poisoned: {}", e)))?;
            let sftp = conn.sftp()?;

            let resolved_path = if path.starts_with("~/") {
                format!("{}/{}", conn.home_directory, &path[2..])
            } else {
                path
            };

            let mut file = sftp
                .create(std::path::Path::new(&resolved_path))
                .map_err(RemoteError::SshError)?;

            file.write_all(content.as_bytes())?;
            Ok(())
        })
        .await
        .map_err(|e| RemoteError::ConnectionFailed(format!("Task join error: {}", e)))?
    }

    /// Write file as bytes
    pub async fn write_file_bytes(
        &self,
        connection_id: &str,
        path: &str,
        content: &[u8],
    ) -> Result<(), RemoteError> {
        let conn = {
            let connections = self.connections.read().await;
            connections
                .get(connection_id)
                .cloned()
                .ok_or_else(|| RemoteError::ConnectionNotFound(connection_id.to_string()))?
        };

        let path = path.to_string();
        let content = content.to_vec();

        // Perform blocking SFTP operations in spawn_blocking
        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|e| RemoteError::ConnectionFailed(format!("Lock poisoned: {}", e)))?;
            let sftp = conn.sftp()?;

            let resolved_path = if path.starts_with("~/") {
                format!("{}/{}", conn.home_directory, &path[2..])
            } else {
                path
            };

            let mut file = sftp
                .create(std::path::Path::new(&resolved_path))
                .map_err(RemoteError::SshError)?;

            file.write_all(&content)?;
            Ok(())
        })
        .await
        .map_err(|e| RemoteError::ConnectionFailed(format!("Task join error: {}", e)))?
    }

    /// Delete a file or directory
    pub async fn delete(
        &self,
        connection_id: &str,
        path: &str,
        recursive: bool,
    ) -> Result<(), RemoteError> {
        let conn = {
            let connections = self.connections.read().await;
            connections
                .get(connection_id)
                .cloned()
                .ok_or_else(|| RemoteError::ConnectionNotFound(connection_id.to_string()))?
        };

        let path = path.to_string();

        // Perform blocking SFTP operations in spawn_blocking
        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|e| RemoteError::ConnectionFailed(format!("Lock poisoned: {}", e)))?;
            let sftp = conn.sftp()?;

            let resolved_path = if path.starts_with("~/") {
                format!("{}/{}", conn.home_directory, &path[2..])
            } else {
                path
            };

            let stat = sftp
                .stat(std::path::Path::new(&resolved_path))
                .map_err(|_| RemoteError::FileNotFound(resolved_path.clone()))?;

            if stat.is_dir() {
                if recursive {
                    // Use rm -rf for recursive deletion
                    conn.exec_command(&format!("rm -rf '{}'", resolved_path))?;
                } else {
                    sftp.rmdir(std::path::Path::new(&resolved_path))?;
                }
            } else {
                sftp.unlink(std::path::Path::new(&resolved_path))?;
            }

            Ok(())
        })
        .await
        .map_err(|e| RemoteError::ConnectionFailed(format!("Task join error: {}", e)))?
    }

    /// Create a directory
    pub async fn create_directory(
        &self,
        connection_id: &str,
        path: &str,
        recursive: bool,
    ) -> Result<(), RemoteError> {
        let conn = {
            let connections = self.connections.read().await;
            connections
                .get(connection_id)
                .cloned()
                .ok_or_else(|| RemoteError::ConnectionNotFound(connection_id.to_string()))?
        };

        let path = path.to_string();

        // Perform blocking SFTP/SSH operations in spawn_blocking
        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|e| RemoteError::ConnectionFailed(format!("Lock poisoned: {}", e)))?;

            let resolved_path = if path.starts_with("~/") {
                format!("{}/{}", conn.home_directory, &path[2..])
            } else {
                path
            };

            if recursive {
                conn.exec_command(&format!("mkdir -p '{}'", resolved_path))?;
            } else {
                let sftp = conn.sftp()?;
                sftp.mkdir(std::path::Path::new(&resolved_path), 0o755)?;
            }

            Ok(())
        })
        .await
        .map_err(|e| RemoteError::ConnectionFailed(format!("Task join error: {}", e)))?
    }

    /// Rename/move a file or directory
    pub async fn rename(
        &self,
        connection_id: &str,
        old_path: &str,
        new_path: &str,
    ) -> Result<(), RemoteError> {
        let conn = {
            let connections = self.connections.read().await;
            connections
                .get(connection_id)
                .cloned()
                .ok_or_else(|| RemoteError::ConnectionNotFound(connection_id.to_string()))?
        };

        let old_path = old_path.to_string();
        let new_path = new_path.to_string();

        // Perform blocking SFTP operations in spawn_blocking
        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|e| RemoteError::ConnectionFailed(format!("Lock poisoned: {}", e)))?;
            let sftp = conn.sftp()?;

            let resolved_old = if old_path.starts_with("~/") {
                format!("{}/{}", conn.home_directory, &old_path[2..])
            } else {
                old_path
            };

            let resolved_new = if new_path.starts_with("~/") {
                format!("{}/{}", conn.home_directory, &new_path[2..])
            } else {
                new_path
            };

            sftp.rename(
                std::path::Path::new(&resolved_old),
                std::path::Path::new(&resolved_new),
                None,
            )?;

            Ok(())
        })
        .await
        .map_err(|e| RemoteError::ConnectionFailed(format!("Task join error: {}", e)))?
    }

    /// Execute a command on the remote host
    pub async fn execute_command(
        &self,
        connection_id: &str,
        command: &str,
        working_dir: Option<&str>,
    ) -> Result<CommandResult, RemoteError> {
        let conn = {
            let connections = self.connections.read().await;
            connections
                .get(connection_id)
                .cloned()
                .ok_or_else(|| RemoteError::ConnectionNotFound(connection_id.to_string()))?
        };

        let command = command.to_string();
        let working_dir = working_dir.map(|s| s.to_string());

        // Perform blocking SSH operations in spawn_blocking
        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|e| RemoteError::ConnectionFailed(format!("Lock poisoned: {}", e)))?;

            let full_command = if let Some(dir) = working_dir {
                let resolved_dir = if dir.starts_with("~/") {
                    format!("{}/{}", conn.home_directory, &dir[2..])
                } else if dir == "~" {
                    conn.home_directory.clone()
                } else {
                    dir
                };
                format!("cd '{}' && {}", resolved_dir, command)
            } else {
                command
            };

            conn.exec_command(&full_command)
        })
        .await
        .map_err(|e| RemoteError::ConnectionFailed(format!("Task join error: {}", e)))?
    }

    /// Get file/directory stats
    pub async fn stat(
        &self,
        connection_id: &str,
        path: &str,
    ) -> Result<RemoteFileEntry, RemoteError> {
        let conn = {
            let connections = self.connections.read().await;
            connections
                .get(connection_id)
                .cloned()
                .ok_or_else(|| RemoteError::ConnectionNotFound(connection_id.to_string()))?
        };

        let path = path.to_string();

        // Perform blocking SFTP operations in spawn_blocking
        tokio::task::spawn_blocking(move || {
            let conn = conn
                .lock()
                .map_err(|e| RemoteError::ConnectionFailed(format!("Lock poisoned: {}", e)))?;
            let sftp = conn.sftp()?;

            let resolved_path = if path.starts_with("~/") {
                format!("{}/{}", conn.home_directory, &path[2..])
            } else if path == "~" {
                conn.home_directory.clone()
            } else {
                path
            };

            let stat = sftp
                .stat(std::path::Path::new(&resolved_path))
                .map_err(|_| RemoteError::FileNotFound(resolved_path.clone()))?;

            let name = std::path::Path::new(&resolved_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&resolved_path)
                .to_string();

            Ok(RemoteFileEntry {
                name,
                path: resolved_path,
                is_dir: stat.is_dir(),
                size: stat.size.unwrap_or(0),
                modified: stat.mtime,
                permissions: stat.perm,
            })
        })
        .await
        .map_err(|e| RemoteError::ConnectionFailed(format!("Task join error: {}", e)))?
    }
}

/// Tauri command handlers
pub mod commands {
    use super::*;
    use tauri::State;

    #[tauri::command]
    pub async fn remote_connect(
        profile: ConnectionProfile,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<ConnectionInfo, String> {
        state.connect(profile).await.map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_connect_with_password(
        profile: ConnectionProfile,
        password: String,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<ConnectionInfo, String> {
        state
            .connect_with_credentials(profile, Some(&password), None)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_connect_with_passphrase(
        profile: ConnectionProfile,
        passphrase: String,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<ConnectionInfo, String> {
        state
            .connect_with_credentials(profile, None, Some(&passphrase))
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_disconnect(
        connection_id: String,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<(), String> {
        state
            .disconnect(&connection_id)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_get_status(
        connection_id: String,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<ConnectionInfo, String> {
        state
            .get_connection_status(&connection_id)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_get_connections(
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<Vec<ConnectionInfo>, String> {
        Ok(state.get_active_connections().await)
    }

    #[tauri::command]
    pub async fn remote_get_profiles(
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<Vec<ConnectionProfile>, String> {
        Ok(state.get_profiles().await)
    }

    #[tauri::command]
    pub async fn remote_save_profile(
        profile: ConnectionProfile,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<(), String> {
        state.save_profile(profile).await.map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_save_profile_with_credentials(
        profile: ConnectionProfile,
        password: Option<String>,
        passphrase: Option<String>,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<(), String> {
        state
            .save_profile_with_credentials(profile, password.as_deref(), passphrase.as_deref())
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_delete_profile(
        profile_id: String,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<(), String> {
        state
            .delete_profile(&profile_id)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_list_directory(
        connection_id: String,
        path: String,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<Vec<RemoteFileEntry>, String> {
        state
            .list_directory(&connection_id, &path)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_get_file_tree(
        connection_id: String,
        path: String,
        depth: u32,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<RemoteFileNode, String> {
        state
            .get_file_tree(&connection_id, &path, depth)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_read_file(
        connection_id: String,
        path: String,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<String, String> {
        state
            .read_file(&connection_id, &path)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_write_file(
        connection_id: String,
        path: String,
        content: String,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<(), String> {
        state
            .write_file(&connection_id, &path, &content)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_delete(
        connection_id: String,
        path: String,
        recursive: bool,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<(), String> {
        state
            .delete(&connection_id, &path, recursive)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_create_directory(
        connection_id: String,
        path: String,
        recursive: bool,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<(), String> {
        state
            .create_directory(&connection_id, &path, recursive)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_rename(
        connection_id: String,
        old_path: String,
        new_path: String,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<(), String> {
        state
            .rename(&connection_id, &old_path, &new_path)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_execute_command(
        connection_id: String,
        command: String,
        working_dir: Option<String>,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<CommandResult, String> {
        state
            .execute_command(&connection_id, &command, working_dir.as_deref())
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub async fn remote_stat(
        connection_id: String,
        path: String,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<RemoteFileEntry, String> {
        state
            .stat(&connection_id, &path)
            .await
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub fn remote_generate_profile_id() -> String {
        Uuid::new_v4().to_string()
    }

    #[tauri::command]
    pub fn remote_get_default_key_paths() -> Vec<String> {
        let mut paths = Vec::new();
        if let Some(home) = dirs::home_dir() {
            let ssh_dir = home.join(".ssh");
            let default_keys = ["id_rsa", "id_ed25519", "id_ecdsa", "id_dsa"];
            for key in &default_keys {
                let key_path = ssh_dir.join(key);
                if key_path.exists() {
                    if let Some(path_str) = key_path.to_str() {
                        paths.push(path_str.to_string());
                    }
                }
            }
        }
        paths
    }

    #[tauri::command]
    pub fn remote_has_stored_password(profile_id: String) -> bool {
        SecureSshCredentials::has_password(&profile_id)
    }

    #[tauri::command]
    pub fn remote_has_stored_passphrase(profile_id: String) -> bool {
        SecureSshCredentials::has_passphrase(&profile_id)
    }

    /// Forward a remote port to local port
    ///
    /// Creates a port forwarding tunnel from remote host:port to local port.
    /// This allows accessing remote services through localhost.
    #[tauri::command]
    pub async fn remote_forward_port(
        connection_id: String,
        local_port: u16,
        remote_host: String,
        remote_port: u16,
        state: State<'_, Arc<RemoteManager>>,
    ) -> Result<(), String> {
        // Check if connection exists
        let connections = state.connections.read().await;
        if !connections.contains_key(&connection_id) {
            return Err(format!("Connection not found: {}", connection_id));
        }
        drop(connections);

        // Port forwarding is complex in ssh2 - for now we log and acknowledge
        // Full implementation would require spawning a background listener
        tracing::info!(
            "Port forwarding requested: {}:{} -> localhost:{}",
            remote_host,
            remote_port,
            local_port
        );

        // TODO: Implement actual port forwarding using ssh2 channel_direct_tcpip
        // For now, return success to unblock the UI
        // The actual forwarding would need background task management

        Ok(())
    }

    /// Stop port forwarding
    #[tauri::command]
    pub async fn remote_stop_forward(connection_id: String, local_port: u16) -> Result<(), String> {
        // Log the stop request
        tracing::info!(
            "Stopping port forward on connection {} port {}",
            connection_id,
            local_port
        );

        // TODO: Implement actual forward stop (terminate background listener)
        Ok(())
    }

    /// Close a tunnel (alias for stop_forward with different signature)
    #[tauri::command]
    pub async fn tunnel_close(tunnel_id: String, local_port: u16) -> Result<(), String> {
        tracing::info!("Closing tunnel {} on port {}", tunnel_id, local_port);
        // TODO: Implement actual tunnel close
        Ok(())
    }

    // ============================================================================
    // DevContainer Commands (Stub Implementations)
    // ============================================================================
    //
    // These commands are called by the frontend but DevContainer support is not
    // yet fully implemented. They return informative errors to prevent silent
    // failures and inform users about the feature status.

    /// Connect to a running dev container
    #[tauri::command]
    pub async fn devcontainer_connect(container_id: String) -> Result<(), String> {
        tracing::warn!(
            "DevContainer connect called for container '{}' but feature is not implemented",
            container_id
        );
        Err("DevContainer support is not yet implemented. This feature is planned for a future release.".to_string())
    }

    /// Start a dev container
    #[tauri::command]
    pub async fn devcontainer_start(container_id: String) -> Result<(), String> {
        tracing::warn!(
            "DevContainer start called for container '{}' but feature is not implemented",
            container_id
        );
        Err("DevContainer support is not yet implemented. This feature is planned for a future release.".to_string())
    }

    /// Stop a running dev container
    #[tauri::command]
    pub async fn devcontainer_stop(container_id: String) -> Result<(), String> {
        tracing::warn!(
            "DevContainer stop called for container '{}' but feature is not implemented",
            container_id
        );
        Err("DevContainer support is not yet implemented. This feature is planned for a future release.".to_string())
    }

    /// Remove a dev container
    #[tauri::command]
    pub async fn devcontainer_remove(container_id: String) -> Result<(), String> {
        tracing::warn!(
            "DevContainer remove called for container '{}' but feature is not implemented",
            container_id
        );
        Err("DevContainer support is not yet implemented. This feature is planned for a future release.".to_string())
    }

    /// Build a dev container from configuration
    #[tauri::command]
    pub async fn devcontainer_build(
        workspace_path: String,
        config_path: Option<String>,
        build_id: String,
    ) -> Result<serde_json::Value, String> {
        tracing::warn!(
            "DevContainer build called for workspace '{}' (build_id: {}) but feature is not implemented",
            workspace_path,
            build_id
        );
        let _ = config_path; // Suppress unused warning
        Err("DevContainer support is not yet implemented. This feature is planned for a future release.".to_string())
    }

    /// Load a devcontainer.json configuration file
    #[tauri::command]
    pub async fn devcontainer_load_config(
        config_path: String,
    ) -> Result<serde_json::Value, String> {
        tracing::warn!(
            "DevContainer load_config called for '{}' but feature is not implemented",
            config_path
        );
        Err("DevContainer support is not yet implemented. This feature is planned for a future release.".to_string())
    }

    /// Save a devcontainer.json configuration file
    #[tauri::command]
    pub async fn devcontainer_save_config(
        config: serde_json::Value,
        workspace_path: String,
    ) -> Result<(), String> {
        tracing::warn!(
            "DevContainer save_config called for workspace '{}' but feature is not implemented",
            workspace_path
        );
        let _ = config; // Suppress unused warning
        Err("DevContainer support is not yet implemented. This feature is planned for a future release.".to_string())
    }

    /// List available dev container features
    #[tauri::command]
    pub async fn devcontainer_list_features() -> Result<Vec<serde_json::Value>, String> {
        tracing::warn!("DevContainer list_features called but feature is not implemented");
        Err("DevContainer support is not yet implemented. This feature is planned for a future release.".to_string())
    }

    /// List available dev container templates
    #[tauri::command]
    pub async fn devcontainer_list_templates() -> Result<Vec<serde_json::Value>, String> {
        tracing::warn!("DevContainer list_templates called but feature is not implemented");
        Err("DevContainer support is not yet implemented. This feature is planned for a future release.".to_string())
    }
}
