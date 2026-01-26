//! OAuth login flow with local HTTP callback server.
//!
//! This module provides a complete OAuth login flow that:
//! 1. Starts a local HTTP server to receive the callback
//! 2. Opens the browser for user authentication
//! 3. Receives the authorization code via callback
//! 4. Exchanges the code for tokens

use anyhow::{Context, Result, anyhow, bail};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use tracing::{debug, error, info, warn};
use url::Url;

use crate::oauth::{OAuthConfig, OAuthTokens, exchange_code_for_tokens, start_oauth_flow};

/// Default port range for the callback server.
const DEFAULT_PORT_START: u16 = 9876;
const DEFAULT_PORT_END: u16 = 9900;

/// Timeout for waiting for the OAuth callback.
const CALLBACK_TIMEOUT_SECS: u64 = 300; // 5 minutes

/// Result of parsing an OAuth callback.
#[derive(Debug)]
struct CallbackResult {
    code: String,
    state: String,
}

/// Performs a complete OAuth login flow.
///
/// This function:
/// 1. Finds an available port and starts a local HTTP server
/// 2. Initiates the OAuth flow with PKCE
/// 3. Opens the browser for user authentication
/// 4. Waits for the callback with the authorization code
/// 5. Exchanges the code for tokens
///
/// # Arguments
/// * `config` - OAuth configuration (redirect_uri will be updated with actual port)
/// * `open_browser` - Whether to automatically open the browser
///
/// # Returns
/// The OAuth tokens on successful authentication.
pub async fn perform_oauth_login(config: &OAuthConfig, open_browser: bool) -> Result<OAuthTokens> {
    // Find available port and create callback URL
    let (listener, port) = find_available_port(DEFAULT_PORT_START, DEFAULT_PORT_END)
        .context("Failed to find available port for OAuth callback")?;

    let callback_url = format!("http://localhost:{}/callback", port);
    debug!("OAuth callback URL: {}", callback_url);

    // Create config with actual callback URL
    let mut config = config.clone();
    config.redirect_uri = callback_url;

    // Start OAuth flow with PKCE
    let flow_state = start_oauth_flow(&config)?;
    let expected_state = flow_state.csrf_token.secret().to_string();

    info!("Starting OAuth authentication flow");
    info!("Authorization URL: {}", flow_state.auth_url);

    // Open browser if requested
    if open_browser {
        match webbrowser::open(&flow_state.auth_url) {
            Ok(_) => {
                info!("Opened browser for authentication");
            }
            Err(e) => {
                warn!(
                    "Failed to open browser: {}. Please open the URL manually.",
                    e
                );
                println!("\nPlease open the following URL in your browser to authenticate:");
                println!("{}\n", flow_state.auth_url);
            }
        }
    } else {
        println!("\nPlease open the following URL in your browser to authenticate:");
        println!("{}\n", flow_state.auth_url);
    }

    // Wait for callback
    let callback_result = wait_for_callback(listener, Duration::from_secs(CALLBACK_TIMEOUT_SECS))
        .context("Failed to receive OAuth callback")?;

    // Verify state to prevent CSRF
    if callback_result.state != expected_state {
        bail!("OAuth state mismatch - possible CSRF attack");
    }

    debug!("Received valid authorization code");

    // Exchange code for tokens
    let tokens = exchange_code_for_tokens(&config, &callback_result.code, flow_state.code_verifier)
        .await
        .context("Failed to exchange authorization code for tokens")?;

    info!("OAuth authentication successful");

    Ok(tokens)
}

/// Finds an available port in the given range and creates a TCP listener.
fn find_available_port(start: u16, end: u16) -> Result<(TcpListener, u16)> {
    for port in start..=end {
        match TcpListener::bind(format!("127.0.0.1:{}", port)) {
            Ok(listener) => {
                debug!("Found available port: {}", port);
                return Ok((listener, port));
            }
            Err(_) => continue,
        }
    }
    bail!("No available ports in range {}-{}", start, end)
}

/// Waits for the OAuth callback on the given listener.
fn wait_for_callback(listener: TcpListener, timeout: Duration) -> Result<CallbackResult> {
    // Set socket timeout
    listener
        .set_nonblocking(false)
        .context("Failed to set listener to blocking mode")?;

    // Use a channel to communicate between threads
    let (tx, rx) = mpsc::channel();

    // Spawn a thread to handle the callback
    let handle = thread::spawn(move || -> Result<CallbackResult> {
        // Accept connection with timeout simulation via socket timeout
        let (mut stream, addr) = listener.accept().context("Failed to accept connection")?;

        debug!("Received connection from {}", addr);

        // Set read timeout
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .context("Failed to set read timeout")?;

        // Read request
        let mut buffer = [0u8; 4096];
        let bytes_read = stream.read(&mut buffer).context("Failed to read request")?;

        let request = String::from_utf8_lossy(&buffer[..bytes_read]);
        debug!("Received request: {}", request.lines().next().unwrap_or(""));

        // Parse the request
        let result = parse_callback_request(&request)?;

        // Send success response
        let response = create_success_response();
        stream
            .write_all(response.as_bytes())
            .context("Failed to send response")?;
        stream.flush().context("Failed to flush response")?;

        Ok(result)
    });

    // Wait for result with timeout
    match rx.recv_timeout(timeout) {
        Ok(result) => result,
        Err(mpsc::RecvTimeoutError::Timeout) => {
            drop(handle);
            bail!("OAuth callback timeout - authentication took too long")
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            // Thread finished, get result
            handle
                .join()
                .map_err(|_| anyhow!("OAuth callback thread panicked"))?
        }
    }
}

/// Parses the OAuth callback request to extract code and state.
fn parse_callback_request(request: &str) -> Result<CallbackResult> {
    // Get the request line
    let request_line = request
        .lines()
        .next()
        .ok_or_else(|| anyhow!("Empty request"))?;

    // Parse the path
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        bail!("Invalid HTTP request");
    }

    let path = parts[1];

    // Parse URL to extract query parameters
    let url =
        Url::parse(&format!("http://localhost{}", path)).context("Failed to parse callback URL")?;

    // Check for error response
    if let Some(error) = url.query_pairs().find(|(k, _)| k == "error") {
        let error_desc = url
            .query_pairs()
            .find(|(k, _)| k == "error_description")
            .map(|(_, v)| v.to_string())
            .unwrap_or_default();

        bail!("OAuth error: {} - {}", error.1, error_desc);
    }

    // Extract code and state
    let code = url
        .query_pairs()
        .find(|(k, _)| k == "code")
        .map(|(_, v)| v.to_string())
        .ok_or_else(|| anyhow!("Missing authorization code in callback"))?;

    let state = url
        .query_pairs()
        .find(|(k, _)| k == "state")
        .map(|(_, v)| v.to_string())
        .ok_or_else(|| anyhow!("Missing state in callback"))?;

    Ok(CallbackResult { code, state })
}

/// Creates an HTTP success response with a user-friendly HTML page.
fn create_success_response() -> String {
    let html = r#"<!DOCTYPE html>
<html>
<head>
    <title>Authentication Successful</title>
    <style>
        body {
            font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Oxygen, Ubuntu, sans-serif;
            display: flex;
            justify-content: center;
            align-items: center;
            height: 100vh;
            margin: 0;
            background: linear-gradient(135deg, #667eea 0%, #764ba2 100%);
        }
        .container {
            text-align: center;
            background: white;
            padding: 60px;
            border-radius: 16px;
            box-shadow: 0 20px 40px rgba(0,0,0,0.2);
        }
        .checkmark {
            width: 80px;
            height: 80px;
            border-radius: 50%;
            background: #4CAF50;
            display: flex;
            justify-content: center;
            align-items: center;
            margin: 0 auto 24px;
        }
        .checkmark svg {
            width: 40px;
            height: 40px;
            fill: white;
        }
        h1 {
            color: #333;
            margin: 0 0 16px;
            font-size: 28px;
        }
        p {
            color: #666;
            margin: 0;
            font-size: 16px;
        }
    </style>
</head>
<body>
    <div class="container">
        <div class="checkmark">
            <svg viewBox="0 0 24 24">
                <path d="M9 16.17L4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z"/>
            </svg>
        </div>
        <h1>Authentication Successful!</h1>
        <p>You can close this window and return to Cortex CLI.</p>
    </div>
</body>
</html>"#;

    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        html.len(),
        html
    )
}

/// Creates an HTTP error response.
fn create_error_response(message: &str) -> String {
    let html = format!(
        r#"<!DOCTYPE html>
<html>
<head>
    <title>Authentication Failed</title>
    <style>
        body {{
            font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
            display: flex;
            justify-content: center;
            align-items: center;
            height: 100vh;
            margin: 0;
            background: #f5f5f5;
        }}
        .container {{
            text-align: center;
            background: white;
            padding: 60px;
            border-radius: 16px;
            box-shadow: 0 10px 20px rgba(0,0,0,0.1);
        }}
        h1 {{
            color: #d32f2f;
            margin: 0 0 16px;
        }}
        p {{
            color: #666;
            margin: 0;
        }}
    </style>
</head>
<body>
    <div class="container">
        <h1>Authentication Failed</h1>
        <p>{}</p>
    </div>
</body>
</html>"#,
        message
    );

    format!(
        "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        html.len(),
        html
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_find_available_port() {
        let result = find_available_port(49152, 49160);
        assert!(result.is_ok());
        let (listener, port) = result.unwrap();
        assert!(port >= 49152 && port <= 49160);
        drop(listener);
    }

    #[test]
    fn test_parse_callback_request_success() {
        let request = "GET /callback?code=abc123&state=xyz789 HTTP/1.1\r\nHost: localhost\r\n\r\n";
        let result = parse_callback_request(request);
        assert!(result.is_ok());
        let callback = result.unwrap();
        assert_eq!(callback.code, "abc123");
        assert_eq!(callback.state, "xyz789");
    }

    #[test]
    fn test_parse_callback_request_with_error() {
        let request =
            "GET /callback?error=access_denied&error_description=User%20denied HTTP/1.1\r\n\r\n";
        let result = parse_callback_request(request);
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("access_denied"));
    }

    #[test]
    fn test_parse_callback_request_missing_code() {
        let request = "GET /callback?state=xyz789 HTTP/1.1\r\n\r\n";
        let result = parse_callback_request(request);
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("Missing authorization code"));
    }

    #[test]
    fn test_create_success_response() {
        let response = create_success_response();
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("Authentication Successful"));
    }

    #[test]
    fn test_create_error_response() {
        let response = create_error_response("Test error message");
        assert!(response.starts_with("HTTP/1.1 400 Bad Request"));
        assert!(response.contains("Test error message"));
    }
}
