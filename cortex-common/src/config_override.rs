//! Configuration override helpers for CLI.

use std::path::PathBuf;

use cortex_protocol::AskForApproval;

/// CLI configuration overrides using raw key=value strings.
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "cli", derive(clap::Args))]
pub struct CliConfigOverrides {
    /// Configuration overrides in the form key=value.
    #[cfg_attr(
        feature = "cli",
        arg(short = 'c', long = "config", value_name = "KEY=VALUE")
    )]
    pub raw_overrides: Vec<String>,
}

impl CliConfigOverrides {
    /// Parse the raw overrides into key-value pairs.
    /// Returns a tuple of (parsed_overrides, warnings).
    pub fn parse_overrides(&self) -> Result<Vec<(String, toml::Value)>, String> {
        self.parse_overrides_with_warnings()
            .map(|(overrides, _)| overrides)
    }

    /// Parse the raw overrides into key-value pairs, with optional warnings.
    /// Returns a tuple of (parsed_overrides, warnings).
    pub fn parse_overrides_with_warnings(
        &self,
    ) -> Result<(Vec<(String, toml::Value)>, Vec<String>), String> {
        let mut result = Vec::new();
        let mut warnings = Vec::new();

        for raw in &self.raw_overrides {
            let parts: Vec<&str> = raw.splitn(2, '=').collect();
            if parts.len() != 2 {
                return Err(format!(
                    "Invalid override format: {raw}. Expected KEY=VALUE"
                ));
            }
            let key = parts[0].trim().to_string();
            let value_str = parts[1].trim();

            // Try to parse as various TOML types
            let value = if value_str.eq_ignore_ascii_case("true") {
                toml::Value::Boolean(true)
            } else if value_str.eq_ignore_ascii_case("false") {
                toml::Value::Boolean(false)
            } else if let Ok(num) = value_str.parse::<i64>() {
                toml::Value::Integer(num)
            } else if let Ok(num) = value_str.parse::<f64>() {
                toml::Value::Float(num)
            } else {
                toml::Value::String(value_str.to_string())
            };

            // Validate model name if this is a model override
            if key == "model" {
                if let Some(warning) = validate_model_name(value_str) {
                    warnings.push(warning);
                }
            }

            result.push((key, value));
        }
        Ok((result, warnings))
    }
}

/// Validate a model name and return a warning if it doesn't match known models.
fn validate_model_name(model: &str) -> Option<String> {
    use crate::model_presets::{MODEL_ALIASES, MODEL_PRESETS};

    // Check if it's a known alias
    if MODEL_ALIASES
        .iter()
        .any(|a| a.alias.eq_ignore_ascii_case(model))
    {
        return None;
    }

    // Check if it's a known model ID
    if MODEL_PRESETS.iter().any(|p| p.id == model) {
        return None;
    }

    // Check if it looks like a provider/model format (e.g., "openai/gpt-4")
    if model.contains('/') {
        // Allow custom provider/model combinations without warning
        return None;
    }

    // Unknown model - generate warning with suggestions
    let model_lower = model.to_lowercase();
    let suggestions: Vec<&str> = MODEL_PRESETS
        .iter()
        .filter(|p| p.id.to_lowercase().contains(&model_lower))
        .take(3)
        .map(|p| p.id)
        .collect();

    let suggestion_text = if !suggestions.is_empty() {
        format!(" Did you mean: {}?", suggestions.join(", "))
    } else {
        String::new()
    };

    Some(format!(
        "Warning: Model '{}' is not a recognized model name.{}",
        model, suggestion_text
    ))
}

/// CLI configuration overrides.
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "cli", derive(clap::Args))]
pub struct ConfigOverride {
    /// Model to use (overrides config file)
    #[cfg_attr(feature = "cli", arg(short, long))]
    pub model: Option<String>,

    /// Model provider (openai, anthropic, etc.)
    #[cfg_attr(feature = "cli", arg(long))]
    pub provider: Option<String>,

    /// Working directory
    #[cfg_attr(feature = "cli", arg(short = 'C', long))]
    pub cwd: Option<PathBuf>,

    /// Full-auto mode (no approval prompts)
    #[cfg_attr(feature = "cli", arg(long))]
    pub full_auto: bool,

    /// Additional writable roots for sandbox
    #[cfg_attr(feature = "cli", arg(long = "writable-root"))]
    pub writable_roots: Vec<PathBuf>,

    /// Disable sandbox entirely (dangerous!)
    #[cfg_attr(feature = "cli", arg(long))]
    pub no_sandbox: bool,
}

impl ConfigOverride {
    /// Get approval policy based on flags.
    pub fn approval_policy(&self) -> Option<AskForApproval> {
        if self.full_auto {
            Some(AskForApproval::Never)
        } else {
            None
        }
    }
}
