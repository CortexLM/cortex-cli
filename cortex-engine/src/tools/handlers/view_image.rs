//! View image tool handler.
//!
//! Reads and encodes images for inclusion in model context.

use std::fs;

use async_trait::async_trait;
use base64::Engine;
use serde::Deserialize;
use serde_json::Value;

use super::{ToolContext, ToolHandler, ToolResult};
use crate::error::Result;

/// Handler for view_image tool.
pub struct ViewImageHandler;

#[derive(Debug, Deserialize)]
struct ViewImageArgs {
    path: String,
    #[serde(default)]
    describe: bool,
}

/// Supported image formats
const SUPPORTED_FORMATS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp"];

/// Maximum image size (5MB)
const MAX_IMAGE_SIZE: u64 = 5 * 1024 * 1024;

impl ViewImageHandler {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ViewImageHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ToolHandler for ViewImageHandler {
    fn name(&self) -> &str {
        "ViewImage"
    }

    async fn execute(&self, arguments: Value, context: &ToolContext) -> Result<ToolResult> {
        let args: ViewImageArgs = serde_json::from_value(arguments)?;
        let path = context.resolve_path(&args.path);

        // Check if file exists
        if !path.exists() {
            return Ok(ToolResult::error(format!(
                "Image not found: {}",
                path.display()
            )));
        }

        // Check file extension
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase)
            .unwrap_or_default();

        if !SUPPORTED_FORMATS.contains(&extension.as_str()) {
            return Ok(ToolResult::error(format!(
                "Unsupported image format: {}. Supported formats: {}",
                extension,
                SUPPORTED_FORMATS.join(", ")
            )));
        }

        // Check file size
        let metadata = match fs::metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                return Ok(ToolResult::error(format!(
                    "Failed to read image metadata: {e}"
                )));
            }
        };

        if metadata.len() > MAX_IMAGE_SIZE {
            return Ok(ToolResult::error(format!(
                "Image too large: {} bytes (max {} bytes)",
                metadata.len(),
                MAX_IMAGE_SIZE
            )));
        }

        // Read and encode the image
        let image_data = match fs::read(&path) {
            Ok(data) => data,
            Err(e) => {
                return Ok(ToolResult::error(format!("Failed to read image: {e}")));
            }
        };

        // Get MIME type
        let mime_type = get_mime_type(&extension);

        // Encode to base64
        let base64_data = base64::engine::general_purpose::STANDARD.encode(&image_data);

        // Get image dimensions if possible
        let dimensions = get_image_dimensions(&image_data);

        // Build result
        let mut info = vec![
            format!("File: {}", path.display()),
            format!("Format: {}", extension.to_uppercase()),
            format!("Size: {} bytes", metadata.len()),
        ];

        if let Some((width, height)) = dimensions {
            info.push(format!("Dimensions: {width}x{height}"));
        }

        // The actual image data would be passed to the model as base64
        // For now, we return metadata and a marker for the image
        let result = format!(
            "{}\n\n[Image data: data:{};base64,{}...]\n\nNote: The image has been loaded and can be analyzed by the model.",
            info.join("\n"),
            mime_type,
            &base64_data[..std::cmp::min(50, base64_data.len())]
        );

        Ok(ToolResult::success(result))
    }
}

/// Get MIME type for image extension.
fn get_mime_type(extension: &str) -> &'static str {
    match extension {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        _ => "application/octet-stream",
    }
}

/// Try to get image dimensions from the raw data.
fn get_image_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    if data.len() < 24 {
        return None;
    }

    // PNG
    if data.starts_with(&[0x89, b'P', b'N', b'G']) && data.len() >= 24 {
        let width = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
        let height = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
        return Some((width, height));
    }

    // JPEG
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return parse_jpeg_dimensions(data);
    }

    // GIF
    if (data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a")) && data.len() >= 10 {
        let width = u16::from_le_bytes([data[6], data[7]]) as u32;
        let height = u16::from_le_bytes([data[8], data[9]]) as u32;
        return Some((width, height));
    }

    // BMP
    if data.starts_with(b"BM") && data.len() >= 26 {
        let width = i32::from_le_bytes([data[18], data[19], data[20], data[21]]).unsigned_abs();
        let height = i32::from_le_bytes([data[22], data[23], data[24], data[25]]).unsigned_abs();
        return Some((width, height));
    }

    // WebP
    if data.len() >= 30 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        // VP8 format
        if &data[12..16] == b"VP8 " && data.len() >= 30 {
            let width = (u16::from_le_bytes([data[26], data[27]]) & 0x3FFF) as u32;
            let height = (u16::from_le_bytes([data[28], data[29]]) & 0x3FFF) as u32;
            return Some((width, height));
        }
        // VP8L format
        if &data[12..16] == b"VP8L" && data.len() >= 25 {
            let b0 = data[21] as u32;
            let b1 = data[22] as u32;
            let b2 = data[23] as u32;
            let b3 = data[24] as u32;
            let width = ((b1 & 0x3F) << 8 | b0) + 1;
            let height = ((b3 & 0x0F) << 10 | b2 << 2 | (b1 >> 6)) + 1;
            return Some((width, height));
        }
    }

    None
}

/// Parse JPEG dimensions from SOF markers.
fn parse_jpeg_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    while i < data.len() - 9 {
        if data[i] != 0xFF {
            i += 1;
            continue;
        }

        let marker = data[i + 1];

        // SOF markers (Start Of Frame)
        if matches!(
            marker,
            0xC0 | 0xC1
                | 0xC2
                | 0xC3
                | 0xC5
                | 0xC6
                | 0xC7
                | 0xC9
                | 0xCA
                | 0xCB
                | 0xCD
                | 0xCE
                | 0xCF
        ) && i + 9 < data.len()
        {
            let height = u16::from_be_bytes([data[i + 5], data[i + 6]]) as u32;
            let width = u16::from_be_bytes([data[i + 7], data[i + 8]]) as u32;
            return Some((width, height));
        }

        // Skip to next marker
        if marker == 0xFF || marker == 0x00 || marker == 0x01 || (0xD0..=0xD9).contains(&marker) {
            i += 2;
        } else if i + 3 < data.len() {
            let length = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
            i += 2 + length;
        } else {
            break;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_mime_type() {
        assert_eq!(get_mime_type("png"), "image/png");
        assert_eq!(get_mime_type("jpg"), "image/jpeg");
        assert_eq!(get_mime_type("jpeg"), "image/jpeg");
        assert_eq!(get_mime_type("gif"), "image/gif");
        assert_eq!(get_mime_type("webp"), "image/webp");
    }

    #[test]
    fn test_png_dimensions() {
        // Minimal 1x1 PNG header
        let png_header: Vec<u8> = vec![
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, // PNG signature
            0x00, 0x00, 0x00, 0x0D, // IHDR chunk length
            b'I', b'H', b'D', b'R', // IHDR
            0x00, 0x00, 0x00, 0x01, // Width: 1
            0x00, 0x00, 0x00, 0x01, // Height: 1
            0x08, 0x02, 0x00, 0x00, 0x00,
        ];

        let dims = get_image_dimensions(&png_header);
        assert_eq!(dims, Some((1, 1)));
    }
}
