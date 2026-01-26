//! Login command handlers.

use cortex_common::{CliConfigOverrides, get_cortex_home};
use cortex_login::{
    AuthMode, CredentialsStoreMode, SecureAuthData, load_auth_with_fallback, logout,
    safe_format_key, save_auth_with_fallback,
};
use std::io::{IsTerminal, Read};
use std::path::PathBuf;

/// Get the fabric home directory using unified directory management.
fn get_fabric_home() -> PathBuf {
    get_cortex_home().unwrap_or_else(|| {
        dirs::home_dir()
            .map(|h| h.join(".cortex"))
            .unwrap_or_else(|| PathBuf::from(".cortex"))
    })
}

/// Run login with API key.
pub async fn run_login_with_api_key(_config_overrides: CliConfigOverrides, api_key: String) -> ! {
    let fabric_home = get_fabric_home();

    // Create secure auth data
    let data = SecureAuthData::with_api_key(api_key);

    // Use save_auth_with_fallback for automatic keyring -> encrypted file fallback
    match save_auth_with_fallback(&fabric_home, &data) {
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
    _config_overrides: CliConfigOverrides,
    issuer_base_url: Option<String>,
    client_id: Option<String>,
) -> ! {
    let fabric_home = get_fabric_home();

    let mut opts = cortex_login::device_code_auth::DeviceCodeOptions::new(
        fabric_home,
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
pub async fn run_login_status(_config_overrides: CliConfigOverrides) -> ! {
    let fabric_home = get_fabric_home();

    // Use load_auth_with_fallback for automatic keyring -> encrypted file -> legacy fallback
    match load_auth_with_fallback(&fabric_home) {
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
pub async fn run_logout(_config_overrides: CliConfigOverrides, skip_confirmation: bool) -> ! {
    let fabric_home = get_fabric_home();

    if !skip_confirmation {
        use std::io::Write;
        print!("Are you sure you want to log out? This will remove your saved credentials. [y/N] ");
        if std::io::stdout().flush().is_err() {
            eprintln!("Error flushing stdout");
            std::process::exit(1);
        }

        let mut input = String::new();
        if std::io::stdin().read_line(&mut input).is_err() {
            eprintln!("Error reading input");
            std::process::exit(1);
        }

        if !input.trim().eq_ignore_ascii_case("y") {
            eprintln!("Logout cancelled.");
            std::process::exit(0);
        }
    }

    match logout(&fabric_home, CredentialsStoreMode::default()) {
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
            `printenv OPENAI_API_KEY | fabric login --with-api-key`."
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
