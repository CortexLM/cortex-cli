//! Image generation tool handler with multi-provider support.
//!
//! Supports:
//! - OpenAI DALL-E 3 / DALL-E 2
//! - Stability AI (Stable Diffusion)
//! - Replicate (various models including SDXL, Flux)

use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{ToolContext, ToolHandler, ToolResult};
use crate::error::{CortexError, Result};
use crate::tools::spec::ToolDefinition;

// ============================================================================
// Core Types
// ============================================================================

/// Handler for multi-provider image generation.
pub struct ImageGenTool {
    openai_key: Option<String>,
    stability_key: Option<String>,
    replicate_key: Option<String>,
    client: reqwest::Client,
}

/// Request for image generation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageGenRequest {
    /// Text description of the image to generate.
    pub prompt: String,
    /// AI provider to use.
    #[serde(default)]
    pub provider: ImageProvider,
    /// Model to use (provider-specific).
    #[serde(default)]
    pub model: Option<String>,
    /// Image dimensions.
    #[serde(default)]
    pub size: ImageSize,
    /// Quality level.
    #[serde(default)]
    pub quality: ImageQuality,
    /// Style hint (provider-specific).
    #[serde(default)]
    pub style: Option<String>,
    /// Number of images to generate (1-10).
    #[serde(default = "default_n")]
    pub n: u8,
    /// Negative prompt (what to avoid).
    #[serde(default)]
    pub negative_prompt: Option<String>,
    /// Guidance scale / CFG (provider-specific).
    #[serde(default)]
    pub guidance_scale: Option<f32>,
    /// Number of inference steps.
    #[serde(default)]
    pub steps: Option<u32>,
    /// Random seed for reproducibility.
    #[serde(default)]
    pub seed: Option<i64>,
    /// Output path to save images.
    #[serde(default)]
    pub output_path: Option<String>,
}

fn default_n() -> u8 {
    1
}

/// Supported image providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ImageProvider {
    #[default]
    OpenAI,
    Stability,
    Replicate,
}

impl std::fmt::Display for ImageProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageProvider::OpenAI => write!(f, "OpenAI"),
            ImageProvider::Stability => write!(f, "Stability AI"),
            ImageProvider::Replicate => write!(f, "Replicate"),
        }
    }
}

/// Image size options.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ImageSize {
    /// 1024x1024 square
    #[default]
    #[serde(alias = "square", alias = "1024x1024")]
    Square1024,
    /// 1792x1024 landscape
    #[serde(alias = "landscape", alias = "1792x1024")]
    Landscape,
    /// 1024x1792 portrait
    #[serde(alias = "portrait", alias = "1024x1792")]
    Portrait,
    /// 512x512 (SD, DALL-E 2)
    #[serde(alias = "512x512")]
    Square512,
    /// 256x256 (DALL-E 2 only)
    #[serde(alias = "256x256")]
    Square256,
    /// Custom dimensions
    Custom(u32, u32),
}

impl ImageSize {
    /// Get dimensions as (width, height) tuple.
    pub fn dimensions(&self) -> (u32, u32) {
        match self {
            ImageSize::Square1024 => (1024, 1024),
            ImageSize::Landscape => (1792, 1024),
            ImageSize::Portrait => (1024, 1792),
            ImageSize::Square512 => (512, 512),
            ImageSize::Square256 => (256, 256),
            ImageSize::Custom(w, h) => (*w, *h),
        }
    }

    /// Convert to OpenAI size string.
    fn to_openai_string(&self) -> String {
        let (w, h) = self.dimensions();
        format!("{}x{}", w, h)
    }
}

impl std::fmt::Display for ImageSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (w, h) = self.dimensions();
        write!(f, "{}x{}", w, h)
    }
}

/// Image quality options.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ImageQuality {
    #[default]
    Standard,
    Hd,
}

impl std::fmt::Display for ImageQuality {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageQuality::Standard => write!(f, "standard"),
            ImageQuality::Hd => write!(f, "hd"),
        }
    }
}

/// Result of image generation.
#[derive(Debug, Clone, Serialize)]
pub struct ImageGenResult {
    /// Generated images.
    pub images: Vec<GeneratedImage>,
    /// Revised prompt (if provider modified it).
    pub revised_prompt: Option<String>,
    /// Provider used.
    pub provider: String,
    /// Model used.
    pub model: String,
    /// Generation time in milliseconds.
    pub generation_time_ms: u64,
}

/// A single generated image.
#[derive(Debug, Clone, Serialize)]
pub struct GeneratedImage {
    /// URL to the image (temporary, may expire).
    pub url: Option<String>,
    /// Base64 encoded image data.
    pub base64: Option<String>,
    /// Local path if saved to disk.
    pub path: Option<PathBuf>,
    /// Image format (png, webp, etc.).
    pub format: String,
    /// Image dimensions.
    pub width: u32,
    pub height: u32,
    /// Seed used (if available).
    pub seed: Option<i64>,
}

// ============================================================================
// Provider-specific API types
// ============================================================================

// --- OpenAI ---

#[derive(Debug, Serialize)]
struct OpenAIImageRequest {
    model: String,
    prompt: String,
    n: u8,
    size: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    quality: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    style: Option<String>,
    response_format: String,
}

#[derive(Debug, Deserialize)]
struct OpenAIImageResponse {
    #[allow(dead_code)]
    created: u64,
    data: Vec<OpenAIImageData>,
}

#[derive(Debug, Deserialize)]
struct OpenAIImageData {
    url: Option<String>,
    b64_json: Option<String>,
    revised_prompt: Option<String>,
}

// --- Stability AI ---

#[derive(Debug, Serialize)]
struct StabilityTextToImageRequest {
    text_prompts: Vec<StabilityTextPrompt>,
    #[serde(skip_serializing_if = "Option::is_none")]
    height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cfg_scale: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    steps: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    samples: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    style_preset: Option<String>,
}

#[derive(Debug, Serialize)]
struct StabilityTextPrompt {
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    weight: Option<f32>,
}

#[derive(Debug, Deserialize)]
struct StabilityImageResponse {
    artifacts: Vec<StabilityArtifact>,
}

#[derive(Debug, Deserialize)]
struct StabilityArtifact {
    base64: String,
    seed: u64,
    #[allow(dead_code)]
    finish_reason: String,
}

// --- Replicate ---

#[derive(Debug, Serialize)]
struct ReplicatePredictionRequest {
    version: String,
    input: Value,
}

#[derive(Debug, Deserialize)]
struct ReplicatePredictionResponse {
    id: String,
    status: String,
    output: Option<Value>,
    error: Option<String>,
    urls: Option<ReplicateUrls>,
}

#[derive(Debug, Deserialize)]
struct ReplicateUrls {
    get: String,
    #[allow(dead_code)]
    cancel: Option<String>,
}

// ============================================================================
// Implementation
// ============================================================================

impl ImageGenTool {
    /// Create a new image generation tool.
    pub fn new() -> Self {
        Self {
            openai_key: std::env::var("OPENAI_API_KEY")
                .or_else(|_| std::env::var("cortex_OPENAI_API_KEY"))
                .ok(),
            stability_key: std::env::var("STABILITY_API_KEY")
                .or_else(|_| std::env::var("cortex_STABILITY_API_KEY"))
                .ok(),
            replicate_key: std::env::var("REPLICATE_API_TOKEN")
                .or_else(|_| std::env::var("cortex_REPLICATE_API_TOKEN"))
                .ok(),
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(300)) // 5 minutes for generation
                .build()
                .unwrap_or_else(|_| reqwest::Client::new()),
        }
    }

    /// Create with explicit API keys.
    pub fn with_keys(
        openai_key: Option<String>,
        stability_key: Option<String>,
        replicate_key: Option<String>,
    ) -> Self {
        Self {
            openai_key,
            stability_key,
            replicate_key,
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(300))
                .build()
                .unwrap_or_else(|_| reqwest::Client::new()),
        }
    }

    /// Get the tool definition for registry.
    pub fn definition() -> ToolDefinition {
        ToolDefinition::new(
            "GenerateImage",
            "Generate images from text descriptions using AI. Supports multiple providers: OpenAI DALL-E (best quality), Stability AI (fast, customizable), and Replicate (various models). Choose provider based on needs: OpenAI for highest quality, Stability for control, Replicate for specialized models.",
            json!({
                "type": "object",
                "properties": {
                    "prompt": {
                        "type": "string",
                        "description": "Text description of the image to generate. Be specific and detailed for best results."
                    },
                    "provider": {
                        "type": "string",
                        "enum": ["openai", "stability", "replicate"],
                        "description": "AI provider to use. OpenAI (DALL-E) for highest quality, Stability for customization, Replicate for specialized models. Default: openai"
                    },
                    "model": {
                        "type": "string",
                        "description": "Model to use. OpenAI: 'dall-e-3' (default) or 'dall-e-2'. Stability: 'stable-diffusion-xl-1024-v1-0' (default). Replicate: model version string."
                    },
                    "size": {
                        "type": "string",
                        "enum": ["square1024", "landscape", "portrait", "square512", "square256"],
                        "description": "Image dimensions. square1024 (1024x1024), landscape (1792x1024), portrait (1024x1792), square512, square256. Default: square1024"
                    },
                    "quality": {
                        "type": "string",
                        "enum": ["standard", "hd"],
                        "description": "Quality level. 'hd' produces finer details (OpenAI DALL-E 3 only). Default: standard"
                    },
                    "style": {
                        "type": "string",
                        "description": "Style preset. OpenAI: 'vivid' or 'natural'. Stability: 'enhance', 'anime', 'photographic', 'digital-art', 'comic-book', 'fantasy-art', 'line-art', 'analog-film', 'neon-punk', 'isometric', 'low-poly', 'origami', 'modeling-compound', 'cinematic', '3d-model', 'pixel-art', 'tile-texture'"
                    },
                    "n": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 10,
                        "description": "Number of images to generate (1-10). DALL-E 3 only supports 1. Default: 1"
                    },
                    "negative_prompt": {
                        "type": "string",
                        "description": "What to avoid in the image (Stability/Replicate only). Example: 'blurry, low quality, distorted'"
                    },
                    "guidance_scale": {
                        "type": "number",
                        "description": "How closely to follow the prompt (Stability/Replicate). Higher = more literal. Range: 0-35, default ~7"
                    },
                    "steps": {
                        "type": "integer",
                        "description": "Number of diffusion steps (Stability/Replicate). More steps = higher quality but slower. Range: 10-150"
                    },
                    "seed": {
                        "type": "integer",
                        "description": "Random seed for reproducibility. Same seed + prompt = same image"
                    },
                    "output_path": {
                        "type": "string",
                        "description": "Path to save the generated image(s). If not provided, returns URLs/base64."
                    }
                },
                "required": ["prompt"]
            }),
        )
    }

    /// Generate images using the specified provider.
    pub async fn generate(&self, request: &ImageGenRequest) -> Result<ImageGenResult> {
        let start = std::time::Instant::now();

        let result = match request.provider {
            ImageProvider::OpenAI => self.generate_openai(request).await,
            ImageProvider::Stability => self.generate_stability(request).await,
            ImageProvider::Replicate => self.generate_replicate(request).await,
        };

        match result {
            Ok(mut gen_result) => {
                gen_result.generation_time_ms = start.elapsed().as_millis() as u64;
                Ok(gen_result)
            }
            Err(e) => Err(e),
        }
    }

    /// Generate using OpenAI DALL-E.
    async fn generate_openai(&self, request: &ImageGenRequest) -> Result<ImageGenResult> {
        let api_key = self.openai_key.as_ref().ok_or_else(|| {
            CortexError::InvalidInput(
                "OpenAI API key not found. Run 'cortex login' to configure your API key, or set the OPENAI_API_KEY environment variable.".into(),
            )
        })?;

        let model = request.model.as_deref().unwrap_or("dall-e-3");
        let is_dalle3 = model == "dall-e-3";

        // Validate size for model
        let (w, h) = request.size.dimensions();
        let valid_size = if is_dalle3 {
            matches!((w, h), (1024, 1024) | (1792, 1024) | (1024, 1792))
        } else {
            matches!((w, h), (256, 256) | (512, 512) | (1024, 1024))
        };

        if !valid_size {
            return Err(CortexError::InvalidInput(format!(
                "Invalid size {}x{} for model '{}'. DALL-E 3: 1024x1024, 1792x1024, 1024x1792. DALL-E 2: 256x256, 512x512, 1024x1024.",
                w, h, model
            )));
        }

        let n = if is_dalle3 {
            1 // DALL-E 3 only supports n=1
        } else {
            request.n.clamp(1, 10)
        };

        let response_format = if request.output_path.is_some() {
            "b64_json"
        } else {
            "url"
        };

        let api_request = OpenAIImageRequest {
            model: model.to_string(),
            prompt: request.prompt.clone(),
            n,
            size: request.size.to_openai_string(),
            quality: if is_dalle3 {
                Some(request.quality.to_string())
            } else {
                None
            },
            style: if is_dalle3 {
                request.style.clone().or(Some("vivid".to_string()))
            } else {
                None
            },
            response_format: response_format.to_string(),
        };

        let response = self
            .client
            .post("https://api.openai.com/v1/images/generations")
            .header("Authorization", format!("Bearer {}", api_key))
            .header("Content-Type", "application/json")
            .json(&api_request)
            .send()
            .await?;

        let status = response.status();
        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(CortexError::Provider(format!(
                "OpenAI API error ({}): {}",
                status, error_text
            )));
        }

        let api_response: OpenAIImageResponse = response.json().await?;

        let (width, height) = request.size.dimensions();
        let mut images = Vec::new();
        let mut revised_prompt = None;

        for (i, data) in api_response.data.iter().enumerate() {
            if revised_prompt.is_none() {
                revised_prompt = data.revised_prompt.clone();
            }

            let (url, base64, path) = if let Some(output_path) = &request.output_path {
                if let Some(b64) = &data.b64_json {
                    let saved_path =
                        self.save_image_from_base64(b64, output_path, i, api_response.data.len())?;
                    (None, Some(b64.clone()), Some(saved_path))
                } else {
                    (data.url.clone(), None, None)
                }
            } else {
                (data.url.clone(), data.b64_json.clone(), None)
            };

            images.push(GeneratedImage {
                url,
                base64,
                path,
                format: "png".to_string(),
                width,
                height,
                seed: None,
            });
        }

        Ok(ImageGenResult {
            images,
            revised_prompt,
            provider: "OpenAI".to_string(),
            model: model.to_string(),
            generation_time_ms: 0,
        })
    }

    /// Generate using Stability AI.
    async fn generate_stability(&self, request: &ImageGenRequest) -> Result<ImageGenResult> {
        let api_key = self.stability_key.as_ref().ok_or_else(|| {
            CortexError::InvalidInput(
                "Stability API key not found. Run 'cortex login' to configure your API key, or set the STABILITY_API_KEY environment variable.".into(),
            )
        })?;

        let model = request
            .model
            .as_deref()
            .unwrap_or("stable-diffusion-xl-1024-v1-0");

        let (width, height) = request.size.dimensions();

        // Stability supports specific sizes; adjust if needed
        let (adj_width, adj_height) = Self::adjust_stability_size(width, height);

        let mut text_prompts = vec![StabilityTextPrompt {
            text: request.prompt.clone(),
            weight: Some(1.0),
        }];

        if let Some(neg) = &request.negative_prompt {
            text_prompts.push(StabilityTextPrompt {
                text: neg.clone(),
                weight: Some(-1.0),
            });
        }

        let api_request = StabilityTextToImageRequest {
            text_prompts,
            height: Some(adj_height),
            width: Some(adj_width),
            cfg_scale: request.guidance_scale.or(Some(7.0)),
            steps: request.steps.or(Some(30)),
            seed: request.seed,
            samples: Some(request.n.clamp(1, 10)),
            style_preset: request.style.clone(),
        };

        let url = format!(
            "https://api.stability.ai/v1/generation/{}/text-to-image",
            model
        );

        let response = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", api_key))
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .json(&api_request)
            .send()
            .await?;

        let status = response.status();
        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(CortexError::Provider(format!(
                "Stability API error ({}): {}",
                status, error_text
            )));
        }

        let api_response: StabilityImageResponse = response.json().await?;

        let mut images = Vec::new();

        for (i, artifact) in api_response.artifacts.iter().enumerate() {
            let (base64, path) = if let Some(output_path) = &request.output_path {
                let saved_path = self.save_image_from_base64(
                    &artifact.base64,
                    output_path,
                    i,
                    api_response.artifacts.len(),
                )?;
                (Some(artifact.base64.clone()), Some(saved_path))
            } else {
                (Some(artifact.base64.clone()), None)
            };

            images.push(GeneratedImage {
                url: None,
                base64,
                path,
                format: "png".to_string(),
                width: adj_width,
                height: adj_height,
                seed: Some(artifact.seed as i64),
            });
        }

        Ok(ImageGenResult {
            images,
            revised_prompt: None,
            provider: "Stability AI".to_string(),
            model: model.to_string(),
            generation_time_ms: 0,
        })
    }

    /// Generate using Replicate.
    async fn generate_replicate(&self, request: &ImageGenRequest) -> Result<ImageGenResult> {
        let api_key = self.replicate_key.as_ref().ok_or_else(|| {
            CortexError::InvalidInput(
                "Replicate API token not found. Run 'cortex login' to configure your API key, or set the REPLICATE_API_TOKEN environment variable."
                    .into(),
            )
        })?;

        // Default to SDXL if no model specified
        let version = request.model.as_deref().unwrap_or(
            "39ed52f2a78e934b3ba6e2a89f5b1c712de7dfea535525255b1aa35c5565e08b", // SDXL
        );

        let (width, height) = request.size.dimensions();

        let mut input = json!({
            "prompt": request.prompt,
            "width": width,
            "height": height,
        });

        if let Some(neg) = &request.negative_prompt {
            input["negative_prompt"] = json!(neg);
        }
        if let Some(cfg) = request.guidance_scale {
            input["guidance_scale"] = json!(cfg);
        }
        if let Some(steps) = request.steps {
            input["num_inference_steps"] = json!(steps);
        }
        if let Some(seed) = request.seed {
            input["seed"] = json!(seed);
        }
        if request.n > 1 {
            input["num_outputs"] = json!(request.n);
        }

        let api_request = ReplicatePredictionRequest {
            version: version.to_string(),
            input,
        };

        // Create prediction
        let response = self
            .client
            .post("https://api.replicate.com/v1/predictions")
            .header("Authorization", format!("Token {}", api_key))
            .header("Content-Type", "application/json")
            .json(&api_request)
            .send()
            .await?;

        let status = response.status();
        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(CortexError::Provider(format!(
                "Replicate API error ({}): {}",
                status, error_text
            )));
        }

        let mut prediction: ReplicatePredictionResponse = response.json().await?;

        // Poll for completion
        let poll_url = prediction
            .urls
            .as_ref()
            .map(|u| u.get.clone())
            .unwrap_or_else(|| {
                format!("https://api.replicate.com/v1/predictions/{}", prediction.id)
            });

        let mut attempts = 0;
        const MAX_ATTEMPTS: u32 = 120; // 2 minutes max

        while prediction.status != "succeeded" && prediction.status != "failed" {
            if attempts >= MAX_ATTEMPTS {
                return Err(CortexError::Timeout);
            }

            tokio::time::sleep(Duration::from_secs(1)).await;

            let poll_response = self
                .client
                .get(&poll_url)
                .header("Authorization", format!("Token {}", api_key))
                .send()
                .await?;

            prediction = poll_response.json().await?;

            attempts += 1;
        }

        if prediction.status == "failed" {
            return Err(CortexError::Provider(
                prediction
                    .error
                    .unwrap_or_else(|| "Unknown error".to_string()),
            ));
        }

        // Parse output URLs
        let output_urls: Vec<String> = match prediction.output {
            Some(Value::Array(arr)) => arr
                .into_iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect(),
            Some(Value::String(s)) => vec![s],
            _ => vec![],
        };

        let mut images = Vec::new();

        for (i, url) in output_urls.iter().enumerate() {
            let (base64, path) = if let Some(output_path) = &request.output_path {
                // Download and save
                let image_data = self.download_image(url).await?;
                let b64 = base64::engine::general_purpose::STANDARD.encode(&image_data);
                let saved_path =
                    self.save_image_bytes(&image_data, output_path, i, output_urls.len())?;
                (Some(b64), Some(saved_path))
            } else {
                (None, None)
            };

            images.push(GeneratedImage {
                url: Some(url.clone()),
                base64,
                path,
                format: "png".to_string(),
                width,
                height,
                seed: request.seed,
            });
        }

        Ok(ImageGenResult {
            images,
            revised_prompt: None,
            provider: "Replicate".to_string(),
            model: version.to_string(),
            generation_time_ms: 0,
        })
    }

    /// Adjust dimensions to Stability-supported sizes.
    fn adjust_stability_size(width: u32, height: u32) -> (u32, u32) {
        // Stability requires dimensions divisible by 64, and within 128-2048
        let adjust = |dim: u32| -> u32 {
            let clamped = dim.clamp(512, 2048);
            (clamped / 64) * 64
        };
        (adjust(width), adjust(height))
    }

    /// Save base64 image to disk.
    fn save_image_from_base64(
        &self,
        b64: &str,
        output_path: &str,
        index: usize,
        total: usize,
    ) -> Result<PathBuf> {
        let image_bytes = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .map_err(|e| CortexError::Serialization(format!("Base64 decode error: {}", e)))?;

        self.save_image_bytes(&image_bytes, output_path, index, total)
    }

    /// Save raw image bytes to disk.
    fn save_image_bytes(
        &self,
        data: &[u8],
        output_path: &str,
        index: usize,
        total: usize,
    ) -> Result<PathBuf> {
        let path = std::path::Path::new(output_path);
        let final_path = if total > 1 {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("image");
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("png");
            let parent = path.parent().unwrap_or(std::path::Path::new("."));
            parent.join(format!("{}_{}.{}", stem, index + 1, ext))
        } else {
            path.to_path_buf()
        };

        // Create parent directories
        if let Some(parent) = final_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        std::fs::write(&final_path, data)?;

        Ok(final_path)
    }

    /// Download image from URL.
    async fn download_image(&self, url: &str) -> Result<Vec<u8>> {
        let response = self.client.get(url).send().await?;

        if !response.status().is_success() {
            return Err(CortexError::Provider(format!(
                "Failed to download image: {}",
                response.status()
            )));
        }

        let bytes = response.bytes().await?;

        Ok(bytes.to_vec())
    }

    /// Get available providers based on configured API keys.
    pub fn available_providers(&self) -> Vec<ImageProvider> {
        let mut providers = Vec::new();
        if self.openai_key.is_some() {
            providers.push(ImageProvider::OpenAI);
        }
        if self.stability_key.is_some() {
            providers.push(ImageProvider::Stability);
        }
        if self.replicate_key.is_some() {
            providers.push(ImageProvider::Replicate);
        }
        providers
    }

    /// Suggest prompt enhancements for better image generation.
    pub fn enhance_prompt(prompt: &str, provider: ImageProvider) -> String {
        let base = prompt.trim();

        // Add quality boosters based on provider
        let enhancements = match provider {
            ImageProvider::OpenAI => {
                // DALL-E 3 already enhances prompts
                vec![]
            }
            ImageProvider::Stability | ImageProvider::Replicate => {
                vec!["highly detailed", "professional quality", "8k resolution"]
            }
        };

        if enhancements.is_empty() {
            base.to_string()
        } else {
            format!("{}, {}", base, enhancements.join(", "))
        }
    }
}

impl Default for ImageGenTool {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// ToolHandler Implementation
// ============================================================================

#[async_trait]
impl ToolHandler for ImageGenTool {
    fn name(&self) -> &str {
        "GenerateImage"
    }

    async fn execute(&self, arguments: Value, context: &ToolContext) -> Result<ToolResult> {
        let request: ImageGenRequest = match serde_json::from_value(arguments) {
            Ok(r) => r,
            Err(e) => {
                return Ok(ToolResult::error(format!("Invalid arguments: {}", e)));
            }
        };

        // Validate prompt
        if request.prompt.trim().is_empty() {
            return Ok(ToolResult::error("Prompt cannot be empty"));
        }

        // Check prompt length
        let max_len = match request.provider {
            ImageProvider::OpenAI => 4000,
            ImageProvider::Stability => 2000,
            ImageProvider::Replicate => 2000,
        };

        if request.prompt.len() > max_len {
            return Ok(ToolResult::error(format!(
                "Prompt too long ({} chars). {} supports max {} characters.",
                request.prompt.len(),
                request.provider,
                max_len
            )));
        }

        // Resolve output path if provided
        let request = if let Some(ref path) = request.output_path {
            let resolved = context.resolve_path(path);
            ImageGenRequest {
                output_path: Some(resolved.to_string_lossy().to_string()),
                ..request
            }
        } else {
            request
        };

        // Generate images
        match self.generate(&request).await {
            Ok(result) => {
                let mut output = format!(
                    "Generated {} image(s) using {} ({})\n",
                    result.images.len(),
                    result.provider,
                    result.model
                );
                output.push_str(&format!("Time: {}ms\n\n", result.generation_time_ms));
                output.push_str(&format!("Prompt: {}\n", request.prompt));

                if let Some(revised) = &result.revised_prompt {
                    output.push_str(&format!("Revised prompt: {}\n", revised));
                }

                output.push('\n');

                for (i, image) in result.images.iter().enumerate() {
                    output.push_str(&format!(
                        "Image {} ({}x{}):\n",
                        i + 1,
                        image.width,
                        image.height
                    ));

                    if let Some(path) = &image.path {
                        output.push_str(&format!("  Saved to: {}\n", path.display()));
                    }
                    if let Some(url) = &image.url {
                        output.push_str(&format!("  URL: {}\n", url));
                    }
                    if let Some(seed) = image.seed {
                        output.push_str(&format!("  Seed: {}\n", seed));
                    }
                }

                Ok(ToolResult::success(output))
            }
            Err(e) => Ok(ToolResult::error(format!("Image generation failed: {}", e))),
        }
    }
}

// ============================================================================
// Image Editing / Variations (DALL-E specific)
// ============================================================================

/// Handler for image editing and variations (DALL-E only).
pub struct ImageEditTool {
    openai_key: Option<String>,
    client: reqwest::Client,
}

impl ImageEditTool {
    pub fn new() -> Self {
        Self {
            openai_key: std::env::var("OPENAI_API_KEY")
                .or_else(|_| std::env::var("cortex_OPENAI_API_KEY"))
                .ok(),
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(300))
                .build()
                .unwrap_or_else(|_| reqwest::Client::new()),
        }
    }

    /// Get tool definition for image editing.
    pub fn edit_definition() -> ToolDefinition {
        ToolDefinition::new(
            "EditImage",
            "Edit an existing image using DALL-E. Provide a source image and mask to specify which areas to regenerate. The mask should be a PNG with transparent areas indicating where to edit.",
            json!({
                "type": "object",
                "properties": {
                    "image_path": {
                        "type": "string",
                        "description": "Path to the source image (PNG, must be square, max 4MB)"
                    },
                    "mask_path": {
                        "type": "string",
                        "description": "Path to the mask image (PNG with transparent areas to edit)"
                    },
                    "prompt": {
                        "type": "string",
                        "description": "Description of what to generate in the masked area"
                    },
                    "size": {
                        "type": "string",
                        "enum": ["256x256", "512x512", "1024x1024"],
                        "description": "Output size. Default: 1024x1024"
                    },
                    "n": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 10,
                        "description": "Number of variations to generate. Default: 1"
                    },
                    "output_path": {
                        "type": "string",
                        "description": "Path to save the edited image"
                    }
                },
                "required": ["image_path", "prompt"]
            }),
        )
    }

    /// Get tool definition for image variations.
    pub fn variation_definition() -> ToolDefinition {
        ToolDefinition::new(
            "ImageVariation",
            "Create variations of an existing image using DALL-E. The AI will generate similar but different versions of the input image.",
            json!({
                "type": "object",
                "properties": {
                    "image_path": {
                        "type": "string",
                        "description": "Path to the source image (PNG, must be square, max 4MB)"
                    },
                    "n": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 10,
                        "description": "Number of variations to generate. Default: 1"
                    },
                    "size": {
                        "type": "string",
                        "enum": ["256x256", "512x512", "1024x1024"],
                        "description": "Output size. Default: 1024x1024"
                    },
                    "output_path": {
                        "type": "string",
                        "description": "Path to save the variations"
                    }
                },
                "required": ["image_path"]
            }),
        )
    }

    /// Create image edit using DALL-E.
    pub async fn edit_image(
        &self,
        image_path: &str,
        mask_path: Option<&str>,
        prompt: &str,
        size: Option<&str>,
        n: u8,
    ) -> Result<Vec<GeneratedImage>> {
        let api_key = self.openai_key.as_ref().ok_or_else(|| {
            CortexError::InvalidInput(
                "OpenAI API key not found. Run 'cortex login' to configure your API key, or set the OPENAI_API_KEY environment variable.".into(),
            )
        })?;

        let image_bytes = std::fs::read(image_path)?;

        let mut form = reqwest::multipart::Form::new()
            .part(
                "image",
                reqwest::multipart::Part::bytes(image_bytes)
                    .file_name("image.png")
                    .mime_str("image/png")
                    .unwrap(),
            )
            .text("prompt", prompt.to_string())
            .text("n", n.to_string())
            .text("size", size.unwrap_or("1024x1024").to_string())
            .text("response_format", "b64_json");

        if let Some(mask) = mask_path {
            let mask_bytes = std::fs::read(mask)?;
            form = form.part(
                "mask",
                reqwest::multipart::Part::bytes(mask_bytes)
                    .file_name("mask.png")
                    .mime_str("image/png")
                    .unwrap(),
            );
        }

        let response = self
            .client
            .post("https://api.openai.com/v1/images/edits")
            .header("Authorization", format!("Bearer {}", api_key))
            .multipart(form)
            .send()
            .await?;

        let status = response.status();
        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(CortexError::Provider(format!(
                "OpenAI API error ({}): {}",
                status, error_text
            )));
        }

        let api_response: OpenAIImageResponse = response.json().await?;

        let size_dims = match size.unwrap_or("1024x1024") {
            "256x256" => (256, 256),
            "512x512" => (512, 512),
            _ => (1024, 1024),
        };

        let images = api_response
            .data
            .into_iter()
            .map(|data| GeneratedImage {
                url: data.url,
                base64: data.b64_json,
                path: None,
                format: "png".to_string(),
                width: size_dims.0,
                height: size_dims.1,
                seed: None,
            })
            .collect();

        Ok(images)
    }

    /// Create image variations using DALL-E.
    pub async fn create_variations(
        &self,
        image_path: &str,
        n: u8,
        size: Option<&str>,
    ) -> Result<Vec<GeneratedImage>> {
        let api_key = self.openai_key.as_ref().ok_or_else(|| {
            CortexError::InvalidInput(
                "OpenAI API key not found. Run 'cortex login' to configure your API key, or set the OPENAI_API_KEY environment variable.".into(),
            )
        })?;

        let image_bytes = std::fs::read(image_path)?;

        let form = reqwest::multipart::Form::new()
            .part(
                "image",
                reqwest::multipart::Part::bytes(image_bytes)
                    .file_name("image.png")
                    .mime_str("image/png")
                    .unwrap(),
            )
            .text("n", n.to_string())
            .text("size", size.unwrap_or("1024x1024").to_string())
            .text("response_format", "b64_json");

        let response = self
            .client
            .post("https://api.openai.com/v1/images/variations")
            .header("Authorization", format!("Bearer {}", api_key))
            .multipart(form)
            .send()
            .await?;

        let status = response.status();
        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(CortexError::Provider(format!(
                "OpenAI API error ({}): {}",
                status, error_text
            )));
        }

        let api_response: OpenAIImageResponse = response.json().await?;

        let size_dims = match size.unwrap_or("1024x1024") {
            "256x256" => (256, 256),
            "512x512" => (512, 512),
            _ => (1024, 1024),
        };

        let images = api_response
            .data
            .into_iter()
            .map(|data| GeneratedImage {
                url: data.url,
                base64: data.b64_json,
                path: None,
                format: "png".to_string(),
                width: size_dims.0,
                height: size_dims.1,
                seed: None,
            })
            .collect();

        Ok(images)
    }
}

impl Default for ImageEditTool {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_image_size_dimensions() {
        assert_eq!(ImageSize::Square1024.dimensions(), (1024, 1024));
        assert_eq!(ImageSize::Landscape.dimensions(), (1792, 1024));
        assert_eq!(ImageSize::Portrait.dimensions(), (1024, 1792));
        assert_eq!(ImageSize::Square512.dimensions(), (512, 512));
        assert_eq!(ImageSize::Square256.dimensions(), (256, 256));
        assert_eq!(ImageSize::Custom(800, 600).dimensions(), (800, 600));
    }

    #[test]
    fn test_image_size_display() {
        assert_eq!(ImageSize::Square1024.to_string(), "1024x1024");
        assert_eq!(ImageSize::Landscape.to_string(), "1792x1024");
        assert_eq!(ImageSize::Portrait.to_string(), "1024x1792");
    }

    #[test]
    fn test_image_quality_display() {
        assert_eq!(ImageQuality::Standard.to_string(), "standard");
        assert_eq!(ImageQuality::Hd.to_string(), "hd");
    }

    #[test]
    fn test_provider_display() {
        assert_eq!(ImageProvider::OpenAI.to_string(), "OpenAI");
        assert_eq!(ImageProvider::Stability.to_string(), "Stability AI");
        assert_eq!(ImageProvider::Replicate.to_string(), "Replicate");
    }

    #[test]
    fn test_request_deserialization() {
        let json = json!({
            "prompt": "A sunset over mountains",
            "provider": "openai",
            "size": "landscape",
            "quality": "hd",
            "n": 2
        });

        let request: ImageGenRequest = serde_json::from_value(json).unwrap();
        assert_eq!(request.prompt, "A sunset over mountains");
        assert_eq!(request.provider, ImageProvider::OpenAI);
        assert!(matches!(request.size, ImageSize::Landscape));
        assert!(matches!(request.quality, ImageQuality::Hd));
        assert_eq!(request.n, 2);
    }

    #[test]
    fn test_request_defaults() {
        let json = json!({
            "prompt": "A simple test"
        });

        let request: ImageGenRequest = serde_json::from_value(json).unwrap();
        assert_eq!(request.provider, ImageProvider::OpenAI);
        assert!(matches!(request.size, ImageSize::Square1024));
        assert!(matches!(request.quality, ImageQuality::Standard));
        assert_eq!(request.n, 1);
        assert!(request.model.is_none());
        assert!(request.negative_prompt.is_none());
    }

    #[test]
    fn test_stability_size_adjustment() {
        // Should round to multiples of 64
        assert_eq!(ImageGenTool::adjust_stability_size(1000, 1000), (960, 960));
        assert_eq!(
            ImageGenTool::adjust_stability_size(1024, 1024),
            (1024, 1024)
        );
        assert_eq!(ImageGenTool::adjust_stability_size(100, 100), (512, 512)); // Min clamp
        assert_eq!(
            ImageGenTool::adjust_stability_size(3000, 3000),
            (2048, 2048)
        ); // Max clamp
    }

    #[test]
    fn test_enhance_prompt() {
        let prompt = "A cat";

        // OpenAI doesn't add enhancements (DALL-E 3 does it internally)
        let openai_enhanced = ImageGenTool::enhance_prompt(prompt, ImageProvider::OpenAI);
        assert_eq!(openai_enhanced, "A cat");

        // Stability adds quality boosters
        let stability_enhanced = ImageGenTool::enhance_prompt(prompt, ImageProvider::Stability);
        assert!(stability_enhanced.contains("highly detailed"));
        assert!(stability_enhanced.contains("8k resolution"));
    }

    #[test]
    fn test_tool_definition() {
        let def = ImageGenTool::definition();
        assert_eq!(def.name, "GenerateImage");
        assert!(def.description.contains("Generate images"));

        // Check required parameters
        let required = def.parameters.get("required").unwrap().as_array().unwrap();
        assert!(required.iter().any(|v| v.as_str() == Some("prompt")));
    }

    #[test]
    fn test_available_providers_empty() {
        let tool = ImageGenTool::with_keys(None, None, None);
        assert!(tool.available_providers().is_empty());
    }

    #[test]
    fn test_available_providers_with_keys() {
        let tool =
            ImageGenTool::with_keys(Some("sk-test".into()), Some("sk-stability".into()), None);
        let providers = tool.available_providers();
        assert_eq!(providers.len(), 2);
        assert!(providers.contains(&ImageProvider::OpenAI));
        assert!(providers.contains(&ImageProvider::Stability));
        assert!(!providers.contains(&ImageProvider::Replicate));
    }
}
