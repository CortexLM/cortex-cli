//! Model presets and provider information.

/// Default model for Cortex (must match API model ID).
pub const DEFAULT_MODEL: &str = "claude-opus-4-5-20251101";

/// Default provider ID.
pub const DEFAULT_PROVIDER: &str = "cortex";

/// Default models for Cortex provider.
pub const DEFAULT_MODELS: &[&str] = &["claude-opus-4-5-20251101"];

/// Model preset information.
#[derive(Debug, Clone)]
pub struct ModelPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub provider: &'static str,
    pub context_window: i64,
    pub supports_vision: bool,
    pub supports_tools: bool,
    pub supports_reasoning: bool,
}

/// Available model presets.
pub const MODEL_PRESETS: &[ModelPreset] = &[
    ModelPreset {
        id: "gpt-4o",
        name: "GPT-4o",
        provider: "openai",
        context_window: 128_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "gpt-4o-mini",
        name: "GPT-4o Mini",
        provider: "openai",
        context_window: 128_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "o1",
        name: "o1",
        provider: "openai",
        context_window: 200_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: true,
    },
    ModelPreset {
        id: "o1-mini",
        name: "o1-mini",
        provider: "openai",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: true,
    },
    ModelPreset {
        id: "claude-3-5-sonnet",
        name: "Claude 3.5 Sonnet",
        provider: "anthropic",
        context_window: 200_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "claude-3-opus",
        name: "Claude 3 Opus",
        provider: "anthropic",
        context_window: 200_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    // Google Gemini models
    ModelPreset {
        id: "gemini-2.0-flash-exp",
        name: "Gemini 2.0 Flash (Experimental)",
        provider: "google",
        context_window: 1_048_576,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "gemini-2.0-flash",
        name: "Gemini 2.0 Flash",
        provider: "google",
        context_window: 1_048_576,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "gemini-1.5-pro",
        name: "Gemini 1.5 Pro",
        provider: "google",
        context_window: 2_097_152,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "gemini-1.5-flash",
        name: "Gemini 1.5 Flash",
        provider: "google",
        context_window: 1_048_576,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "gemini-1.5-flash-8b",
        name: "Gemini 1.5 Flash 8B",
        provider: "google",
        context_window: 1_048_576,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    // Mistral AI models
    ModelPreset {
        id: "mistral-large-latest",
        name: "Mistral Large",
        provider: "mistral",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "mistral-medium-latest",
        name: "Mistral Medium",
        provider: "mistral",
        context_window: 32_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "mistral-small-latest",
        name: "Mistral Small",
        provider: "mistral",
        context_window: 32_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "codestral-latest",
        name: "Codestral",
        provider: "mistral",
        context_window: 32_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "open-mixtral-8x22b",
        name: "Mixtral 8x22B",
        provider: "mistral",
        context_window: 64_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "open-mistral-7b",
        name: "Mistral 7B",
        provider: "mistral",
        context_window: 32_000,
        supports_vision: false,
        supports_tools: false,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "pixtral-large-latest",
        name: "Pixtral Large",
        provider: "mistral",
        context_window: 128_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    // Groq models (ultra-fast inference)
    ModelPreset {
        id: "llama-3.3-70b-versatile",
        name: "Llama 3.3 70B",
        provider: "groq",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "llama-3.1-70b-versatile",
        name: "Llama 3.1 70B",
        provider: "groq",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "llama-3.1-8b-instant",
        name: "Llama 3.1 8B Instant",
        provider: "groq",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "llama3-70b-8192",
        name: "Llama 3 70B",
        provider: "groq",
        context_window: 8_192,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "llama3-8b-8192",
        name: "Llama 3 8B",
        provider: "groq",
        context_window: 8_192,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "mixtral-8x7b-32768",
        name: "Mixtral 8x7B",
        provider: "groq",
        context_window: 32_768,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "gemma2-9b-it",
        name: "Gemma 2 9B IT",
        provider: "groq",
        context_window: 8_192,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    // Cerebras models (ultra-fast inference on Wafer-Scale Engine)
    // Cerebras is the fastest inference provider in the industry
    ModelPreset {
        id: "llama3.1-8b",
        name: "Llama 3.1 8B (Cerebras - Ultra Fast)",
        provider: "cerebras",
        context_window: 8_192,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "llama3.1-70b",
        name: "Llama 3.1 70B (Cerebras - Fast)",
        provider: "cerebras",
        context_window: 8_192,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "llama-3.3-70b",
        name: "Llama 3.3 70B (Cerebras - Latest)",
        provider: "cerebras",
        context_window: 8_192,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    // xAI (Grok) models
    ModelPreset {
        id: "grok-2",
        name: "Grok 2",
        provider: "xai",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "grok-2-mini",
        name: "Grok 2 Mini",
        provider: "xai",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "grok-beta",
        name: "Grok Beta",
        provider: "xai",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "grok-vision-beta",
        name: "Grok Vision Beta",
        provider: "xai",
        context_window: 8_000,
        supports_vision: true,
        supports_tools: false,
        supports_reasoning: false,
    },
    // GitHub Copilot models (via Copilot subscription)
    ModelPreset {
        id: "copilot/gpt-4o",
        name: "GPT-4o (via Copilot)",
        provider: "github-copilot",
        context_window: 128_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "copilot/gpt-4o-mini",
        name: "GPT-4o Mini (via Copilot)",
        provider: "github-copilot",
        context_window: 128_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "copilot/claude-3.5-sonnet",
        name: "Claude 3.5 Sonnet (via Copilot)",
        provider: "github-copilot",
        context_window: 200_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "copilot/o1-preview",
        name: "o1-preview (via Copilot)",
        provider: "github-copilot",
        context_window: 200_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: true,
    },
    ModelPreset {
        id: "copilot/o1-mini",
        name: "o1-mini (via Copilot)",
        provider: "github-copilot",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: true,
    },
    // Amazon Bedrock models (via AWS)
    ModelPreset {
        id: "anthropic.claude-3-5-sonnet-20241022-v2:0",
        name: "Claude 3.5 Sonnet v2 (Bedrock)",
        provider: "bedrock",
        context_window: 200_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "anthropic.claude-3-5-haiku-20241022-v1:0",
        name: "Claude 3.5 Haiku (Bedrock)",
        provider: "bedrock",
        context_window: 200_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "anthropic.claude-3-opus-20240229-v1:0",
        name: "Claude 3 Opus (Bedrock)",
        provider: "bedrock",
        context_window: 200_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "anthropic.claude-3-sonnet-20240229-v1:0",
        name: "Claude 3 Sonnet (Bedrock)",
        provider: "bedrock",
        context_window: 200_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "anthropic.claude-3-haiku-20240307-v1:0",
        name: "Claude 3 Haiku (Bedrock)",
        provider: "bedrock",
        context_window: 200_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "meta.llama3-1-70b-instruct-v1:0",
        name: "Llama 3.1 70B (Bedrock)",
        provider: "bedrock",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "meta.llama3-1-8b-instruct-v1:0",
        name: "Llama 3.1 8B (Bedrock)",
        provider: "bedrock",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "amazon.titan-text-premier-v1:0",
        name: "Titan Text Premier (Bedrock)",
        provider: "bedrock",
        context_window: 32_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "amazon.titan-text-express-v1",
        name: "Titan Text Express (Bedrock)",
        provider: "bedrock",
        context_window: 8_000,
        supports_vision: false,
        supports_tools: false,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "mistral.mistral-large-2407-v1:0",
        name: "Mistral Large (Bedrock)",
        provider: "bedrock",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    // Together AI models
    ModelPreset {
        id: "meta-llama/Llama-3.3-70B-Instruct-Turbo",
        name: "Llama 3.3 70B Instruct Turbo",
        provider: "together",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "meta-llama/Llama-3.1-405B-Instruct-Turbo",
        name: "Llama 3.1 405B Instruct Turbo",
        provider: "together",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "mistralai/Mixtral-8x22B-Instruct-v0.1",
        name: "Mixtral 8x22B Instruct v0.1",
        provider: "together",
        context_window: 65_536,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "Qwen/Qwen2.5-72B-Instruct-Turbo",
        name: "Qwen 2.5 72B Instruct Turbo",
        provider: "together",
        context_window: 32_768,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "deepseek-ai/DeepSeek-V3",
        name: "DeepSeek V3",
        provider: "together",
        context_window: 65_536,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "google/gemma-2-27b-it",
        name: "Gemma 2 27B IT",
        provider: "together",
        context_window: 8_192,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    // DeepInfra models (serverless GPU inference)
    ModelPreset {
        id: "deepinfra/meta-llama/Meta-Llama-3.1-405B-Instruct",
        name: "Llama 3.1 405B Instruct (DeepInfra)",
        provider: "deepinfra",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "deepinfra/meta-llama/Meta-Llama-3.1-70B-Instruct",
        name: "Llama 3.1 70B Instruct (DeepInfra)",
        provider: "deepinfra",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "deepinfra/mistralai/Mixtral-8x22B-Instruct-v0.1",
        name: "Mixtral 8x22B Instruct (DeepInfra)",
        provider: "deepinfra",
        context_window: 65_536,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "deepinfra/microsoft/WizardLM-2-8x22B",
        name: "WizardLM 2 8x22B (DeepInfra)",
        provider: "deepinfra",
        context_window: 65_536,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "deepinfra/Qwen/Qwen2.5-72B-Instruct",
        name: "Qwen 2.5 72B Instruct (DeepInfra)",
        provider: "deepinfra",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    // DeepSeek models (direct API access)
    ModelPreset {
        id: "deepseek-chat",
        name: "DeepSeek-V3",
        provider: "deepseek",
        context_window: 64_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "deepseek-coder",
        name: "DeepSeek-Coder",
        provider: "deepseek",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "deepseek-reasoner",
        name: "DeepSeek-R1",
        provider: "deepseek",
        context_window: 64_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: true,
    },
    // Perplexity AI models (search-augmented)
    // Online models (with web search and citations)
    ModelPreset {
        id: "llama-3.1-sonar-small-128k-online",
        name: "Sonar Small Online (8B)",
        provider: "perplexity",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: false,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "llama-3.1-sonar-large-128k-online",
        name: "Sonar Large Online (70B)",
        provider: "perplexity",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: false,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "llama-3.1-sonar-huge-128k-online",
        name: "Sonar Huge Online (405B)",
        provider: "perplexity",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: false,
        supports_reasoning: false,
    },
    // Chat models (offline, no web search)
    ModelPreset {
        id: "llama-3.1-sonar-small-128k-chat",
        name: "Sonar Small Chat (8B)",
        provider: "perplexity",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: false,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "llama-3.1-sonar-large-128k-chat",
        name: "Sonar Large Chat (70B)",
        provider: "perplexity",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: false,
        supports_reasoning: false,
    },
    // Cortex models (200+ models via unified API)
    // These are the most popular models accessible through OpenRouter
    // DEFAULT MODELS
    ModelPreset {
        id: "anthropic/claude-opus-4.5",
        name: "Claude Opus 4.5 (via Cortex) - DEFAULT",
        provider: "cortex",
        context_window: 200_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: true,
    },
    ModelPreset {
        id: "anthropic/claude-haiku-4.5",
        name: "Claude Haiku 4.5 (via Cortex) - DEFAULT",
        provider: "cortex",
        context_window: 200_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "openai/gpt-5.2-codex",
        name: "GPT-5.2 Codex (via Cortex) - DEFAULT",
        provider: "cortex",
        context_window: 256_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: true,
    },
    // Other Cortex models
    ModelPreset {
        id: "openai/gpt-4o",
        name: "GPT-4o (via Cortex)",
        provider: "cortex",
        context_window: 128_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "openai/gpt-4o-mini",
        name: "GPT-4o Mini (via Cortex)",
        provider: "cortex",
        context_window: 128_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "anthropic/claude-3.5-sonnet",
        name: "Claude 3.5 Sonnet (via Cortex)",
        provider: "cortex",
        context_window: 200_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "anthropic/claude-3-opus",
        name: "Claude 3 Opus (via Cortex)",
        provider: "cortex",
        context_window: 200_000,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "google/gemini-pro-1.5",
        name: "Gemini 1.5 Pro (via Cortex)",
        provider: "cortex",
        context_window: 2_097_152,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "google/gemini-flash-1.5",
        name: "Gemini 1.5 Flash (via Cortex)",
        provider: "cortex",
        context_window: 1_048_576,
        supports_vision: true,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "meta-llama/llama-3.1-405b-instruct",
        name: "Llama 3.1 405B Instruct (via Cortex)",
        provider: "cortex",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "meta-llama/llama-3.1-70b-instruct",
        name: "Llama 3.1 70B Instruct (via Cortex)",
        provider: "cortex",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "mistralai/mistral-large",
        name: "Mistral Large (via Cortex)",
        provider: "cortex",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "mistralai/mixtral-8x22b-instruct",
        name: "Mixtral 8x22B Instruct (via Cortex)",
        provider: "cortex",
        context_window: 65_536,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "deepseek/deepseek-chat",
        name: "DeepSeek Chat (via Cortex)",
        provider: "cortex",
        context_window: 64_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "deepseek/deepseek-r1",
        name: "DeepSeek R1 (via Cortex)",
        provider: "cortex",
        context_window: 64_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: true,
    },
    ModelPreset {
        id: "cohere/command-r-plus",
        name: "Command R+ (via Cortex)",
        provider: "cortex",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    // Cohere models
    ModelPreset {
        id: "command-r-plus",
        name: "Command R+",
        provider: "cohere",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "command-r-plus-08-2024",
        name: "Command R+ (Aug 2024)",
        provider: "cohere",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "command-r",
        name: "Command R",
        provider: "cohere",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "command-r-08-2024",
        name: "Command R (Aug 2024)",
        provider: "cohere",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "command-light",
        name: "Command Light",
        provider: "cohere",
        context_window: 4_096,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "command-nightly",
        name: "Command Nightly",
        provider: "cohere",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    // Ollama models (local inference)
    // These are popular models available via Ollama
    ModelPreset {
        id: "llama3.2",
        name: "Llama 3.2 (Ollama)",
        provider: "ollama",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "llama3.2:1b",
        name: "Llama 3.2 1B (Ollama)",
        provider: "ollama",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "llama3.2-vision",
        name: "Llama 3.2 Vision (Ollama)",
        provider: "ollama",
        context_window: 128_000,
        supports_vision: true,
        supports_tools: false,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "llama3.1",
        name: "Llama 3.1 8B (Ollama)",
        provider: "ollama",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "llama3.1:70b",
        name: "Llama 3.1 70B (Ollama)",
        provider: "ollama",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "codellama",
        name: "Code Llama (Ollama)",
        provider: "ollama",
        context_window: 16_384,
        supports_vision: false,
        supports_tools: false,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "codellama:13b",
        name: "Code Llama 13B (Ollama)",
        provider: "ollama",
        context_window: 16_384,
        supports_vision: false,
        supports_tools: false,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "deepseek-coder-v2",
        name: "DeepSeek Coder V2 (Ollama)",
        provider: "ollama",
        context_window: 128_000,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "qwen2.5-coder",
        name: "Qwen 2.5 Coder (Ollama)",
        provider: "ollama",
        context_window: 32_768,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "ollama/mistral",
        name: "Mistral (Ollama)",
        provider: "ollama",
        context_window: 32_768,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "ollama/mixtral",
        name: "Mixtral 8x7B (Ollama)",
        provider: "ollama",
        context_window: 32_768,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "phi3",
        name: "Phi 3 (Ollama)",
        provider: "ollama",
        context_window: 4_096,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "phi3:medium",
        name: "Phi 3 Medium (Ollama)",
        provider: "ollama",
        context_window: 4_096,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "qwen2.5",
        name: "Qwen 2.5 (Ollama)",
        provider: "ollama",
        context_window: 32_768,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "qwen2.5:14b",
        name: "Qwen 2.5 14B (Ollama)",
        provider: "ollama",
        context_window: 32_768,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "qwen2.5:72b",
        name: "Qwen 2.5 72B (Ollama)",
        provider: "ollama",
        context_window: 32_768,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "gemma2",
        name: "Gemma 2 (Ollama)",
        provider: "ollama",
        context_window: 8_192,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "gemma2:2b",
        name: "Gemma 2 2B (Ollama)",
        provider: "ollama",
        context_window: 8_192,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "gemma2:27b",
        name: "Gemma 2 27B (Ollama)",
        provider: "ollama",
        context_window: 8_192,
        supports_vision: false,
        supports_tools: true,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "llava",
        name: "LLaVA (Ollama)",
        provider: "ollama",
        context_window: 4_096,
        supports_vision: true,
        supports_tools: false,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "llava:13b",
        name: "LLaVA 13B (Ollama)",
        provider: "ollama",
        context_window: 4_096,
        supports_vision: true,
        supports_tools: false,
        supports_reasoning: false,
    },
    ModelPreset {
        id: "moondream",
        name: "Moondream (Ollama)",
        provider: "ollama",
        context_window: 2_048,
        supports_vision: true,
        supports_tools: false,
        supports_reasoning: false,
    },
];

/// Get a model preset by ID.
pub fn get_model_preset(id: &str) -> Option<&'static ModelPreset> {
    MODEL_PRESETS.iter().find(|m| m.id == id)
}

/// Get models for a specific provider.
pub fn get_models_for_provider(provider: &str) -> Vec<&'static ModelPreset> {
    MODEL_PRESETS
        .iter()
        .filter(|m| m.provider == provider)
        .collect()
}

/// Model alias entry mapping a short name to a full model identifier.
#[derive(Debug, Clone, Copy)]
pub struct ModelAlias {
    /// Short alias (e.g., "sonnet").
    pub alias: &'static str,
    /// Full model identifier (e.g., "anthropic/claude-sonnet-4-20250514").
    pub model: &'static str,
}

/// Built-in model aliases for common shortcuts.
pub const MODEL_ALIASES: &[ModelAlias] = &[
    // Claude models
    ModelAlias {
        alias: "claude",
        model: "anthropic/claude-opus-4.5",
    },
    ModelAlias {
        alias: "opus",
        model: "anthropic/claude-opus-4.5",
    },
    ModelAlias {
        alias: "sonnet",
        model: "anthropic/claude-sonnet-4-20250514",
    },
    ModelAlias {
        alias: "haiku",
        model: "anthropic/claude-haiku-4.5",
    },
    // OpenAI models
    ModelAlias {
        alias: "gpt4",
        model: "openai/gpt-4o",
    },
    ModelAlias {
        alias: "gpt",
        model: "openai/gpt-4o",
    },
    ModelAlias {
        alias: "o1",
        model: "openai/o1",
    },
    ModelAlias {
        alias: "o3",
        model: "openai/o3",
    },
    ModelAlias {
        alias: "codex",
        model: "openai/gpt-5.2-codex",
    },
    // Google models
    ModelAlias {
        alias: "gemini",
        model: "google/gemini-2.5-pro-preview-06-05",
    },
    // DeepSeek models
    ModelAlias {
        alias: "deepseek",
        model: "deepseek/deepseek-chat",
    },
    ModelAlias {
        alias: "r1",
        model: "deepseek/deepseek-r1",
    },
    // Meta models
    ModelAlias {
        alias: "llama",
        model: "meta-llama/llama-3.3-70b-instruct",
    },
];

/// Resolves a model alias to its full model identifier.
///
/// If the input matches a known alias, returns the corresponding full model name.
/// Otherwise, returns the input unchanged.
///
/// # Examples
///
/// ```
/// use cortex_common::resolve_model_alias;
///
/// assert_eq!(resolve_model_alias("sonnet"), "anthropic/claude-sonnet-4-20250514");
/// assert_eq!(resolve_model_alias("gpt4"), "openai/gpt-4o");
/// assert_eq!(resolve_model_alias("unknown-model"), "unknown-model");
/// ```
pub fn resolve_model_alias(model: &str) -> &str {
    MODEL_ALIASES
        .iter()
        .find(|a| a.alias.eq_ignore_ascii_case(model))
        .map(|a| a.model)
        .unwrap_or(model)
}

/// Returns a list of all available model aliases.
pub fn list_model_aliases() -> &'static [ModelAlias] {
    MODEL_ALIASES
}

/// Model format validation error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelFormatError {
    /// Model string is empty.
    Empty,
    /// Model string contains invalid characters.
    InvalidCharacters(String),
    /// Model string uses an unsupported protocol.
    UnsupportedProtocol(String),
    /// Model string has an invalid format.
    InvalidFormat(String),
}

impl std::fmt::Display for ModelFormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ModelFormatError::Empty => write!(f, "Model string cannot be empty"),
            ModelFormatError::InvalidCharacters(chars) => {
                write!(f, "Model string contains invalid characters: {}", chars)
            }
            ModelFormatError::UnsupportedProtocol(protocol) => {
                write!(
                    f,
                    "Unsupported protocol '{}'. Only 'ollama://' is supported for local models",
                    protocol
                )
            }
            ModelFormatError::InvalidFormat(reason) => {
                write!(f, "Invalid model format: {}", reason)
            }
        }
    }
}

impl std::error::Error for ModelFormatError {}

/// Validates a model format string.
///
/// Valid formats:
/// - Simple model name: "gpt-4", "claude-3-opus"
/// - Provider/model format: "anthropic/claude-3-opus", "openai/gpt-4"
/// - Ollama local format: "ollama://model-name"
/// - Known aliases: "sonnet", "opus", "gpt4"
///
/// Invalid formats:
/// - Empty strings
/// - Strings with @ symbol (reserved)
/// - Unsupported protocols like "local://", "http://", etc.
/// - Strings with control characters
///
/// # Examples
///
/// ```
/// use cortex_common::validate_model_format;
///
/// assert!(validate_model_format("anthropic/claude-3-opus").is_ok());
/// assert!(validate_model_format("gpt-4").is_ok());
/// assert!(validate_model_format("sonnet").is_ok());
/// assert!(validate_model_format("ollama://llama3").is_ok());
///
/// assert!(validate_model_format("").is_err());
/// assert!(validate_model_format("invalid@format:tag").is_err());
/// assert!(validate_model_format("local://something").is_err());
/// ```
pub fn validate_model_format(model: &str) -> Result<(), ModelFormatError> {
    // Check for empty string
    if model.is_empty() {
        return Err(ModelFormatError::Empty);
    }

    let model_trimmed = model.trim();
    if model_trimmed.is_empty() {
        return Err(ModelFormatError::Empty);
    }

    // Check for control characters
    if model_trimmed.chars().any(|c| c.is_control()) {
        return Err(ModelFormatError::InvalidCharacters(
            "control characters".to_string(),
        ));
    }

    // Check for @ symbol (reserved, often indicates invalid Docker-like format)
    if model_trimmed.contains('@') {
        return Err(ModelFormatError::InvalidCharacters(
            "'@' is not allowed in model identifiers".to_string(),
        ));
    }

    // Check for protocol prefixes
    if let Some(colon_pos) = model_trimmed.find("://") {
        let protocol = &model_trimmed[..colon_pos];

        // Only allow ollama:// protocol
        if protocol.eq_ignore_ascii_case("ollama") {
            // Validate ollama model name after protocol
            let model_name = &model_trimmed[colon_pos + 3..];
            if model_name.is_empty() {
                return Err(ModelFormatError::InvalidFormat(
                    "model name cannot be empty after 'ollama://'".to_string(),
                ));
            }
            return Ok(());
        } else {
            return Err(ModelFormatError::UnsupportedProtocol(protocol.to_string()));
        }
    }

    // Check for invalid protocols without :// (e.g., "local:something")
    if let Some(colon_pos) = model_trimmed.find(':') {
        // Allow provider:model format only if it doesn't look like a protocol
        // Protocols typically are lowercase letters followed by colon
        let before_colon = &model_trimmed[..colon_pos];
        let after_colon = &model_trimmed[colon_pos + 1..];

        // If it looks like "protocol:rest" where protocol is all lowercase letters,
        // it's likely an invalid protocol attempt
        if before_colon.chars().all(|c| c.is_ascii_lowercase())
            && !after_colon.is_empty()
            && !after_colon.starts_with('/')
        {
            // Check if it's a known invalid protocol pattern
            let known_invalid = ["local", "file", "http", "https", "ftp", "ssh"];
            if known_invalid.contains(&before_colon) {
                return Err(ModelFormatError::UnsupportedProtocol(
                    before_colon.to_string(),
                ));
            }
        }
    }

    // Valid model format
    Ok(())
}

/// Validates and resolves a model string, returning the resolved model name.
///
/// This function first validates the model format, then resolves any aliases.
///
/// # Examples
///
/// ```
/// use cortex_common::validate_and_resolve_model;
///
/// // Known alias
/// let result = validate_and_resolve_model("sonnet");
/// assert!(result.is_ok());
/// assert_eq!(result.unwrap(), "anthropic/claude-sonnet-4-20250514");
///
/// // Direct model name
/// let result = validate_and_resolve_model("anthropic/claude-3-opus");
/// assert!(result.is_ok());
/// assert_eq!(result.unwrap(), "anthropic/claude-3-opus");
///
/// // Invalid format
/// let result = validate_and_resolve_model("invalid@format");
/// assert!(result.is_err());
/// ```
pub fn validate_and_resolve_model(model: &str) -> Result<String, ModelFormatError> {
    validate_model_format(model)?;
    Ok(resolve_model_alias(model).to_string())
}

#[cfg(test)]
mod alias_tests {
    use super::*;

    #[test]
    fn test_resolve_model_alias_known() {
        assert_eq!(
            resolve_model_alias("sonnet"),
            "anthropic/claude-sonnet-4-20250514"
        );
        assert_eq!(resolve_model_alias("opus"), "anthropic/claude-opus-4.5");
        assert_eq!(resolve_model_alias("gpt4"), "openai/gpt-4o");
        assert_eq!(resolve_model_alias("haiku"), "anthropic/claude-haiku-4.5");
        assert_eq!(resolve_model_alias("codex"), "openai/gpt-5.2-codex");
        assert_eq!(resolve_model_alias("r1"), "deepseek/deepseek-r1");
    }

    #[test]
    fn test_resolve_model_alias_case_insensitive() {
        assert_eq!(
            resolve_model_alias("SONNET"),
            "anthropic/claude-sonnet-4-20250514"
        );
        assert_eq!(
            resolve_model_alias("Sonnet"),
            "anthropic/claude-sonnet-4-20250514"
        );
        assert_eq!(resolve_model_alias("GPT4"), "openai/gpt-4o");
    }

    #[test]
    fn test_resolve_model_alias_unknown() {
        assert_eq!(resolve_model_alias("unknown-model"), "unknown-model");
        assert_eq!(
            resolve_model_alias("anthropic/claude-3-opus"),
            "anthropic/claude-3-opus"
        );
    }

    #[test]
    fn test_list_model_aliases() {
        let aliases = list_model_aliases();
        assert!(!aliases.is_empty());
        assert!(aliases.iter().any(|a| a.alias == "sonnet"));
    }

    #[test]
    fn test_validate_model_format_valid() {
        // Simple model names
        assert!(validate_model_format("gpt-4").is_ok());
        assert!(validate_model_format("claude-3-opus").is_ok());
        assert!(validate_model_format("sonnet").is_ok());

        // Provider/model format
        assert!(validate_model_format("anthropic/claude-3-opus").is_ok());
        assert!(validate_model_format("openai/gpt-4").is_ok());

        // Ollama protocol
        assert!(validate_model_format("ollama://llama3").is_ok());
        assert!(validate_model_format("ollama://mistral:7b").is_ok());
    }

    #[test]
    fn test_validate_model_format_invalid() {
        // Empty
        assert!(matches!(
            validate_model_format(""),
            Err(ModelFormatError::Empty)
        ));
        assert!(matches!(
            validate_model_format("   "),
            Err(ModelFormatError::Empty)
        ));

        // @ symbol
        assert!(matches!(
            validate_model_format("invalid@format:tag"),
            Err(ModelFormatError::InvalidCharacters(_))
        ));

        // Invalid protocols
        assert!(matches!(
            validate_model_format("local://something"),
            Err(ModelFormatError::UnsupportedProtocol(_))
        ));
        assert!(matches!(
            validate_model_format("http://example.com/model"),
            Err(ModelFormatError::UnsupportedProtocol(_))
        ));
        assert!(matches!(
            validate_model_format("file:///path/to/model"),
            Err(ModelFormatError::UnsupportedProtocol(_))
        ));
    }

    #[test]
    fn test_validate_and_resolve_model() {
        // Valid alias
        let result = validate_and_resolve_model("sonnet");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "anthropic/claude-sonnet-4-20250514");

        // Valid direct model
        let result = validate_and_resolve_model("anthropic/claude-3-opus");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "anthropic/claude-3-opus");

        // Invalid format
        let result = validate_and_resolve_model("invalid@format");
        assert!(result.is_err());
    }
}
