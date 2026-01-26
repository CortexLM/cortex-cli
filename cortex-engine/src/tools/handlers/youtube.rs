//! YouTube transcript tool handler.
//!
//! Fetches transcripts from YouTube videos using various URL formats
//! and the YouTube timedtext API.

use async_trait::async_trait;
use regex::Regex;
use serde::Deserialize;
use serde_json::Value;
use std::sync::LazyLock;

use super::{ToolContext, ToolHandler, ToolResult};
use crate::error::{CortexError, Result};
use cortex_common::create_client_builder;

/// Handler for YouTube transcript tool.
pub struct YoutubeTranscriptHandler {
    client: reqwest::Client,
}

#[derive(Debug, Deserialize)]
struct YoutubeArgs {
    /// YouTube URL (supports watch, embed, shorts, youtu.be formats)
    url: String,
    /// Whether to include timestamps in the output
    #[serde(default)]
    with_timestamps: bool,
    /// Preferred language code for captions (e.g., "en", "es", "fr")
    #[serde(default)]
    language: Option<String>,
}

/// Regex patterns for extracting YouTube video IDs
static VIDEO_ID_PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    vec![
        // Standard watch URL: youtube.com/watch?v=VIDEO_ID
        Regex::new(r"(?:youtube\.com/watch\?.*v=|youtube\.com/watch\?v=)([a-zA-Z0-9_-]{11})")
            .unwrap(),
        // Short URL: youtu.be/VIDEO_ID
        Regex::new(r"youtu\.be/([a-zA-Z0-9_-]{11})").unwrap(),
        // Embed URL: youtube.com/embed/VIDEO_ID
        Regex::new(r"youtube\.com/embed/([a-zA-Z0-9_-]{11})").unwrap(),
        // Shorts URL: youtube.com/shorts/VIDEO_ID
        Regex::new(r"youtube\.com/shorts/([a-zA-Z0-9_-]{11})").unwrap(),
        // Live URL: youtube.com/live/VIDEO_ID
        Regex::new(r"youtube\.com/live/([a-zA-Z0-9_-]{11})").unwrap(),
        // YouTube Music: music.youtube.com/watch?v=VIDEO_ID
        Regex::new(r"music\.youtube\.com/watch\?.*v=([a-zA-Z0-9_-]{11})").unwrap(),
        // Nocookie embed: youtube-nocookie.com/embed/VIDEO_ID
        Regex::new(r"youtube-nocookie\.com/embed/([a-zA-Z0-9_-]{11})").unwrap(),
    ]
});

impl YoutubeTranscriptHandler {
    pub fn new() -> Self {
        // Use a browser-like user agent for YouTube to avoid bot detection
        Self {
            client: create_client_builder()
                .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
                .build()
                .expect("HTTP client"),
        }
    }

    /// Extract video ID from various YouTube URL formats
    fn extract_video_id(url: &str) -> Option<String> {
        for pattern in VIDEO_ID_PATTERNS.iter() {
            if let Some(captures) = pattern.captures(url) {
                if let Some(id) = captures.get(1) {
                    return Some(id.as_str().to_string());
                }
            }
        }
        None
    }

    /// Fetch the video page and extract caption track info
    async fn get_caption_tracks(&self, video_id: &str) -> Result<Vec<CaptionTrack>> {
        let url = format!("https://www.youtube.com/watch?v={video_id}");

        let response = self.client.get(&url).send().await?;
        if !response.status().is_success() {
            return Err(CortexError::Internal(format!(
                "Failed to fetch video page: HTTP {}",
                response.status()
            )));
        }

        let html = response.text().await?;

        // Extract captions from ytInitialPlayerResponse
        let caption_regex = Regex::new(r#""captionTracks"\s*:\s*(\[.*?\])"#)
            .map_err(|e| CortexError::Internal(format!("Regex error: {e}")))?;

        if let Some(captures) = caption_regex.captures(&html) {
            if let Some(json_str) = captures.get(1) {
                // Parse the JSON array of caption tracks
                if let Ok(tracks) = serde_json::from_str::<Vec<CaptionTrack>>(json_str.as_str()) {
                    return Ok(tracks);
                }
            }
        }

        // Alternative: try to find captions in different format
        let alt_regex =
            Regex::new(r#"playerCaptionsTracklistRenderer.*?"captionTracks"\s*:\s*(\[.*?\])"#)
                .map_err(|e| CortexError::Internal(format!("Regex error: {e}")))?;
        if let Some(captures) = alt_regex.captures(&html) {
            if let Some(json_str) = captures.get(1) {
                if let Ok(tracks) = serde_json::from_str::<Vec<CaptionTrack>>(json_str.as_str()) {
                    return Ok(tracks);
                }
            }
        }

        Ok(vec![])
    }

    /// Fetch and parse transcript from caption URL
    async fn fetch_transcript(&self, caption_url: &str, with_timestamps: bool) -> Result<String> {
        // Add format parameter to get XML
        let url = if caption_url.contains('?') {
            format!("{caption_url}&fmt=srv3")
        } else {
            format!("{caption_url}?fmt=srv3")
        };

        let response = self.client.get(&url).send().await?;
        if !response.status().is_success() {
            return Err(CortexError::Internal(format!(
                "Failed to fetch transcript: HTTP {}",
                response.status()
            )));
        }

        let xml = response.text().await?;
        self.parse_transcript_xml(&xml, with_timestamps)
    }

    /// Parse YouTube transcript XML format
    fn parse_transcript_xml(&self, xml: &str, with_timestamps: bool) -> Result<String> {
        let mut result = String::new();

        // Parse <text> elements with start and dur attributes
        let text_regex =
            Regex::new(r#"<text\s+start="([^"]+)"(?:\s+dur="([^"]*)")?>([^<]*)</text>"#)
                .map_err(|e| CortexError::Internal(format!("Regex error: {e}")))?;

        for captures in text_regex.captures_iter(xml) {
            let start = captures.get(1).map(|m| m.as_str()).unwrap_or("0");
            let text = captures.get(3).map(|m| m.as_str()).unwrap_or("");

            // Decode HTML entities
            let decoded_text = self.decode_html_entities(text);
            let cleaned_text = decoded_text.trim();

            if cleaned_text.is_empty() {
                continue;
            }

            if with_timestamps {
                // Format timestamp as [MM:SS] or [HH:MM:SS]
                if let Ok(seconds) = start.parse::<f64>() {
                    let timestamp = self.format_timestamp(seconds);
                    result.push_str(&format!("[{timestamp}] {cleaned_text}\n"));
                } else {
                    result.push_str(&format!("{cleaned_text}\n"));
                }
            } else {
                result.push_str(cleaned_text);
                result.push(' ');
            }
        }

        if result.is_empty() {
            return Err(CortexError::Internal(
                "No transcript text found in response".to_string(),
            ));
        }

        // Clean up extra whitespace for non-timestamp version
        if !with_timestamps {
            result = result.split_whitespace().collect::<Vec<_>>().join(" ");
        }

        Ok(result)
    }

    /// Decode common HTML entities
    fn decode_html_entities(&self, text: &str) -> String {
        text.replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&apos;", "'")
            .replace("&#x27;", "'")
            .replace("&nbsp;", " ")
            .replace("\\n", "\n")
            .replace("\\\"", "\"")
    }

    /// Format seconds as timestamp string
    fn format_timestamp(&self, seconds: f64) -> String {
        let total_seconds = seconds as u64;
        let hours = total_seconds / 3600;
        let minutes = (total_seconds % 3600) / 60;
        let secs = total_seconds % 60;

        if hours > 0 {
            format!("{hours:02}:{minutes:02}:{secs:02}")
        } else {
            format!("{minutes:02}:{secs:02}")
        }
    }

    /// Select best caption track based on language preference
    fn select_caption_track<'a>(
        &self,
        tracks: &'a [CaptionTrack],
        preferred_lang: Option<&str>,
    ) -> Option<&'a CaptionTrack> {
        if tracks.is_empty() {
            return None;
        }

        // If language preference specified, try to find it
        if let Some(lang) = preferred_lang {
            // First try exact match
            if let Some(track) = tracks.iter().find(|t| t.language_code == lang) {
                return Some(track);
            }
            // Try prefix match (e.g., "en" matches "en-US")
            if let Some(track) = tracks.iter().find(|t| t.language_code.starts_with(lang)) {
                return Some(track);
            }
        }

        // Prefer English if no preference or preference not found
        if let Some(track) = tracks.iter().find(|t| t.language_code.starts_with("en")) {
            return Some(track);
        }

        // Return first available track
        tracks.first()
    }
}

impl Default for YoutubeTranscriptHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CaptionTrack {
    base_url: String,
    #[serde(default)]
    language_code: String,
    #[serde(default)]
    name: Option<CaptionName>,
    #[serde(default)]
    kind: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CaptionName {
    #[serde(rename = "simpleText", default)]
    simple_text: Option<String>,
}

#[async_trait]
impl ToolHandler for YoutubeTranscriptHandler {
    fn name(&self) -> &str {
        "YoutubeTranscript"
    }

    async fn execute(&self, arguments: Value, _context: &ToolContext) -> Result<ToolResult> {
        let args: YoutubeArgs = serde_json::from_value(arguments)?;

        // Extract video ID from URL
        let video_id = match Self::extract_video_id(&args.url) {
            Some(id) => id,
            None => {
                return Ok(ToolResult::error(format!(
                    "Could not extract video ID from URL: {}\n\n\
                    Supported formats:\n\
                    - https://www.youtube.com/watch?v=VIDEO_ID\n\
                    - https://youtu.be/VIDEO_ID\n\
                    - https://www.youtube.com/embed/VIDEO_ID\n\
                    - https://www.youtube.com/shorts/VIDEO_ID\n\
                    - https://www.youtube.com/live/VIDEO_ID",
                    args.url
                )));
            }
        };

        // Get available caption tracks
        let tracks = match self.get_caption_tracks(&video_id).await {
            Ok(t) => t,
            Err(e) => {
                return Ok(ToolResult::error(format!(
                    "Failed to fetch video info: {e}"
                )));
            }
        };

        if tracks.is_empty() {
            return Ok(ToolResult::error(format!(
                "No captions available for video: {video_id}\n\n\
                This video may not have captions enabled, or the captions may be auto-generated \
                and not accessible. Try a different video or check if captions are available on YouTube."
            )));
        }

        // Select best caption track
        let track = match self.select_caption_track(&tracks, args.language.as_deref()) {
            Some(t) => t,
            None => {
                return Ok(ToolResult::error("No suitable caption track found"));
            }
        };

        // Get language info for output
        let lang_name = track
            .name
            .as_ref()
            .and_then(|n| n.simple_text.as_ref())
            .map(|s| s.as_str())
            .unwrap_or(&track.language_code);

        // Fetch and parse transcript
        match self
            .fetch_transcript(&track.base_url, args.with_timestamps)
            .await
        {
            Ok(transcript) => {
                let header = format!(
                    "YouTube Transcript for video: {video_id}\n\
                    Language: {lang_name}\n\
                    URL: https://www.youtube.com/watch?v={video_id}\n\
                    ---\n\n"
                );
                Ok(ToolResult::success(format!("{header}{transcript}")))
            }
            Err(e) => Ok(ToolResult::error(format!(
                "Failed to fetch transcript: {e}"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_video_id_watch() {
        let url = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";
        assert_eq!(
            YoutubeTranscriptHandler::extract_video_id(url),
            Some("dQw4w9WgXcQ".to_string())
        );
    }

    #[test]
    fn test_extract_video_id_watch_with_params() {
        let url = "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=120";
        assert_eq!(
            YoutubeTranscriptHandler::extract_video_id(url),
            Some("dQw4w9WgXcQ".to_string())
        );
    }

    #[test]
    fn test_extract_video_id_short_url() {
        let url = "https://youtu.be/dQw4w9WgXcQ";
        assert_eq!(
            YoutubeTranscriptHandler::extract_video_id(url),
            Some("dQw4w9WgXcQ".to_string())
        );
    }

    #[test]
    fn test_extract_video_id_embed() {
        let url = "https://www.youtube.com/embed/dQw4w9WgXcQ";
        assert_eq!(
            YoutubeTranscriptHandler::extract_video_id(url),
            Some("dQw4w9WgXcQ".to_string())
        );
    }

    #[test]
    fn test_extract_video_id_shorts() {
        let url = "https://www.youtube.com/shorts/dQw4w9WgXcQ";
        assert_eq!(
            YoutubeTranscriptHandler::extract_video_id(url),
            Some("dQw4w9WgXcQ".to_string())
        );
    }

    #[test]
    fn test_extract_video_id_live() {
        let url = "https://www.youtube.com/live/dQw4w9WgXcQ";
        assert_eq!(
            YoutubeTranscriptHandler::extract_video_id(url),
            Some("dQw4w9WgXcQ".to_string())
        );
    }

    #[test]
    fn test_extract_video_id_invalid() {
        let url = "https://example.com/video";
        assert_eq!(YoutubeTranscriptHandler::extract_video_id(url), None);
    }

    #[test]
    fn test_format_timestamp_minutes() {
        let handler = YoutubeTranscriptHandler::new();
        assert_eq!(handler.format_timestamp(65.5), "01:05");
        assert_eq!(handler.format_timestamp(0.0), "00:00");
        assert_eq!(handler.format_timestamp(599.0), "09:59");
    }

    #[test]
    fn test_format_timestamp_hours() {
        let handler = YoutubeTranscriptHandler::new();
        assert_eq!(handler.format_timestamp(3661.0), "01:01:01");
        assert_eq!(handler.format_timestamp(7200.0), "02:00:00");
    }

    #[test]
    fn test_decode_html_entities() {
        let handler = YoutubeTranscriptHandler::new();
        assert_eq!(
            handler.decode_html_entities("Hello &amp; World"),
            "Hello & World"
        );
        assert_eq!(handler.decode_html_entities("&lt;tag&gt;"), "<tag>");
        assert_eq!(handler.decode_html_entities("It&#39;s"), "It's");
    }

    #[test]
    fn test_parse_transcript_xml() {
        let handler = YoutubeTranscriptHandler::new();
        let xml = r#"<text start="0.5" dur="2.0">Hello World</text><text start="2.5" dur="1.5">Testing</text>"#;

        let result = handler.parse_transcript_xml(xml, false).unwrap();
        assert_eq!(result, "Hello World Testing");

        let result_ts = handler.parse_transcript_xml(xml, true).unwrap();
        assert!(result_ts.contains("[00:00]"));
        assert!(result_ts.contains("[00:02]"));
    }
}
