//! Image generation tool handler.
//!
//! Generates images using OpenAI DALL-E API or other providers.

use std::path::Path;

use async_trait::async_trait;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{ToolContext, ToolHandler, ToolResult};
use crate::error::Result;

/// Handler for image generation tool.
pub struct ImageGenerateHandler {
    client: reqwest::Client,
}

/// DALL-E model variants.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DalleModel {
    #[default]
    #[serde(alias = "dall-e-3")]
    DallE3,
    #[serde(alias = "dall-e-2")]
    DallE2,
}

impl std::fmt::Display for DalleModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DalleModel::DallE3 => write!(f, "dall-e-3"),
            DalleModel::DallE2 => write!(f, "dall-e-2"),
        }
    }
}

/// Image size options.
#[derive(Debug, Clone, Deserialize, Default)]
pub enum ImageSize {
    #[serde(rename = "256x256")]
    Size256,
    #[serde(rename = "512x512")]
    Size512,
    #[default]
    #[serde(rename = "1024x1024")]
    Size1024,
    #[serde(rename = "1792x1024")]
    Size1792x1024,
    #[serde(rename = "1024x1792")]
    Size1024x1792,
}

impl std::fmt::Display for ImageSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageSize::Size256 => write!(f, "256x256"),
            ImageSize::Size512 => write!(f, "512x512"),
            ImageSize::Size1024 => write!(f, "1024x1024"),
            ImageSize::Size1792x1024 => write!(f, "1792x1024"),
            ImageSize::Size1024x1792 => write!(f, "1024x1792"),
        }
    }
}

/// Image quality options (DALL-E 3 only).
#[derive(Debug, Clone, Deserialize, Default)]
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

/// Image style options (DALL-E 3 only).
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ImageStyle {
    #[default]
    Vivid,
    Natural,
}

impl std::fmt::Display for ImageStyle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageStyle::Vivid => write!(f, "vivid"),
            ImageStyle::Natural => write!(f, "natural"),
        }
    }
}

/// Response format options.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ResponseFormat {
    #[default]
    Url,
    B64Json,
}

impl std::fmt::Display for ResponseFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResponseFormat::Url => write!(f, "url"),
            ResponseFormat::B64Json => write!(f, "b64_json"),
        }
    }
}

/// Arguments for image generation.
#[derive(Debug, Deserialize)]
struct ImageGenerateArgs {
    /// The prompt to generate an image from.
    prompt: String,
    /// The model to use (dall-e-2 or dall-e-3).
    #[serde(default)]
    model: DalleModel,
    /// The size of the generated image.
    #[serde(default)]
    size: ImageSize,
    /// The quality of the image (DALL-E 3 only).
    #[serde(default)]
    quality: ImageQuality,
    /// The style of the image (DALL-E 3 only).
    #[serde(default)]
    style: ImageStyle,
    /// Optional path to save the image to disk.
    output_path: Option<String>,
    /// Number of images to generate (1-10, DALL-E 2 only supports >1).
    #[serde(default = "default_n")]
    n: u8,
}

fn default_n() -> u8 {
    1
}

/// OpenAI API request body.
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

/// OpenAI API response.
#[derive(Debug, Deserialize)]
struct OpenAIImageResponse {
    created: u64,
    data: Vec<ImageData>,
}

/// Image data from OpenAI response.
#[derive(Debug, Deserialize)]
struct ImageData {
    url: Option<String>,
    b64_json: Option<String>,
    revised_prompt: Option<String>,
}

impl ImageGenerateHandler {
    /// Create a new image generation handler.
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(120))
                .build()
                .unwrap_or_else(|_| reqwest::Client::new()),
        }
    }

    /// Get API key from environment or config.
    fn get_api_key(&self) -> Option<String> {
        // Try environment variable first
        if let Ok(key) = std::env::var("OPENAI_API_KEY")
            && !key.is_empty()
        {
            return Some(key);
        }

        // Try cortex_OPENAI_API_KEY
        if let Ok(key) = std::env::var("cortex_OPENAI_API_KEY")
            && !key.is_empty()
        {
            return Some(key);
        }

        None
    }

    /// Generate image using OpenAI API.
    async fn generate_image(&self, args: &ImageGenerateArgs) -> Result<ToolResult> {
        let api_key = match self.get_api_key() {
            Some(key) => key,
            None => {
                return Ok(ToolResult::error(
                    "OpenAI API key not found. Run 'cortex login' to configure your API key, or set the OPENAI_API_KEY environment variable.",
                ));
            }
        };

        // Validate model-specific parameters
        let (quality, style) = match args.model {
            DalleModel::DallE3 => (Some(args.quality.to_string()), Some(args.style.to_string())),
            DalleModel::DallE2 => (None, None),
        };

        // Validate size for model
        let size_valid = match args.model {
            DalleModel::DallE3 => matches!(
                args.size,
                ImageSize::Size1024 | ImageSize::Size1792x1024 | ImageSize::Size1024x1792
            ),
            DalleModel::DallE2 => matches!(
                args.size,
                ImageSize::Size256 | ImageSize::Size512 | ImageSize::Size1024
            ),
        };

        if !size_valid {
            return Ok(ToolResult::error(format!(
                "Invalid size '{}' for model '{}'. DALL-E 3 supports: 1024x1024, 1792x1024, 1024x1792. DALL-E 2 supports: 256x256, 512x512, 1024x1024.",
                args.size, args.model
            )));
        }

        // Validate n parameter
        let n = match args.model {
            DalleModel::DallE3 => {
                if args.n != 1 {
                    tracing::warn!("DALL-E 3 only supports n=1, ignoring n={}", args.n);
                }
                1
            }
            DalleModel::DallE2 => args.n.clamp(1, 10),
        };

        // Determine response format based on whether we need to save to disk
        let response_format = if args.output_path.is_some() {
            "b64_json"
        } else {
            "url"
        };

        let request_body = OpenAIImageRequest {
            model: args.model.to_string(),
            prompt: args.prompt.clone(),
            n,
            size: args.size.to_string(),
            quality,
            style,
            response_format: response_format.to_string(),
        };

        tracing::debug!("Sending image generation request: {:?}", request_body);

        let response = self
            .client
            .post("https://api.openai.com/v1/images/generations")
            .header("Authorization", format!("Bearer {}", api_key))
            .header("Content-Type", "application/json")
            .json(&request_body)
            .send()
            .await;

        let response = match response {
            Ok(r) => r,
            Err(e) => {
                return Ok(ToolResult::error(format!(
                    "Failed to send request to OpenAI: {}",
                    e
                )));
            }
        };

        let status = response.status();
        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Ok(ToolResult::error(format!(
                "OpenAI API error ({}): {}",
                status, error_text
            )));
        }

        let api_response: OpenAIImageResponse = match response.json().await {
            Ok(r) => r,
            Err(e) => {
                return Ok(ToolResult::error(format!(
                    "Failed to parse OpenAI response: {}",
                    e
                )));
            }
        };

        // Process the response
        let mut results = Vec::new();

        for (i, image_data) in api_response.data.iter().enumerate() {
            let image_info = if let Some(ref output_path) = args.output_path {
                // Save to disk
                if let Some(b64_data) = &image_data.b64_json {
                    let path = if api_response.data.len() > 1 {
                        // Add index to filename for multiple images
                        let path = Path::new(output_path);
                        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("image");
                        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("png");
                        let parent = path.parent().unwrap_or(Path::new("."));
                        parent.join(format!("{}_{}.{}", stem, i + 1, ext))
                    } else {
                        Path::new(output_path).to_path_buf()
                    };

                    match base64::engine::general_purpose::STANDARD.decode(b64_data) {
                        Ok(image_bytes) => {
                            // Create parent directories if needed
                            if let Some(parent) = path.parent() {
                                let _ = std::fs::create_dir_all(parent);
                            }

                            match std::fs::write(&path, &image_bytes) {
                                Ok(_) => {
                                    format!(
                                        "Image {} saved to: {} ({} bytes)",
                                        i + 1,
                                        path.display(),
                                        image_bytes.len()
                                    )
                                }
                                Err(e) => {
                                    format!("Failed to save image {}: {}", i + 1, e)
                                }
                            }
                        }
                        Err(e) => {
                            format!("Failed to decode base64 for image {}: {}", i + 1, e)
                        }
                    }
                } else {
                    format!("No base64 data available for image {}", i + 1)
                }
            } else if let Some(url) = &image_data.url {
                // Return URL
                format!("Image {} URL: {}", i + 1, url)
            } else if let Some(b64_data) = &image_data.b64_json {
                // Return base64 preview
                format!(
                    "Image {} base64 (first 100 chars): {}...",
                    i + 1,
                    &b64_data[..std::cmp::min(100, b64_data.len())]
                )
            } else {
                format!("No data available for image {}", i + 1)
            };

            // Include revised prompt if available (DALL-E 3)
            let revised_info = if let Some(revised) = &image_data.revised_prompt {
                format!("\nRevised prompt: {}", revised)
            } else {
                String::new()
            };

            results.push(format!("{}{}", image_info, revised_info));
        }

        let output = format!(
            "✓ Generated {} image(s) using {}\n\nPrompt: {}\n\n{}",
            api_response.data.len(),
            args.model,
            args.prompt,
            results.join("\n\n")
        );

        Ok(ToolResult::success(output))
    }
}

impl Default for ImageGenerateHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ToolHandler for ImageGenerateHandler {
    fn name(&self) -> &str {
        "ImageGenerate"
    }

    async fn execute(&self, arguments: Value, _context: &ToolContext) -> Result<ToolResult> {
        let args: ImageGenerateArgs = match serde_json::from_value(arguments) {
            Ok(a) => a,
            Err(e) => {
                return Ok(ToolResult::error(format!("Invalid arguments: {}", e)));
            }
        };

        // Validate prompt
        if args.prompt.trim().is_empty() {
            return Ok(ToolResult::error("Prompt cannot be empty"));
        }

        // Check prompt length (DALL-E 3 has 4000 char limit, DALL-E 2 has 1000 char limit)
        let max_len = match args.model {
            DalleModel::DallE3 => 4000,
            DalleModel::DallE2 => 1000,
        };

        if args.prompt.len() > max_len {
            return Ok(ToolResult::error(format!(
                "Prompt too long ({} chars). {} supports max {} characters.",
                args.prompt.len(),
                args.model,
                max_len
            )));
        }

        self.generate_image(&args).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_dalle_model_display() {
        assert_eq!(DalleModel::DallE3.to_string(), "dall-e-3");
        assert_eq!(DalleModel::DallE2.to_string(), "dall-e-2");
    }

    #[test]
    fn test_image_size_display() {
        assert_eq!(ImageSize::Size256.to_string(), "256x256");
        assert_eq!(ImageSize::Size512.to_string(), "512x512");
        assert_eq!(ImageSize::Size1024.to_string(), "1024x1024");
        assert_eq!(ImageSize::Size1792x1024.to_string(), "1792x1024");
        assert_eq!(ImageSize::Size1024x1792.to_string(), "1024x1792");
    }

    #[test]
    fn test_image_quality_display() {
        assert_eq!(ImageQuality::Standard.to_string(), "standard");
        assert_eq!(ImageQuality::Hd.to_string(), "hd");
    }

    #[test]
    fn test_image_style_display() {
        assert_eq!(ImageStyle::Vivid.to_string(), "vivid");
        assert_eq!(ImageStyle::Natural.to_string(), "natural");
    }

    #[test]
    fn test_args_deserialization() {
        let json = json!({
            "prompt": "A sunset over mountains",
            "model": "dall-e-3",
            "size": "1024x1024",
            "quality": "hd",
            "style": "vivid"
        });

        let args: ImageGenerateArgs = serde_json::from_value(json).unwrap();
        assert_eq!(args.prompt, "A sunset over mountains");
        assert!(matches!(args.model, DalleModel::DallE3));
        assert!(matches!(args.size, ImageSize::Size1024));
        assert!(matches!(args.quality, ImageQuality::Hd));
        assert!(matches!(args.style, ImageStyle::Vivid));
    }

    #[test]
    fn test_args_defaults() {
        let json = json!({
            "prompt": "A simple test"
        });

        let args: ImageGenerateArgs = serde_json::from_value(json).unwrap();
        assert!(matches!(args.model, DalleModel::DallE3));
        assert!(matches!(args.size, ImageSize::Size1024));
        assert!(matches!(args.quality, ImageQuality::Standard));
        assert!(matches!(args.style, ImageStyle::Vivid));
        assert_eq!(args.n, 1);
    }
}
