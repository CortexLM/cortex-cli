//! Login command handlers.

use cortex_common::CliConfigOverrides;
use cortex_login::{
    AuthMode, CredentialsStoreMode, SecureAuthData, load_auth_with_fallback, logout_with_fallback,
    safe_format_key, save_auth_with_fallback,
};
use std::collections::HashSet;
use std::io::{IsTerminal, Read};
use std::path::PathBuf;

/// Check for duplicate config override keys and warn the user.
fn check_duplicate_config_overrides(config_overrides: &CliConfigOverrides) {
    let mut seen_keys = HashSet::new();
    let mut has_duplicates = false;

    for raw in &config_overrides.raw_overrides {
        // Extract key from KEY=VALUE format
        if let Some(key) = raw.split('=').next() {
            let key = key.trim();
            if !seen_keys.insert(key.to_string()) {
                has_duplicates = true;
            }
        }
    }

    if has_duplicates {
        eprintln!(
            "Warning: Duplicate config override keys detected. Only the last value for each key will be used."
        );
    }
}

/// Get the cortex home directory using unified directory management.
fn get_cortex_home() -> PathBuf {
    cortex_common::get_cortex_home().unwrap_or_else(|| {
        dirs::home_dir()
            .map(|h| h.join(".cortex"))
            .unwrap_or_else(|| PathBuf::from(".cortex"))
    })
}

/// Run login with API key.
pub async fn run_login_with_api_key(config_overrides: CliConfigOverrides, api_key: String) -> ! {
    check_duplicate_config_overrides(&config_overrides);
    let cortex_home = get_cortex_home();

    // Create secure auth data
    let data = SecureAuthData::with_api_key(api_key);

    // Use save_auth_with_fallback for automatic keyring -> encrypted file fallback
    match save_auth_with_fallback(&cortex_home, &data) {
        Ok(mode) => {
            match mode {
                CredentialsStoreMode::Keyring => {
                    eprintln!("Successfully logged in (credentials stored in system keyring)");
                }
                CredentialsStoreMode::EncryptedFile => {
                    eprintln!("Successfully logged in (credentials stored in encrypted file)");
                    eprintln!("Note: System keyring unavailable, using encrypted file storage");
                }
                CredentialsStoreMode::File => {
                    eprintln!("Successfully logged in (legacy storage)");
                }
            }
            std::process::exit(0);
        }
        Err(e) => {
            eprintln!("Error logging in: {e}");
            std::process::exit(1);
        }
    }
}

/// Run login with device code flow.
pub async fn run_login_with_device_code(
    config_overrides: CliConfigOverrides,
    issuer_base_url: Option<String>,
    client_id: Option<String>,
) -> ! {
    check_duplicate_config_overrides(&config_overrides);
    let cortex_home = get_cortex_home();

    let mut opts = cortex_login::device_code_auth::DeviceCodeOptions::new(
        cortex_home,
        client_id.unwrap_or_else(|| cortex_login::CLIENT_ID.to_string()),
    );

    if let Some(issuer) = issuer_base_url {
        opts.issuer = issuer;
    }

    match cortex_login::run_device_code_login(opts).await {
        Ok(()) => {
            eprintln!("Successfully logged in");
            std::process::exit(0);
        }
        Err(e) => {
            eprintln!("Error logging in with device code: {e}");
            std::process::exit(1);
        }
    }
}

/// Run login status check.
pub async fn run_login_status(config_overrides: CliConfigOverrides) -> ! {
    check_duplicate_config_overrides(&config_overrides);
    let cortex_home = get_cortex_home();

    // Use load_auth_with_fallback for automatic keyring -> encrypted file -> legacy fallback
    match load_auth_with_fallback(&cortex_home) {
        Ok(Some(auth)) => match auth.mode {
            AuthMode::ApiKey => {
                if let Some(key) = auth.get_token() {
                    eprintln!("Logged in using an API key - {}", safe_format_key(key));
                    std::process::exit(0);
                } else {
                    eprintln!("Logged in but no token available");
                    std::process::exit(1);
                }
            }
            AuthMode::OAuth => {
                eprintln!("Logged in using OAuth");
                if auth.is_expired() {
                    eprintln!("(token may be expired)");
                }
                std::process::exit(0);
            }
        },
        Ok(None) => {
            eprintln!("Not logged in");
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("Error checking login status: {e}");
            std::process::exit(1);
        }
    }
}

/// Run logout.
///
/// # Arguments
/// * `config_overrides` - CLI configuration overrides
/// * `skip_confirmation` - If true, skip the confirmation prompt (--yes flag)
pub async fn run_logout(config_overrides: CliConfigOverrides, skip_confirmation: bool) -> ! {
    check_duplicate_config_overrides(&config_overrides);
    let cortex_home = get_cortex_home();

    // Check if user is logged in first
    match load_auth_with_fallback(&cortex_home) {
        Ok(Some(_)) => {
            // User is logged in, ask for confirmation if terminal is interactive
            // unless --yes flag is passed
            if !skip_confirmation && std::io::stdin().is_terminal() {
                eprint!(
                    "Are you sure you want to log out? This will remove your stored credentials. [y/N]: "
                );
                let _ = std::io::Write::flush(&mut std::io::stderr());

                let mut input = String::new();
                if std::io::stdin().read_line(&mut input).is_ok() {
                    let input = input.trim().to_lowercase();
                    if input != "y" && input != "yes" {
                        eprintln!("Logout cancelled.");
                        std::process::exit(0);
                    }
                }
            }
        }
        Ok(None) => {
            eprintln!("Not logged in");
            std::process::exit(0);
        }
        Err(e) => {
            eprintln!("Error checking login status: {e}");
            std::process::exit(1);
        }
    }

    // Use logout_with_fallback to clear credentials from all storage locations
    // (keyring, encrypted file, and legacy file) since save_auth_with_fallback
    // may have stored them in encrypted file when keyring was unavailable
    match logout_with_fallback(&cortex_home) {
        Ok(true) => {
            eprintln!("Successfully logged out");
            std::process::exit(0);
        }
        Ok(false) => {
            eprintln!("Not logged in");
            std::process::exit(0);
        }
        Err(e) => {
            eprintln!("Error logging out: {e}");
            std::process::exit(1);
        }
    }
}

/// Read API key from stdin.
pub fn read_api_key_from_stdin() -> String {
    let mut stdin = std::io::stdin();

    if stdin.is_terminal() {
        eprintln!(
            "--with-api-key expects the API key on stdin. Try piping it, e.g. \
            `printenv OPENAI_API_KEY | cortex login --with-api-key`."
        );
        std::process::exit(1);
    }

    eprintln!("Reading API key from stdin...");

    let mut buffer = String::new();
    if let Err(err) = stdin.read_to_string(&mut buffer) {
        eprintln!("Failed to read API key from stdin: {err}");
        std::process::exit(1);
    }

    let api_key = buffer.trim().to_string();
    if api_key.is_empty() {
        eprintln!("No API key provided via stdin.");
        std::process::exit(1);
    }

    api_key
}
