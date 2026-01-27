//! Request validation for Slack integration.
//!
//! Implements Slack's request signature verification using HMAC-SHA256.
//! Protects against replay attacks with timestamp validation.

use crate::config::SIGNATURE_TIMESTAMP_TOLERANCE;
use crate::error::{SlackError, SlackResult};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use tracing::{debug, warn};

type HmacSha256 = Hmac<Sha256>;

/// Validates Slack request signatures.
pub struct SignatureValidator {
    signing_secret: String,
    /// Timestamp tolerance in seconds (default: 5 minutes).
    timestamp_tolerance: i64,
}

impl SignatureValidator {
    /// Create a new validator with the signing secret.
    pub fn new(signing_secret: impl Into<String>) -> Self {
        Self {
            signing_secret: signing_secret.into(),
            timestamp_tolerance: SIGNATURE_TIMESTAMP_TOLERANCE,
        }
    }

    /// Set custom timestamp tolerance.
    pub fn with_timestamp_tolerance(mut self, tolerance_secs: i64) -> Self {
        self.timestamp_tolerance = tolerance_secs;
        self
    }

    /// Validate a request signature.
    ///
    /// # Arguments
    /// * `signature` - The `X-Slack-Signature` header value
    /// * `timestamp` - The `X-Slack-Request-Timestamp` header value
    /// * `body` - The raw request body
    ///
    /// # Returns
    /// `Ok(())` if signature is valid, `Err` otherwise.
    pub fn validate(&self, signature: &str, timestamp: &str, body: &[u8]) -> SlackResult<()> {
        // Parse and validate timestamp
        let ts: i64 = timestamp
            .parse()
            .map_err(|_| SlackError::InvalidPayload("Invalid timestamp".to_string()))?;

        // Check timestamp is recent (replay attack protection)
        let now = chrono::Utc::now().timestamp();
        if (now - ts).abs() > self.timestamp_tolerance {
            warn!(
                timestamp = ts,
                now = now,
                tolerance = self.timestamp_tolerance,
                "Request timestamp too old"
            );
            return Err(SlackError::TimestampTooOld);
        }

        // Compute expected signature
        let expected = self.compute_signature(timestamp, body)?;

        // Compare signatures (constant-time comparison)
        let signature_trimmed = signature.strip_prefix("v0=").unwrap_or(signature);

        if !constant_time_compare(signature_trimmed.as_bytes(), expected.as_bytes()) {
            warn!("Request signature validation failed");
            return Err(SlackError::InvalidSignature);
        }

        debug!("Request signature validated successfully");
        Ok(())
    }

    /// Compute the expected signature for a request.
    fn compute_signature(&self, timestamp: &str, body: &[u8]) -> SlackResult<String> {
        // Construct the signature base string
        // Format: v0:timestamp:body
        let sig_base = format!("v0:{}:{}", timestamp, String::from_utf8_lossy(body));

        // Create HMAC-SHA256
        let mut mac = HmacSha256::new_from_slice(self.signing_secret.as_bytes())
            .map_err(|e| SlackError::Internal(format!("HMAC key error: {}", e)))?;

        mac.update(sig_base.as_bytes());

        // Get the result as hex
        let result = mac.finalize();
        let signature = hex::encode(result.into_bytes());

        Ok(signature)
    }
}

/// Constant-time string comparison to prevent timing attacks.
fn constant_time_compare(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }

    let mut result = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        result |= x ^ y;
    }

    result == 0
}

/// Convenience function for one-off validation.
pub fn validate_signature(
    signing_secret: &str,
    signature: &str,
    timestamp: &str,
    body: &[u8],
) -> SlackResult<()> {
    SignatureValidator::new(signing_secret).validate(signature, timestamp, body)
}

/// Extract the user mention from message text.
///
/// Slack mentions look like: `<@U123ABC>` or `<@U123ABC|username>`
pub fn extract_mention_user_id(text: &str) -> Option<&str> {
    let start = text.find("<@")?;
    let end_bracket = text[start..].find('>')? + start;
    let mention = &text[start + 2..end_bracket];

    // Handle format <@U123|username>
    if let Some(pipe_pos) = mention.find('|') {
        Some(&mention[..pipe_pos])
    } else {
        Some(mention)
    }
}

/// Remove mentions from text and return clean prompt.
pub fn extract_prompt_from_mention(text: &str) -> String {
    // Remove all user mentions
    let mut result = String::with_capacity(text.len());
    let mut last_end = 0;

    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '<' && text[i..].starts_with("<@") {
            // Found a mention, skip to closing >
            result.push_str(&text[last_end..i]);

            while let Some((j, ch)) = chars.next() {
                if ch == '>' {
                    last_end = j + 1;
                    break;
                }
            }
        }
    }

    result.push_str(&text[last_end..]);
    result.trim().to_string()
}

/// Validate Slack channel ID format.
pub fn is_valid_channel_id(id: &str) -> bool {
    if id.is_empty() || id.len() < 9 {
        return false;
    }

    // Channel IDs start with C (public), G (private), or D (DM)
    let first_char = id.chars().next().unwrap();
    matches!(first_char, 'C' | 'G' | 'D') && id.chars().skip(1).all(|c| c.is_ascii_alphanumeric())
}

/// Validate Slack user ID format.
pub fn is_valid_user_id(id: &str) -> bool {
    if id.is_empty() || id.len() < 9 {
        return false;
    }

    // User IDs start with U or W
    let first_char = id.chars().next().unwrap();
    matches!(first_char, 'U' | 'W') && id.chars().skip(1).all(|c| c.is_ascii_alphanumeric())
}

/// Validate Slack team ID format.
pub fn is_valid_team_id(id: &str) -> bool {
    if id.is_empty() || id.len() < 9 {
        return false;
    }

    // Team IDs start with T
    id.starts_with('T') && id.chars().skip(1).all(|c| c.is_ascii_alphanumeric())
}

/// Validate that a string looks like a Slack bot token.
pub fn is_valid_bot_token(token: &str) -> bool {
    token.starts_with("xoxb-") && token.len() > 20
}

/// Validate that a string looks like a Slack app token.
pub fn is_valid_app_token(token: &str) -> bool {
    token.starts_with("xapp-") && token.len() > 20
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_mention_user_id() {
        assert_eq!(extract_mention_user_id("<@U123ABC>"), Some("U123ABC"));
        assert_eq!(extract_mention_user_id("<@U123ABC|john>"), Some("U123ABC"));
        assert_eq!(extract_mention_user_id("Hello <@U123> world"), Some("U123"));
        assert_eq!(extract_mention_user_id("No mention here"), None);
    }

    #[test]
    fn test_extract_prompt_from_mention() {
        assert_eq!(
            extract_prompt_from_mention("<@U123> hello world"),
            "hello world"
        );
        assert_eq!(
            extract_prompt_from_mention("Hey <@U123|bot> do this"),
            "Hey  do this"
        );
        assert_eq!(extract_prompt_from_mention("<@U1> <@U2> test"), "test");
    }

    #[test]
    fn test_valid_channel_id() {
        assert!(is_valid_channel_id("C0123456789"));
        assert!(is_valid_channel_id("G0123456789"));
        assert!(is_valid_channel_id("D0123456789"));
        assert!(!is_valid_channel_id("X0123456789"));
        assert!(!is_valid_channel_id("C123"));
        assert!(!is_valid_channel_id(""));
    }

    #[test]
    fn test_valid_user_id() {
        assert!(is_valid_user_id("U0123456789"));
        assert!(is_valid_user_id("W0123456789"));
        assert!(!is_valid_user_id("X0123456789"));
        assert!(!is_valid_user_id("U123"));
    }

    #[test]
    fn test_valid_team_id() {
        assert!(is_valid_team_id("T0123456789"));
        assert!(!is_valid_team_id("X0123456789"));
        assert!(!is_valid_team_id("T123"));
    }

    #[test]
    fn test_valid_bot_token() {
        assert!(is_valid_bot_token("xoxb-12345678901234567890"));
        assert!(!is_valid_bot_token("xoxp-12345678901234567890"));
        assert!(!is_valid_bot_token("xoxb-123"));
    }

    #[test]
    fn test_valid_app_token() {
        assert!(is_valid_app_token("xapp-12345678901234567890"));
        assert!(!is_valid_app_token("xoxb-12345678901234567890"));
        assert!(!is_valid_app_token("xapp-123"));
    }

    #[test]
    fn test_constant_time_compare() {
        assert!(constant_time_compare(b"hello", b"hello"));
        assert!(!constant_time_compare(b"hello", b"world"));
        assert!(!constant_time_compare(b"hello", b"hell"));
    }

    #[test]
    fn test_signature_computation() {
        let validator = SignatureValidator::new("test_secret");
        let sig = validator
            .compute_signature("1234567890", b"test_body")
            .unwrap();
        assert!(!sig.is_empty());
        assert_eq!(sig.len(), 64); // SHA256 hex is 64 chars
    }
}
