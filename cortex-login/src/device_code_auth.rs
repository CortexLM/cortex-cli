//! Device code OAuth flow implementation.
//!
//! This implements the OAuth 2.0 Device Authorization Grant (RFC 8628)
//! which allows users to authenticate on a separate device.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::time::Duration;

use crate::{CredentialsStoreMode, DEFAULT_ISSUER, SecureAuthData, save_auth};

/// Device code response from the authorization server.
#[derive(Debug, Deserialize)]
pub struct DeviceCodeResponse {
    /// The device verification code.
    pub device_code: String,
    /// The end-user verification code.
    pub user_code: String,
    /// The end-user verification URI.
    pub verification_uri: String,
    /// Optional verification URI with the user code embedded.
    pub verification_uri_complete: Option<String>,
    /// The lifetime in seconds of the device code.
    pub expires_in: u64,
    /// The minimum amount of time in seconds to wait between polling requests.
    #[serde(default = "default_interval")]
    pub interval: u64,
}

fn default_interval() -> u64 {
    5
}

/// Token response from the authorization server.
#[derive(Debug, Deserialize)]
pub struct TokenResponse {
    /// The access token.
    pub access_token: String,
    /// The type of token (usually "Bearer").
    pub token_type: String,
    /// The lifetime in seconds of the access token.
    pub expires_in: Option<u64>,
    /// The refresh token.
    pub refresh_token: Option<String>,
    /// The scope of the access token.
    pub scope: Option<String>,
}

/// Error response during token polling.
#[derive(Debug, Deserialize)]
pub struct TokenErrorResponse {
    /// Error code.
    pub error: String,
    /// Error description.
    pub error_description: Option<String>,
}

/// Server options for device code login.
pub struct DeviceCodeOptions {
    /// The OAuth issuer URL.
    pub issuer: String,
    /// The client ID.
    pub client_id: String,
    /// The scopes to request.
    pub scopes: Vec<String>,
    /// Path to fabric home directory.
    pub fabric_home: std::path::PathBuf,
    /// Credential storage mode.
    pub credentials_store_mode: CredentialsStoreMode,
}

impl DeviceCodeOptions {
    /// Create new device code options with defaults.
    pub fn new(fabric_home: std::path::PathBuf, client_id: String) -> Self {
        Self {
            issuer: DEFAULT_ISSUER.to_string(),
            client_id,
            scopes: vec!["openid".to_string(), "profile".to_string()],
            fabric_home,
            credentials_store_mode: CredentialsStoreMode::default(),
        }
    }
}

/// Run the device code login flow.
///
/// # Security
/// - Validates issuer URL uses HTTPS
/// - Uses secure HTTP client with timeout
pub async fn run_device_code_login(opts: DeviceCodeOptions) -> Result<()> {
    // SECURITY: Validate issuer URL uses HTTPS
    let issuer_url = url::Url::parse(&opts.issuer).context("invalid issuer URL")?;
    if issuer_url.scheme() != "https" {
        anyhow::bail!("issuer URL must use HTTPS for security");
    }

    // Create HTTP client with timeout
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .context("failed to create HTTP client")?;

    // Step 1: Request device code
    let device_auth_url = format!("{}/oauth/device/code", opts.issuer);
    let scope = opts.scopes.join(" ");

    let response = client
        .post(&device_auth_url)
        .form(&[("client_id", opts.client_id.as_str()), ("scope", &scope)])
        .send()
        .await
        .context("failed to request device code")?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::bail!("device code request failed with status {status}: {body}");
    }

    let device_code: DeviceCodeResponse = response
        .json()
        .await
        .context("failed to parse device code response")?;

    // Step 2: Display user instructions
    eprintln!("\nTo authenticate, visit:");
    eprintln!("\n  {}", device_code.verification_uri);
    eprintln!("\nAnd enter code: {}", device_code.user_code);

    if let Some(complete_uri) = &device_code.verification_uri_complete {
        eprintln!("\nOr open this link directly:");
        eprintln!("  {complete_uri}");

        // Try to open browser
        if let Err(e) = webbrowser_open(complete_uri) {
            tracing::debug!("failed to open browser: {e}");
        }
    }

    eprintln!("\nWaiting for authentication...");

    // Step 3: Poll for token
    let token_url = format!("{}/oauth/token", opts.issuer);
    let interval = Duration::from_secs(device_code.interval);
    let expires_at = std::time::Instant::now() + Duration::from_secs(device_code.expires_in);

    loop {
        if std::time::Instant::now() > expires_at {
            anyhow::bail!("device code expired");
        }

        tokio::time::sleep(interval).await;

        let response = client
            .post(&token_url)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("device_code", &device_code.device_code),
                ("client_id", &opts.client_id),
            ])
            .send()
            .await
            .context("failed to poll for token")?;

        let status = response.status();
        let body = response.text().await.unwrap_or_default();

        if status.is_success() {
            let token: TokenResponse =
                serde_json::from_str(&body).context("failed to parse token response")?;

            // Calculate expiration
            let expires_at = token
                .expires_in
                .map(|secs| chrono::Utc::now().timestamp() + secs as i64);

            // Save auth data securely
            let auth_data =
                SecureAuthData::with_oauth(token.access_token, token.refresh_token, expires_at);

            save_auth(&opts.fabric_home, &auth_data, opts.credentials_store_mode)?;

            return Ok(());
        }

        // Check for expected polling errors
        if let Ok(error) = serde_json::from_str::<TokenErrorResponse>(&body) {
            match error.error.as_str() {
                "authorization_pending" => {
                    // Continue polling
                    continue;
                }
                "slow_down" => {
                    // Increase interval
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    continue;
                }
                "expired_token" => {
                    anyhow::bail!("device code expired");
                }
                "access_denied" => {
                    anyhow::bail!("access denied by user");
                }
                _ => {
                    let desc = error.error_description.unwrap_or_default();
                    anyhow::bail!("token error: {} - {}", error.error, desc);
                }
            }
        }

        // Unknown error
        anyhow::bail!("unexpected token response: {status} - {body}");
    }
}

/// Try to open a URL in the default browser.
///
/// # Security
/// - Validates URL is HTTP or HTTPS only
/// - Uses proper escaping to prevent shell injection
/// - Rejects URLs with potentially dangerous characters
fn webbrowser_open(url: &str) -> Result<()> {
    // SECURITY: Parse and validate the URL
    let parsed_url = url::Url::parse(url).context("invalid URL")?;

    // SECURITY: Only allow HTTP and HTTPS URLs
    match parsed_url.scheme() {
        "http" | "https" => {}
        scheme => {
            anyhow::bail!(
                "refusing to open URL with scheme '{scheme}': only http and https are allowed"
            );
        }
    }

    // SECURITY: Reject URLs with embedded credentials
    if !parsed_url.username().is_empty() || parsed_url.password().is_some() {
        anyhow::bail!("refusing to open URL with embedded credentials");
    }

    // SECURITY: Validate there are no shell metacharacters in the URL
    // This is defense in depth since we pass as argument, not through shell
    const DANGEROUS_CHARS: &[char] = &[
        '`', '$', '|', ';', '&', '<', '>', '(', ')', '{', '}', '[', ']', '!', '\n', '\r',
    ];
    if url.chars().any(|c| DANGEROUS_CHARS.contains(&c)) {
        anyhow::bail!("URL contains potentially dangerous characters");
    }

    // Use the validated and normalized URL string
    let safe_url = parsed_url.as_str();

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("--")  // End of options
            .arg(safe_url)
            .spawn()
            .context("failed to open browser")?;
    }

    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(safe_url)
            .spawn()
            .context("failed to open browser")?;
    }

    #[cfg(target_os = "windows")]
    {
        // On Windows, use start with proper escaping
        // The empty string argument after "start" is the window title
        // Using explorer.exe is safer than cmd /c start
        std::process::Command::new("explorer.exe")
            .arg(safe_url)
            .spawn()
            .context("failed to open browser")?;
    }

    Ok(())
}
