//! Login command handlers.

use cortex_common::CliConfigOverrides;
use cortex_common::dirs::get_cortex_home;
use cortex_login::{
    AuthMode, CredentialsStoreMode, load_auth, login_with_api_key, logout, safe_format_key,
};
use std::io::{IsTerminal, Read};

/// Run login with API key.
pub async fn run_login_with_api_key(_config_overrides: CliConfigOverrides, api_key: String) -> ! {
    let Some(cortex_home) = get_cortex_home() else {
        eprintln!("Error: Could not determine home directory");
        std::process::exit(1);
    };

    match login_with_api_key(&cortex_home, &api_key, CredentialsStoreMode::default()) {
        Ok(()) => {
            eprintln!("Successfully logged in");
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
    let Some(cortex_home) = get_cortex_home() else {
        eprintln!("Error: Could not determine home directory");
        std::process::exit(1);
    };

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
pub async fn run_login_status(_config_overrides: CliConfigOverrides) -> ! {
    let Some(cortex_home) = get_cortex_home() else {
        eprintln!("Error: Could not determine home directory");
        std::process::exit(1);
    };

    match load_auth(&cortex_home, CredentialsStoreMode::default()) {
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
    let Some(cortex_home) = get_cortex_home() else {
        eprintln!("Error: Could not determine home directory");
        std::process::exit(1);
    };

    // Prompt for confirmation unless --yes flag is provided
    if !skip_confirmation {
        eprintln!(
            "Are you sure you want to log out? This will remove your stored credentials. [y/N]"
        );
        let mut input = String::new();
        if std::io::stdin().read_line(&mut input).is_err() {
            eprintln!("Error reading input");
            std::process::exit(1);
        }
        if !input.trim().eq_ignore_ascii_case("y") && !input.trim().eq_ignore_ascii_case("yes") {
            eprintln!("Logout cancelled.");
            std::process::exit(0);
        }
    }

    match logout(&cortex_home, CredentialsStoreMode::default()) {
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
