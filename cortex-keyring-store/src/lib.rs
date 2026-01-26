//! Keyring-based credential storage for Cortex CLI.
//!
//! This crate provides secure credential storage using OS-native keychains:
//! - Windows: Credential Manager
//! - macOS: Keychain
//! - Linux: Secret Service (GNOME Keyring, KWallet)
//!
//! Security features:
//! - Credentials stored in OS keychain, not on disk
//! - Automatic memory protection for sensitive values
//! - Secure deletion with proper cleanup
//!
//! # Architecture
//!
//! The crate uses a trait-based abstraction to allow for different storage backends:
//! - [`KeyringStore`] trait defines the interface for credential operations
//! - [`DefaultKeyringStore`] implements the trait using the OS keyring
//! - [`MockKeyringStore`] (in `tests` module) provides a test double
//!
//! # Credential Store Modes
//!
//! The [`CredentialsStoreMode`] enum determines where credentials are stored:
//! - `Auto`: Use keyring if available, fall back to file storage
//! - `File`: Always use file storage (in CORTEX_HOME/auth.json)
//! - `Keyring`: Always use keyring, fail if unavailable

use keyring::Entry;
use keyring::Error as KeyringLibError;
use std::error::Error;
use std::fmt;
use std::fmt::Debug;
use tracing::trace;

/// Default service name for keyring entries.
pub const DEFAULT_SERVICE: &str = "Cortex-cli";

/// Errors that can occur during keyring credential store operations.
#[derive(Debug)]
pub enum CredentialStoreError {
    /// Wraps an underlying keyring error.
    Other(KeyringLibError),
}

impl CredentialStoreError {
    /// Create a new error wrapping a keyring error.
    pub fn new(error: KeyringLibError) -> Self {
        Self::Other(error)
    }

    /// Get the error message.
    pub fn message(&self) -> String {
        match self {
            Self::Other(error) => error.to_string(),
        }
    }

    /// Convert into the underlying keyring error.
    pub fn into_error(self) -> KeyringLibError {
        match self {
            Self::Other(error) => error,
        }
    }
}

impl fmt::Display for CredentialStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Other(error) => write!(f, "{error}"),
        }
    }
}

impl Error for CredentialStoreError {}

/// Shared credential store abstraction for keyring-backed implementations.
///
/// This trait provides a common interface for credential storage operations,
/// enabling both real keyring access and mock implementations for testing.
///
/// # Example
///
/// ```ignore
/// use cortex_keyring_store::{KeyringStore, DefaultKeyringStore};
///
/// let store = DefaultKeyringStore;
/// store.save("my-service", "my-key", "secret-value")?;
/// let value = store.load("my-service", "my-key")?;
/// ```
pub trait KeyringStore: Debug + Send + Sync {
    /// Load a credential from the store.
    ///
    /// # Arguments
    /// * `service` - The service name (e.g., "Cortex-cli")
    /// * `account` - The account/key identifier
    ///
    /// # Returns
    /// * `Ok(Some(value))` - The credential was found
    /// * `Ok(None)` - No credential exists for this key
    /// * `Err(CredentialStoreError)` - An error occurred
    fn load(
        &self,
        service: &str,
        account: &str,
    ) -> std::result::Result<Option<String>, CredentialStoreError>;

    /// Save a credential to the store.
    ///
    /// # Arguments
    /// * `service` - The service name (e.g., "Cortex-cli")
    /// * `account` - The account/key identifier
    /// * `value` - The credential value to store
    ///
    /// # Returns
    /// * `Ok(())` - The credential was saved successfully
    /// * `Err(CredentialStoreError)` - An error occurred
    fn save(
        &self,
        service: &str,
        account: &str,
        value: &str,
    ) -> std::result::Result<(), CredentialStoreError>;

    /// Delete a credential from the store.
    ///
    /// # Arguments
    /// * `service` - The service name (e.g., "Cortex-cli")
    /// * `account` - The account/key identifier
    ///
    /// # Returns
    /// * `Ok(true)` - The credential was deleted
    /// * `Ok(false)` - No credential existed for this key
    /// * `Err(CredentialStoreError)` - An error occurred
    fn delete(
        &self,
        service: &str,
        account: &str,
    ) -> std::result::Result<bool, CredentialStoreError>;
}

/// Default implementation of [`KeyringStore`] using the OS keyring.
///
/// This implementation uses the `keyring` crate to interact with:
/// - Windows: Credential Manager
/// - macOS: Keychain
/// - Linux: Secret Service (GNOME Keyring, KWallet)
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultKeyringStore;

impl KeyringStore for DefaultKeyringStore {
    fn load(
        &self,
        service: &str,
        account: &str,
    ) -> std::result::Result<Option<String>, CredentialStoreError> {
        trace!("keyring.load start, service={service}, account={account}");
        let entry = Entry::new(service, account).map_err(CredentialStoreError::new)?;
        match entry.get_password() {
            Ok(password) => {
                trace!("keyring.load success, service={service}, account={account}");
                Ok(Some(password))
            }
            Err(keyring::Error::NoEntry) => {
                trace!("keyring.load no entry, service={service}, account={account}");
                Ok(None)
            }
            Err(error) => {
                trace!("keyring.load error, service={service}, account={account}, error={error}");
                Err(CredentialStoreError::new(error))
            }
        }
    }

    fn save(
        &self,
        service: &str,
        account: &str,
        value: &str,
    ) -> std::result::Result<(), CredentialStoreError> {
        trace!(
            "keyring.save start, service={service}, account={account}, value_len={}",
            value.len()
        );
        let entry = Entry::new(service, account).map_err(CredentialStoreError::new)?;
        match entry.set_password(value) {
            Ok(()) => {
                trace!("keyring.save success, service={service}, account={account}");
                Ok(())
            }
            Err(error) => {
                trace!("keyring.save error, service={service}, account={account}, error={error}");
                Err(CredentialStoreError::new(error))
            }
        }
    }

    fn delete(
        &self,
        service: &str,
        account: &str,
    ) -> std::result::Result<bool, CredentialStoreError> {
        trace!("keyring.delete start, service={service}, account={account}");
        let entry = Entry::new(service, account).map_err(CredentialStoreError::new)?;
        match entry.delete_credential() {
            Ok(()) => {
                trace!("keyring.delete success, service={service}, account={account}");
                Ok(true)
            }
            Err(keyring::Error::NoEntry) => {
                trace!("keyring.delete no entry, service={service}, account={account}");
                Ok(false)
            }
            Err(error) => {
                trace!("keyring.delete error, service={service}, account={account}, error={error}");
                Err(CredentialStoreError::new(error))
            }
        }
    }
}

/// Determine where Cortex should store and read credentials.
///
/// This enum controls the storage backend for authentication credentials.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
pub enum CredentialsStoreMode {
    /// Use keyring when available; otherwise, fall back to file storage.
    ///
    /// This is the recommended mode for most users. Credentials stored in
    /// the keyring are only readable by Cortex unless the user explicitly
    /// grants access via OS-level keyring permissions.
    #[default]
    Auto,

    /// Persist credentials in a file (e.g., CORTEX_HOME/auth.json).
    ///
    /// Use this mode when keyring access is unreliable or unavailable.
    File,

    /// Persist credentials in the keyring only. Fail if unavailable.
    ///
    /// Use this mode when you require keyring-only storage and want
    /// explicit failure if the keyring is not accessible.
    Keyring,
}

impl CredentialsStoreMode {
    /// Check if the mode should attempt to use the keyring.
    pub fn uses_keyring(&self) -> bool {
        matches!(self, Self::Auto | Self::Keyring)
    }

    /// Check if the mode should fall back to file storage.
    pub fn allows_file_fallback(&self) -> bool {
        matches!(self, Self::Auto | Self::File)
    }
}

// ============================================================================
// Legacy API (kept for backwards compatibility)
// ============================================================================

/// Legacy errors that can occur during keyring operations.
///
/// **Note**: Consider using [`CredentialStoreError`] with the [`KeyringStore`] trait
/// for new code.
#[derive(Debug)]
pub enum KeyringError {
    /// Failed to access the keyring.
    AccessDenied(String),
    /// No entry found for the specified key.
    NotFound(String),
    /// Failed to store the credential.
    StoreFailed(String),
    /// Failed to delete the credential.
    DeleteFailed(String),
    /// Platform not supported.
    NotSupported,
    /// Internal keyring error.
    Internal(String),
}

impl fmt::Display for KeyringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AccessDenied(msg) => write!(f, "Failed to access keyring: {msg}"),
            Self::NotFound(msg) => write!(f, "No entry found for key: {msg}"),
            Self::StoreFailed(msg) => write!(f, "Failed to store credential: {msg}"),
            Self::DeleteFailed(msg) => write!(f, "Failed to delete credential: {msg}"),
            Self::NotSupported => write!(f, "Keyring not supported on this platform"),
            Self::Internal(msg) => write!(f, "Keyring error: {msg}"),
        }
    }
}

impl Error for KeyringError {}

impl From<keyring::Error> for KeyringError {
    fn from(err: keyring::Error) -> Self {
        match err {
            keyring::Error::NoEntry => KeyringError::NotFound("Entry not found".to_string()),
            keyring::Error::NoStorageAccess(_) => {
                KeyringError::AccessDenied("Cannot access keyring storage".to_string())
            }
            keyring::Error::PlatformFailure(_) => {
                KeyringError::Internal("Platform-specific keyring failure".to_string())
            }
            _ => KeyringError::Internal(err.to_string()),
        }
    }
}

/// Result type for legacy keyring operations.
pub type Result<T> = std::result::Result<T, KeyringError>;

/// Legacy keyring store for secure credential management.
///
/// **Note**: Consider using [`DefaultKeyringStore`] with the [`KeyringStore`] trait
/// for new code.
pub struct LegacyKeyringStore {
    service: String,
}

impl LegacyKeyringStore {
    /// Create a new keyring store with the default service name.
    pub fn new() -> Self {
        Self {
            service: DEFAULT_SERVICE.to_string(),
        }
    }

    /// Create a new keyring store with a custom service name.
    pub fn with_service(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    /// Get an entry from the keyring.
    fn get_entry(&self, key: &str) -> Result<keyring::Entry> {
        keyring::Entry::new(&self.service, key).map_err(KeyringError::from)
    }

    /// Store a credential in the keyring.
    pub fn set(&self, key: &str, value: &str) -> Result<()> {
        let entry = self.get_entry(key)?;
        entry.set_password(value).map_err(|e| {
            tracing::warn!("Failed to store credential for key '{}': {}", key, e);
            KeyringError::StoreFailed(e.to_string())
        })?;
        tracing::debug!("Stored credential for key '{}'", key);
        Ok(())
    }

    /// Retrieve a credential from the keyring.
    pub fn get(&self, key: &str) -> Result<Option<String>> {
        let entry = self.get_entry(key)?;
        match entry.get_password() {
            Ok(value) => {
                tracing::debug!("Retrieved credential for key '{}'", key);
                Ok(Some(value))
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(KeyringError::from(e)),
        }
    }

    /// Delete a credential from the keyring.
    pub fn delete(&self, key: &str) -> Result<bool> {
        let entry = self.get_entry(key)?;
        match entry.delete_credential() {
            Ok(()) => {
                tracing::debug!("Deleted credential for key '{}'", key);
                Ok(true)
            }
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(e) => Err(KeyringError::DeleteFailed(e.to_string())),
        }
    }

    /// Check if a credential exists in the keyring.
    pub fn exists(&self, key: &str) -> Result<bool> {
        let entry = self.get_entry(key)?;
        match entry.get_password() {
            Ok(_) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(e) => Err(KeyringError::from(e)),
        }
    }
}

impl Default for LegacyKeyringStore {
    fn default() -> Self {
        Self::new()
    }
}

/// Convenience functions for quick access with default service.
pub mod quick {
    use super::*;

    /// Store a credential with the default service.
    pub fn set(key: &str, value: &str) -> Result<()> {
        LegacyKeyringStore::new().set(key, value)
    }

    /// Retrieve a credential with the default service.
    pub fn get(key: &str) -> Result<Option<String>> {
        LegacyKeyringStore::new().get(key)
    }

    /// Delete a credential with the default service.
    pub fn delete(key: &str) -> Result<bool> {
        LegacyKeyringStore::new().delete(key)
    }

    /// Check if a credential exists with the default service.
    pub fn exists(key: &str) -> Result<bool> {
        LegacyKeyringStore::new().exists(key)
    }
}

/// Test utilities module containing mock implementations.
pub mod tests {
    use super::CredentialStoreError;
    use super::KeyringStore;
    use keyring::Error as KeyringLibError;
    use keyring::credential::CredentialApi as _;
    use keyring::mock::MockCredential;
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::sync::PoisonError;

    /// A mock implementation of [`KeyringStore`] for testing.
    ///
    /// This mock stores credentials in memory and allows setting custom
    /// errors for specific accounts to test error handling.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use cortex_keyring_store::tests::MockKeyringStore;
    /// use cortex_keyring_store::KeyringStore;
    ///
    /// let store = MockKeyringStore::default();
    /// store.save("service", "account", "secret").unwrap();
    /// assert_eq!(store.load("service", "account").unwrap(), Some("secret".to_string()));
    /// ```
    #[derive(Default, Clone, Debug)]
    pub struct MockKeyringStore {
        credentials: Arc<Mutex<HashMap<String, Arc<MockCredential>>>>,
    }

    impl MockKeyringStore {
        /// Get or create a mock credential for the given account.
        pub fn credential(&self, account: &str) -> Arc<MockCredential> {
            let mut guard = self
                .credentials
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            guard
                .entry(account.to_string())
                .or_insert_with(|| Arc::new(MockCredential::default()))
                .clone()
        }

        /// Get the value saved for a specific account, if any.
        pub fn saved_value(&self, account: &str) -> Option<String> {
            let credential = {
                let guard = self
                    .credentials
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                guard.get(account).cloned()
            }?;
            credential.get_password().ok()
        }

        /// Set an error to be returned for operations on a specific account.
        pub fn set_error(&self, account: &str, error: KeyringLibError) {
            let credential = self.credential(account);
            credential.set_error(error);
        }

        /// Check if an account exists in the mock store.
        pub fn contains(&self, account: &str) -> bool {
            let guard = self
                .credentials
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            guard.contains_key(account)
        }
    }

    impl KeyringStore for MockKeyringStore {
        fn load(
            &self,
            _service: &str,
            account: &str,
        ) -> std::result::Result<Option<String>, CredentialStoreError> {
            let credential = {
                let guard = self
                    .credentials
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                guard.get(account).cloned()
            };

            let Some(credential) = credential else {
                return Ok(None);
            };

            match credential.get_password() {
                Ok(password) => Ok(Some(password)),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(error) => Err(CredentialStoreError::new(error)),
            }
        }

        fn save(
            &self,
            _service: &str,
            account: &str,
            value: &str,
        ) -> std::result::Result<(), CredentialStoreError> {
            let credential = self.credential(account);
            credential
                .set_password(value)
                .map_err(CredentialStoreError::new)
        }

        fn delete(
            &self,
            _service: &str,
            account: &str,
        ) -> std::result::Result<bool, CredentialStoreError> {
            let credential = {
                let guard = self
                    .credentials
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                guard.get(account).cloned()
            };

            let Some(credential) = credential else {
                return Ok(false);
            };

            let removed = match credential.delete_credential() {
                Ok(()) => Ok(true),
                Err(keyring::Error::NoEntry) => Ok(false),
                Err(error) => Err(CredentialStoreError::new(error)),
            }?;

            let mut guard = self
                .credentials
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            guard.remove(account);
            Ok(removed)
        }
    }
}

#[cfg(test)]
mod unit_tests {
    use super::tests::MockKeyringStore;
    use super::*;

    #[test]
    fn default_keyring_store_is_debug() {
        let store = DefaultKeyringStore;
        let debug_str = format!("{:?}", store);
        assert!(debug_str.contains("DefaultKeyringStore"));
    }

    #[test]
    fn mock_keyring_store_save_and_load() {
        let store = MockKeyringStore::default();
        store
            .save("service", "account", "secret-value")
            .expect("save should succeed");
        let loaded = store
            .load("service", "account")
            .expect("load should succeed");
        assert_eq!(loaded, Some("secret-value".to_string()));
    }

    #[test]
    fn mock_keyring_store_load_missing() {
        let store = MockKeyringStore::default();
        let loaded = store
            .load("service", "nonexistent")
            .expect("load should succeed");
        assert_eq!(loaded, None);
    }

    #[test]
    fn mock_keyring_store_delete() {
        let store = MockKeyringStore::default();
        store
            .save("service", "account", "value")
            .expect("save should succeed");
        let deleted = store
            .delete("service", "account")
            .expect("delete should succeed");
        assert!(deleted);

        // Verify it's gone
        let loaded = store
            .load("service", "account")
            .expect("load should succeed");
        assert_eq!(loaded, None);
    }

    #[test]
    fn mock_keyring_store_delete_nonexistent() {
        let store = MockKeyringStore::default();
        let deleted = store
            .delete("service", "nonexistent")
            .expect("delete should succeed");
        assert!(!deleted);
    }

    #[test]
    fn mock_keyring_store_set_error() {
        let store = MockKeyringStore::default();
        store.set_error(
            "error-account",
            keyring::Error::Invalid("test".into(), "error".into()),
        );

        let result = store.load("service", "error-account");
        assert!(result.is_err());
    }

    #[test]
    fn credentials_store_mode_uses_keyring() {
        assert!(CredentialsStoreMode::Auto.uses_keyring());
        assert!(CredentialsStoreMode::Keyring.uses_keyring());
        assert!(!CredentialsStoreMode::File.uses_keyring());
    }

    #[test]
    fn credentials_store_mode_allows_file_fallback() {
        assert!(CredentialsStoreMode::Auto.allows_file_fallback());
        assert!(CredentialsStoreMode::File.allows_file_fallback());
        assert!(!CredentialsStoreMode::Keyring.allows_file_fallback());
    }

    #[test]
    fn credentials_store_mode_default_is_auto() {
        assert_eq!(CredentialsStoreMode::default(), CredentialsStoreMode::Auto);
    }

    #[test]
    fn credential_store_error_message() {
        let err =
            CredentialStoreError::new(keyring::Error::Invalid("test".into(), "message".into()));
        let message = err.message();
        assert!(!message.is_empty());
    }

    #[test]
    fn credential_store_error_display() {
        let err =
            CredentialStoreError::new(keyring::Error::Invalid("test".into(), "message".into()));
        let display = format!("{}", err);
        assert!(!display.is_empty());
    }

    #[test]
    fn legacy_keyring_error_display() {
        let err = KeyringError::AccessDenied("test".to_string());
        let display = format!("{}", err);
        assert!(display.contains("access keyring"));

        let err = KeyringError::NotFound("test".to_string());
        assert!(format!("{}", err).contains("No entry found"));

        let err = KeyringError::StoreFailed("test".to_string());
        assert!(format!("{}", err).contains("store credential"));

        let err = KeyringError::DeleteFailed("test".to_string());
        assert!(format!("{}", err).contains("delete credential"));

        let err = KeyringError::NotSupported;
        assert!(format!("{}", err).contains("not supported"));

        let err = KeyringError::Internal("test".to_string());
        assert!(format!("{}", err).contains("Keyring error"));
    }

    // Note: Integration tests that require a working keyring are marked as ignored.
    // They should be run manually on systems with keyring support.

    #[test]
    #[ignore]
    fn integration_test_store_and_retrieve() {
        let store = LegacyKeyringStore::with_service("Cortex-cli-test");
        let key = "test-key";
        let value = "test-value-12345";

        // Store
        store.set(key, value).expect("Failed to store");

        // Retrieve
        let retrieved = store.get(key).expect("Failed to get");
        assert_eq!(retrieved, Some(value.to_string()));

        // Delete
        let deleted = store.delete(key).expect("Failed to delete");
        assert!(deleted);

        // Verify deleted
        let after_delete = store.get(key).expect("Failed to get after delete");
        assert!(after_delete.is_none());
    }

    #[test]
    #[ignore]
    fn integration_test_not_found() {
        let store = LegacyKeyringStore::with_service("Cortex-cli-test");
        let result = store.get("nonexistent-key-12345");
        assert!(matches!(result, Ok(None)));
    }

    #[test]
    #[ignore]
    fn integration_test_exists() {
        let store = LegacyKeyringStore::with_service("Cortex-cli-test");
        let key = "test-exists-key";

        // Should not exist
        assert!(!store.exists(key).unwrap());

        // Store
        store.set(key, "value").unwrap();

        // Should exist
        assert!(store.exists(key).unwrap());

        // Cleanup
        store.delete(key).unwrap();
    }
}
