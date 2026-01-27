//! Models command - list available AI models.
//!
//! Provides functionality to list all available models, grouped by provider,
//! with their capabilities (vision, tools, etc.).

use anyhow::Result;
use clap::Parser;

/// Models CLI.
#[derive(Debug, Parser)]
pub struct ModelsCli {
    #[command(subcommand)]
    pub subcommand: Option<ModelsSubcommand>,

    /// Filter by provider name
    #[arg(value_name = "PROVIDER")]
    pub provider: Option<String>,

    /// Output as JSON
    #[arg(long)]
    pub json: bool,
}

/// Models subcommands.
#[derive(Debug, clap::Subcommand)]
pub enum ModelsSubcommand {
    /// List all available models
    List(ListModelsArgs),
}

/// Arguments for list command.
#[derive(Debug, Parser)]
pub struct ListModelsArgs {
    /// Filter by provider name
    #[arg(value_name = "PROVIDER")]
    pub provider: Option<String>,

    /// Output as JSON
    #[arg(long)]
    pub json: bool,

    /// Filter by capability (vision, tools, streaming, json_mode).
    /// Use 'no-' prefix to filter for models without a capability (e.g., no-vision).
    #[arg(long = "capabilities", value_name = "CAPABILITY")]
    pub capabilities: Option<String>,
}

/// Model information for display.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub provider: String,
    pub capabilities: ModelCapabilities,
    /// Input cost per million tokens (USD). Null for local/free models.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_cost_per_million: Option<f64>,
    /// Output cost per million tokens (USD). Null for local/free models.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_cost_per_million: Option<f64>,
}

/// Model capabilities.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct ModelCapabilities {
    pub vision: bool,
    pub tools: bool,
    pub streaming: bool,
    pub json_mode: bool,
}

impl ModelsCli {
    /// Run the models command.
    pub async fn run(self) -> Result<()> {
        match self.subcommand {
            Some(ModelsSubcommand::List(args)) => {
                run_list(args.provider, args.json, args.capabilities).await
            }
            None => {
                // Default: list models with optional provider filter
                run_list(self.provider, self.json, None).await
            }
        }
    }
}

/// Get all available models.
fn get_available_models() -> Vec<ModelInfo> {
    vec![
        // Anthropic models
        ModelInfo {
            id: "anthropic/claude-sonnet-4-20250514".to_string(),
            name: "Claude Sonnet 4".to_string(),
            provider: "anthropic".to_string(),
            capabilities: ModelCapabilities {
                vision: true,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(3.0),
            output_cost_per_million: Some(15.0),
        },
        ModelInfo {
            id: "anthropic/claude-opus-4-20250514".to_string(),
            name: "Claude Opus 4".to_string(),
            provider: "anthropic".to_string(),
            capabilities: ModelCapabilities {
                vision: true,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(15.0),
            output_cost_per_million: Some(75.0),
        },
        ModelInfo {
            id: "anthropic/claude-3-5-sonnet-20241022".to_string(),
            name: "Claude 3.5 Sonnet".to_string(),
            provider: "anthropic".to_string(),
            capabilities: ModelCapabilities {
                vision: true,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(3.0),
            output_cost_per_million: Some(15.0),
        },
        ModelInfo {
            id: "anthropic/claude-3-5-haiku-20241022".to_string(),
            name: "Claude 3.5 Haiku".to_string(),
            provider: "anthropic".to_string(),
            capabilities: ModelCapabilities {
                vision: true,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(0.80),
            output_cost_per_million: Some(4.0),
        },
        // OpenAI models
        ModelInfo {
            id: "openai/gpt-4o".to_string(),
            name: "GPT-4o".to_string(),
            provider: "openai".to_string(),
            capabilities: ModelCapabilities {
                vision: true,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(2.50),
            output_cost_per_million: Some(10.0),
        },
        ModelInfo {
            id: "openai/gpt-4o-mini".to_string(),
            name: "GPT-4o Mini".to_string(),
            provider: "openai".to_string(),
            capabilities: ModelCapabilities {
                vision: true,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(0.15),
            output_cost_per_million: Some(0.60),
        },
        ModelInfo {
            id: "openai/o1".to_string(),
            name: "O1".to_string(),
            provider: "openai".to_string(),
            capabilities: ModelCapabilities {
                vision: true,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(15.0),
            output_cost_per_million: Some(60.0),
        },
        ModelInfo {
            id: "openai/o1-mini".to_string(),
            name: "O1 Mini".to_string(),
            provider: "openai".to_string(),
            capabilities: ModelCapabilities {
                vision: false,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(3.0),
            output_cost_per_million: Some(12.0),
        },
        ModelInfo {
            id: "openai/o3-mini".to_string(),
            name: "O3 Mini".to_string(),
            provider: "openai".to_string(),
            capabilities: ModelCapabilities {
                vision: false,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(1.10),
            output_cost_per_million: Some(4.40),
        },
        // Google models
        ModelInfo {
            id: "google/gemini-2.0-flash".to_string(),
            name: "Gemini 2.0 Flash".to_string(),
            provider: "google".to_string(),
            capabilities: ModelCapabilities {
                vision: true,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(0.075),
            output_cost_per_million: Some(0.30),
        },
        ModelInfo {
            id: "google/gemini-2.0-flash-thinking".to_string(),
            name: "Gemini 2.0 Flash Thinking".to_string(),
            provider: "google".to_string(),
            capabilities: ModelCapabilities {
                vision: true,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(0.075),
            output_cost_per_million: Some(0.30),
        },
        ModelInfo {
            id: "google/gemini-1.5-pro".to_string(),
            name: "Gemini 1.5 Pro".to_string(),
            provider: "google".to_string(),
            capabilities: ModelCapabilities {
                vision: true,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(1.25),
            output_cost_per_million: Some(5.0),
        },
        // Groq models
        ModelInfo {
            id: "groq/llama-3.3-70b-versatile".to_string(),
            name: "Llama 3.3 70B".to_string(),
            provider: "groq".to_string(),
            capabilities: ModelCapabilities {
                vision: false,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(0.59),
            output_cost_per_million: Some(0.79),
        },
        ModelInfo {
            id: "groq/llama-3.1-8b-instant".to_string(),
            name: "Llama 3.1 8B".to_string(),
            provider: "groq".to_string(),
            capabilities: ModelCapabilities {
                vision: false,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(0.05),
            output_cost_per_million: Some(0.08),
        },
        // Mistral models
        ModelInfo {
            id: "mistral/mistral-large-latest".to_string(),
            name: "Mistral Large".to_string(),
            provider: "mistral".to_string(),
            capabilities: ModelCapabilities {
                vision: false,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(2.0),
            output_cost_per_million: Some(6.0),
        },
        ModelInfo {
            id: "mistral/codestral-latest".to_string(),
            name: "Codestral".to_string(),
            provider: "mistral".to_string(),
            capabilities: ModelCapabilities {
                vision: false,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(0.20),
            output_cost_per_million: Some(0.60),
        },
        // xAI models
        ModelInfo {
            id: "xai/grok-2".to_string(),
            name: "Grok 2".to_string(),
            provider: "xai".to_string(),
            capabilities: ModelCapabilities {
                vision: true,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(2.0),
            output_cost_per_million: Some(10.0),
        },
        // DeepSeek models
        ModelInfo {
            id: "deepseek/deepseek-chat".to_string(),
            name: "DeepSeek Chat".to_string(),
            provider: "deepseek".to_string(),
            capabilities: ModelCapabilities {
                vision: false,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(0.14),
            output_cost_per_million: Some(0.28),
        },
        ModelInfo {
            id: "deepseek/deepseek-reasoner".to_string(),
            name: "DeepSeek Reasoner".to_string(),
            provider: "deepseek".to_string(),
            capabilities: ModelCapabilities {
                vision: false,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: Some(0.55),
            output_cost_per_million: Some(2.19),
        },
        // Local/OSS models (Ollama) - no API cost, run locally
        ModelInfo {
            id: "ollama/qwen2.5-coder:32b".to_string(),
            name: "Qwen 2.5 Coder 32B".to_string(),
            provider: "ollama".to_string(),
            capabilities: ModelCapabilities {
                vision: false,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: None, // Local model, no API cost
            output_cost_per_million: None,
        },
        ModelInfo {
            id: "ollama/llama3.3:70b".to_string(),
            name: "Llama 3.3 70B".to_string(),
            provider: "ollama".to_string(),
            capabilities: ModelCapabilities {
                vision: false,
                tools: true,
                streaming: true,
                json_mode: true,
            },
            input_cost_per_million: None, // Local model, no API cost
            output_cost_per_million: None,
        },
    ]
}

/// Parse a capability filter string and return (capability_name, should_have_capability).
///
/// Examples:
/// - "vision" -> ("vision", true) - models WITH vision
/// - "no-vision" -> ("vision", false) - models WITHOUT vision
fn parse_capability_filter(filter: &str) -> Option<(String, bool)> {
    let filter = filter.trim().to_lowercase();

    // Handle "no-" prefix for negation
    if let Some(cap) = filter.strip_prefix("no-") {
        match cap {
            "vision" | "tools" | "streaming" | "json_mode" | "json-mode" => {
                Some((cap.to_string(), false))
            }
            _ => None,
        }
    } else {
        match filter.as_str() {
            "vision" | "tools" | "streaming" | "json_mode" | "json-mode" => {
                Some((filter.clone(), true))
            }
            _ => None,
        }
    }
}

/// Check if a model matches a capability filter.
fn model_matches_capability(model: &ModelInfo, capability: &str, should_have: bool) -> bool {
    let has_capability = match capability {
        "vision" => model.capabilities.vision,
        "tools" => model.capabilities.tools,
        "streaming" => model.capabilities.streaming,
        "json_mode" | "json-mode" => model.capabilities.json_mode,
        _ => return true, // Unknown capability, don't filter
    };

    // Match if the model's capability status matches what we want
    has_capability == should_have
}

async fn run_list(
    provider_filter: Option<String>,
    json: bool,
    capabilities_filter: Option<String>,
) -> Result<()> {
    let models = get_available_models();

    // Filter by provider if specified
    let mut filtered: Vec<_> = if let Some(ref provider) = provider_filter {
        let provider_lower = provider.to_lowercase();
        models
            .into_iter()
            .filter(|m| m.provider.to_lowercase().contains(&provider_lower))
            .collect()
    } else {
        models
    };

    // Filter by capabilities if specified
    if let Some(ref cap_filter) = capabilities_filter {
        if let Some((capability, should_have)) = parse_capability_filter(cap_filter) {
            filtered.retain(|m| model_matches_capability(m, &capability, should_have));
        } else {
            eprintln!(
                "Warning: Unknown capability '{}'. Valid options: vision, tools, streaming, json_mode",
                cap_filter
            );
            eprintln!(
                "Use 'no-' prefix to filter for models WITHOUT a capability (e.g., no-vision)"
            );
        }
    }

    if json {
        let json_output = serde_json::to_string_pretty(&filtered)?;
        println!("{json_output}");
        return Ok(());
    }

    if filtered.is_empty() {
        if let Some(provider) = provider_filter {
            println!("No models found for provider '{provider}'.");
        } else {
            println!("No models available.");
        }
        return Ok(());
    }

    // Group by provider
    let mut by_provider: std::collections::BTreeMap<String, Vec<&ModelInfo>> =
        std::collections::BTreeMap::new();

    for model in &filtered {
        by_provider
            .entry(model.provider.clone())
            .or_default()
            .push(model);
    }

    // Print header
    println!("Available Models:");
    println!("{}", "=".repeat(80));

    for (provider, models) in by_provider {
        println!("\n{} ({} models)", provider, models.len());
        println!("{}", "-".repeat(40));
        println!(
            "{:<35} {:^6} {:^6} {:^8} {:^6}",
            "Model ID", "Vision", "Tools", "Stream", "JSON"
        );
        println!("{}", "-".repeat(70));

        for model in models {
            let vision = if model.capabilities.vision {
                "✓"
            } else {
                "-"
            };
            let tools = if model.capabilities.tools { "✓" } else { "-" };
            let streaming = if model.capabilities.streaming {
                "✓"
            } else {
                "-"
            };
            let json_mode = if model.capabilities.json_mode {
                "✓"
            } else {
                "-"
            };

            println!(
                "{:<35} {:^6} {:^6} {:^8} {:^6}",
                model.id, vision, tools, streaming, json_mode
            );
        }
    }

    println!();
    println!("Use `cortex --model <model-id>` to use a specific model.");

    Ok(())
}
