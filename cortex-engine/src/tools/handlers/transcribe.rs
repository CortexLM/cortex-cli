//! Audio Transcription Tool Handler.
//!
//! Multi-provider speech-to-text transcription supporting:
//! - OpenAI Whisper API
//! - Local Whisper (whisper.cpp via whisper-rs)
//! - AssemblyAI
//! - Deepgram

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::multipart::{Form, Part};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::process::Command;

use super::{ToolContext, ToolHandler, ToolResult};
use crate::error::Result;
use crate::tools::spec::ToolDefinition;

// ============================================================================
// Constants
// ============================================================================

/// Supported audio formats for transcription.
const SUPPORTED_FORMATS: &[&str] = &[
    "mp3", "mp4", "mpeg", "mpga", "m4a", "wav", "webm", "ogg", "flac", "aac",
];

/// Video formats that need audio extraction.
const VIDEO_FORMATS: &[&str] = &["mp4", "mkv", "avi", "mov", "webm", "flv", "wmv"];

/// Maximum audio file size for OpenAI (25MB).
const MAX_OPENAI_SIZE: u64 = 25 * 1024 * 1024;

/// Maximum audio file size for AssemblyAI (5GB).
const MAX_ASSEMBLYAI_SIZE: u64 = 5 * 1024 * 1024 * 1024;

/// Maximum audio file size for Deepgram (2GB).
const MAX_DEEPGRAM_SIZE: u64 = 2 * 1024 * 1024 * 1024;

/// Default timeout for transcription requests (10 minutes).
const DEFAULT_TIMEOUT_SECS: u64 = 600;

// ============================================================================
// Types and Enums
// ============================================================================

/// Transcription provider options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TranscribeProvider {
    /// OpenAI Whisper API (default).
    #[default]
    OpenAI,
    /// Local Whisper using whisper.cpp.
    Local,
    /// AssemblyAI transcription service.
    AssemblyAI,
    /// Deepgram transcription service.
    Deepgram,
}

impl std::fmt::Display for TranscribeProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OpenAI => write!(f, "openai"),
            Self::Local => write!(f, "local"),
            Self::AssemblyAI => write!(f, "assemblyai"),
            Self::Deepgram => write!(f, "deepgram"),
        }
    }
}

impl std::str::FromStr for TranscribeProvider {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "openai" | "whisper" => Ok(Self::OpenAI),
            "local" | "whisper-local" | "whisper.cpp" => Ok(Self::Local),
            "assemblyai" | "assembly" => Ok(Self::AssemblyAI),
            "deepgram" => Ok(Self::Deepgram),
            _ => Err(format!(
                "Unknown provider: {}. Valid options: openai, local, assemblyai, deepgram",
                s
            )),
        }
    }
}

/// Local Whisper model sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WhisperModel {
    /// Tiny model (~75MB).
    Tiny,
    /// Base model (~140MB).
    Base,
    /// Small model (~460MB).
    #[default]
    Small,
    /// Medium model (~1.5GB).
    Medium,
    /// Large model (~3GB).
    Large,
    /// Large-v2 model (~3GB).
    LargeV2,
    /// Large-v3 model (~3GB).
    LargeV3,
}

impl std::fmt::Display for WhisperModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Tiny => write!(f, "tiny"),
            Self::Base => write!(f, "base"),
            Self::Small => write!(f, "small"),
            Self::Medium => write!(f, "medium"),
            Self::Large => write!(f, "large"),
            Self::LargeV2 => write!(f, "large-v2"),
            Self::LargeV3 => write!(f, "large-v3"),
        }
    }
}

impl std::str::FromStr for WhisperModel {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "tiny" => Ok(Self::Tiny),
            "base" => Ok(Self::Base),
            "small" => Ok(Self::Small),
            "medium" => Ok(Self::Medium),
            "large" => Ok(Self::Large),
            "large-v2" | "largev2" => Ok(Self::LargeV2),
            "large-v3" | "largev3" => Ok(Self::LargeV3),
            _ => Err(format!(
                "Unknown model: {}. Valid options: tiny, base, small, medium, large, large-v2, large-v3",
                s
            )),
        }
    }
}

/// Transcription request parameters.
#[derive(Debug, Clone, Deserialize)]
pub struct TranscribeRequest {
    /// Path to the audio/video file to transcribe.
    pub file_path: PathBuf,
    /// Transcription provider to use.
    #[serde(default)]
    pub provider: TranscribeProvider,
    /// Language code (ISO-639-1, e.g., "en", "es", "fr").
    /// Auto-detected if not specified.
    #[serde(default)]
    pub language: Option<String>,
    /// Include timestamps in the output.
    #[serde(default)]
    pub timestamps: bool,
    /// Enable speaker diarization (who said what).
    #[serde(default)]
    pub speaker_diarization: bool,
    /// Translate non-English audio to English.
    #[serde(default)]
    pub translate_to_english: bool,
    /// Local Whisper model to use (only for Local provider).
    #[serde(default)]
    pub model: Option<String>,
    /// Optional prompt to guide transcription style.
    #[serde(default)]
    pub prompt: Option<String>,
    /// Response format for OpenAI (json, text, srt, verbose_json, vtt).
    #[serde(default = "default_response_format")]
    pub response_format: String,
    /// Temperature for sampling (0.0 to 1.0).
    #[serde(default)]
    pub temperature: Option<f32>,
    /// Word-level timestamps (for supported providers).
    #[serde(default)]
    pub word_timestamps: bool,
}

fn default_response_format() -> String {
    "verbose_json".to_string()
}

/// Transcription result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscribeResult {
    /// Full transcribed text.
    pub text: String,
    /// Transcription segments with timing information.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub segments: Option<Vec<Segment>>,
    /// Detected or specified language.
    pub language: String,
    /// Audio duration in seconds.
    pub duration: f64,
    /// Provider used for transcription.
    pub provider: String,
    /// Word-level timestamps if requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<Vec<Word>>,
}

/// A transcription segment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Segment {
    /// Start time in seconds.
    pub start: f64,
    /// End time in seconds.
    pub end: f64,
    /// Transcribed text for this segment.
    pub text: String,
    /// Speaker identifier (if diarization enabled).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    /// Confidence score (0.0 to 1.0).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
}

/// A word with timing information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Word {
    /// The word text.
    pub word: String,
    /// Start time in seconds.
    pub start: f64,
    /// End time in seconds.
    pub end: f64,
    /// Confidence score.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    /// Speaker identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
}

// ============================================================================
// Handler Implementation
// ============================================================================

/// Handler for audio/video transcription.
pub struct TranscribeHandler {
    client: reqwest::Client,
}

impl TranscribeHandler {
    /// Create a new transcribe handler.
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS))
                .build()
                .unwrap_or_else(|_| reqwest::Client::new()),
        }
    }

    /// Get the tool definition for registration.
    pub fn definition() -> ToolDefinition {
        ToolDefinition::new(
            "Transcribe",
            "Transcribe audio or video files to text. Supports multiple providers: OpenAI Whisper, \
             Local Whisper (whisper.cpp), AssemblyAI, and Deepgram. Features include language detection, \
             timestamps, speaker diarization, and translation to English.",
            json!({
                "type": "object",
                "properties": {
                    "file_path": {
                        "type": "string",
                        "description": "Path to the audio or video file to transcribe. Supports: mp3, wav, m4a, mp4, webm, ogg, flac, etc."
                    },
                    "provider": {
                        "type": "string",
                        "enum": ["openai", "local", "assemblyai", "deepgram"],
                        "description": "Transcription provider. 'openai' uses Whisper API (requires OPENAI_API_KEY), 'local' uses whisper.cpp, 'assemblyai' (requires ASSEMBLYAI_API_KEY), 'deepgram' (requires DEEPGRAM_API_KEY). Default: openai"
                    },
                    "language": {
                        "type": "string",
                        "description": "Language code (ISO-639-1, e.g., 'en', 'es', 'fr'). Auto-detected if not specified."
                    },
                    "timestamps": {
                        "type": "boolean",
                        "description": "Include timestamps in the output. Default: false",
                        "default": false
                    },
                    "speaker_diarization": {
                        "type": "boolean",
                        "description": "Enable speaker diarization to identify who said what (AssemblyAI/Deepgram only). Default: false",
                        "default": false
                    },
                    "translate_to_english": {
                        "type": "boolean",
                        "description": "Translate non-English audio to English. Default: false",
                        "default": false
                    },
                    "model": {
                        "type": "string",
                        "description": "Model to use. For OpenAI: 'whisper-1'. For Local: 'tiny', 'base', 'small', 'medium', 'large', 'large-v2', 'large-v3'. Default varies by provider."
                    },
                    "prompt": {
                        "type": "string",
                        "description": "Optional prompt to guide transcription style (helps with names, technical terms, etc.)"
                    },
                    "word_timestamps": {
                        "type": "boolean",
                        "description": "Include word-level timestamps (for supported providers). Default: false",
                        "default": false
                    }
                },
                "required": ["file_path"]
            }),
        )
    }

    // ========================================================================
    // API Key Helpers
    // ========================================================================

    fn get_openai_key() -> Option<String> {
        std::env::var("OPENAI_API_KEY").ok()
    }

    fn get_assemblyai_key() -> Option<String> {
        std::env::var("ASSEMBLYAI_API_KEY").ok()
    }

    fn get_deepgram_key() -> Option<String> {
        std::env::var("DEEPGRAM_API_KEY").ok()
    }

    // ========================================================================
    // Validation Helpers
    // ========================================================================

    /// Validate and get file information.
    fn validate_audio_file(
        path: &Path,
        provider: TranscribeProvider,
    ) -> std::result::Result<AudioFileInfo, String> {
        // Check if file exists
        if !path.exists() {
            return Err(format!("File not found: {}", path.display()));
        }

        // Get file extension
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase)
            .unwrap_or_default();

        // Check if it's a supported format
        let is_video = VIDEO_FORMATS.contains(&extension.as_str());
        let is_audio = SUPPORTED_FORMATS.contains(&extension.as_str());

        if !is_audio && !is_video {
            return Err(format!(
                "Unsupported format: .{}. Supported audio formats: {}. Supported video formats: {}",
                extension,
                SUPPORTED_FORMATS.join(", "),
                VIDEO_FORMATS.join(", ")
            ));
        }

        // Get file size
        let metadata =
            fs::metadata(path).map_err(|e| format!("Failed to read file metadata: {e}"))?;
        let size = metadata.len();

        if size == 0 {
            return Err("File is empty".to_string());
        }

        // Check size limits based on provider
        let max_size = match provider {
            TranscribeProvider::OpenAI => MAX_OPENAI_SIZE,
            TranscribeProvider::Local => u64::MAX, // No limit for local
            TranscribeProvider::AssemblyAI => MAX_ASSEMBLYAI_SIZE,
            TranscribeProvider::Deepgram => MAX_DEEPGRAM_SIZE,
        };

        if size > max_size {
            return Err(format!(
                "File too large: {} bytes (max {} bytes for {})",
                size, max_size, provider
            ));
        }

        let needs_conversion = is_video || !SUPPORTED_FORMATS.contains(&extension.as_str());

        Ok(AudioFileInfo {
            path: path.to_path_buf(),
            extension,
            size,
            is_video,
            needs_conversion,
        })
    }

    /// Get MIME type for audio extension.
    fn get_mime_type(extension: &str) -> &'static str {
        match extension {
            "mp3" => "audio/mpeg",
            "mp4" | "m4a" => "audio/mp4",
            "mpeg" | "mpga" => "audio/mpeg",
            "wav" => "audio/wav",
            "webm" => "audio/webm",
            "ogg" => "audio/ogg",
            "flac" => "audio/flac",
            "aac" => "audio/aac",
            _ => "application/octet-stream",
        }
    }

    // ========================================================================
    // Audio Processing
    // ========================================================================

    /// Extract audio from video or convert to supported format using ffmpeg.
    async fn convert_audio(input: &Path, output: &Path) -> std::result::Result<(), String> {
        // Check if ffmpeg is available
        let ffmpeg_check = Command::new("ffmpeg")
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await;

        if ffmpeg_check.is_err() {
            return Err(
                "ffmpeg not found. Please install ffmpeg to process video files or unsupported audio formats."
                    .to_string(),
            );
        }

        // Convert to mp3 (widely supported)
        let status = Command::new("ffmpeg")
            .args([
                "-i",
                input.to_str().unwrap_or(""),
                "-vn", // No video
                "-acodec",
                "libmp3lame",
                "-ar",
                "16000", // 16kHz sample rate (optimal for speech)
                "-ac",
                "1", // Mono
                "-b:a",
                "64k", // 64kbps bitrate
                "-y",  // Overwrite output
                output.to_str().unwrap_or(""),
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .status()
            .await
            .map_err(|e| format!("Failed to run ffmpeg: {e}"))?;

        if !status.success() {
            return Err("ffmpeg conversion failed".to_string());
        }

        Ok(())
    }

    // ========================================================================
    // Provider Implementations
    // ========================================================================

    /// Transcribe using OpenAI Whisper API.
    async fn transcribe_openai(
        &self,
        file_info: &AudioFileInfo,
        request: &TranscribeRequest,
    ) -> std::result::Result<TranscribeResult, String> {
        let api_key = Self::get_openai_key()
            .ok_or_else(|| "OPENAI_API_KEY environment variable not set".to_string())?;

        // Read file data
        let audio_data =
            fs::read(&file_info.path).map_err(|e| format!("Failed to read audio file: {e}"))?;

        let filename = file_info
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("audio.mp3")
            .to_string();

        let mime_type = Self::get_mime_type(&file_info.extension);

        // Build multipart form
        let file_part = Part::bytes(audio_data)
            .file_name(filename)
            .mime_str(mime_type)
            .map_err(|e| format!("MIME error: {e}"))?;

        let model = request.model.as_deref().unwrap_or("whisper-1");

        let mut form = Form::new()
            .part("file", file_part)
            .text("model", model.to_string())
            .text("response_format", request.response_format.clone());

        if let Some(language) = &request.language {
            form = form.text("language", language.clone());
        }

        if let Some(prompt) = &request.prompt {
            form = form.text("prompt", prompt.clone());
        }

        if let Some(temp) = request.temperature {
            form = form.text("temperature", temp.to_string());
        }

        // Choose endpoint based on translation option
        let endpoint = if request.translate_to_english {
            "https://api.openai.com/v1/audio/translations"
        } else {
            "https://api.openai.com/v1/audio/transcriptions"
        };

        // Send request
        let response = self
            .client
            .post(endpoint)
            .header("Authorization", format!("Bearer {}", api_key))
            .multipart(form)
            .send()
            .await
            .map_err(|e| format!("Failed to send request: {e}"))?;

        let status = response.status();
        if !status.is_success() {
            let error_body = response.text().await.unwrap_or_default();
            return Err(format!("OpenAI API error ({}): {}", status, error_body));
        }

        // Parse response based on format
        let response_text = response
            .text()
            .await
            .map_err(|e| format!("Failed to read response: {e}"))?;

        Self::parse_openai_response(&response_text, &request.response_format)
    }

    /// Parse OpenAI response based on format.
    fn parse_openai_response(
        response: &str,
        format: &str,
    ) -> std::result::Result<TranscribeResult, String> {
        match format {
            "verbose_json" => {
                let parsed: Value =
                    serde_json::from_str(response).map_err(|e| format!("JSON parse error: {e}"))?;

                let text = parsed["text"].as_str().unwrap_or_default().to_string();
                let language = parsed["language"].as_str().unwrap_or("unknown").to_string();
                let duration = parsed["duration"].as_f64().unwrap_or(0.0);

                let segments = parsed["segments"].as_array().map(|arr| {
                    arr.iter()
                        .map(|s| Segment {
                            start: s["start"].as_f64().unwrap_or(0.0),
                            end: s["end"].as_f64().unwrap_or(0.0),
                            text: s["text"].as_str().unwrap_or("").to_string(),
                            speaker: None,
                            confidence: s["avg_logprob"].as_f64().map(|p| (p + 1.0).max(0.0)),
                        })
                        .collect()
                });

                let words = parsed["words"].as_array().map(|arr| {
                    arr.iter()
                        .map(|w| Word {
                            word: w["word"].as_str().unwrap_or("").to_string(),
                            start: w["start"].as_f64().unwrap_or(0.0),
                            end: w["end"].as_f64().unwrap_or(0.0),
                            confidence: w["probability"].as_f64(),
                            speaker: None,
                        })
                        .collect()
                });

                Ok(TranscribeResult {
                    text,
                    segments,
                    language,
                    duration,
                    provider: "openai".to_string(),
                    words,
                })
            }
            "json" => {
                let parsed: Value =
                    serde_json::from_str(response).map_err(|e| format!("JSON parse error: {e}"))?;

                Ok(TranscribeResult {
                    text: parsed["text"].as_str().unwrap_or_default().to_string(),
                    segments: None,
                    language: "unknown".to_string(),
                    duration: 0.0,
                    provider: "openai".to_string(),
                    words: None,
                })
            }
            _ => Ok(TranscribeResult {
                text: response.to_string(),
                segments: None,
                language: "unknown".to_string(),
                duration: 0.0,
                provider: "openai".to_string(),
                words: None,
            }),
        }
    }

    /// Transcribe using AssemblyAI.
    async fn transcribe_assemblyai(
        &self,
        file_info: &AudioFileInfo,
        request: &TranscribeRequest,
    ) -> std::result::Result<TranscribeResult, String> {
        let api_key = Self::get_assemblyai_key()
            .ok_or_else(|| "ASSEMBLYAI_API_KEY environment variable not set".to_string())?;

        // Step 1: Upload the file
        let audio_data =
            fs::read(&file_info.path).map_err(|e| format!("Failed to read audio file: {e}"))?;

        let upload_response = self
            .client
            .post("https://api.assemblyai.com/v2/upload")
            .header("authorization", &api_key)
            .header("content-type", "application/octet-stream")
            .body(audio_data)
            .send()
            .await
            .map_err(|e| format!("Failed to upload file: {e}"))?;

        if !upload_response.status().is_success() {
            let error = upload_response.text().await.unwrap_or_default();
            return Err(format!("AssemblyAI upload failed: {}", error));
        }

        let upload_result: Value = upload_response
            .json()
            .await
            .map_err(|e| format!("Failed to parse upload response: {e}"))?;

        let upload_url = upload_result["upload_url"]
            .as_str()
            .ok_or_else(|| "No upload URL in response".to_string())?;

        // Step 2: Create transcription request
        let mut transcript_request = json!({
            "audio_url": upload_url,
            "punctuate": true,
            "format_text": true,
        });

        if let Some(language) = &request.language {
            transcript_request["language_code"] = json!(language);
        } else {
            transcript_request["language_detection"] = json!(true);
        }

        if request.speaker_diarization {
            transcript_request["speaker_labels"] = json!(true);
        }

        if request.word_timestamps {
            transcript_request["word_boost"] = json!([]);
        }

        let transcript_response = self
            .client
            .post("https://api.assemblyai.com/v2/transcript")
            .header("authorization", &api_key)
            .header("content-type", "application/json")
            .json(&transcript_request)
            .send()
            .await
            .map_err(|e| format!("Failed to create transcript: {e}"))?;

        if !transcript_response.status().is_success() {
            let error = transcript_response.text().await.unwrap_or_default();
            return Err(format!("AssemblyAI transcript request failed: {}", error));
        }

        let transcript_info: Value = transcript_response
            .json()
            .await
            .map_err(|e| format!("Failed to parse transcript response: {e}"))?;

        let transcript_id = transcript_info["id"]
            .as_str()
            .ok_or_else(|| "No transcript ID in response".to_string())?;

        // Step 3: Poll for completion
        let mut attempts = 0;
        let max_attempts = 120; // 10 minutes max (5s intervals)

        loop {
            attempts += 1;
            if attempts > max_attempts {
                return Err("Transcription timeout - exceeded 10 minutes".to_string());
            }

            tokio::time::sleep(Duration::from_secs(5)).await;

            let status_response = self
                .client
                .get(format!(
                    "https://api.assemblyai.com/v2/transcript/{}",
                    transcript_id
                ))
                .header("authorization", &api_key)
                .send()
                .await
                .map_err(|e| format!("Failed to check status: {e}"))?;

            let status_result: Value = status_response
                .json()
                .await
                .map_err(|e| format!("Failed to parse status: {e}"))?;

            let status = status_result["status"].as_str().unwrap_or("unknown");

            match status {
                "completed" => {
                    return Self::parse_assemblyai_response(&status_result, request);
                }
                "error" => {
                    let error = status_result["error"].as_str().unwrap_or("Unknown error");
                    return Err(format!("AssemblyAI transcription failed: {}", error));
                }
                _ => continue,
            }
        }
    }

    /// Parse AssemblyAI response.
    fn parse_assemblyai_response(
        response: &Value,
        request: &TranscribeRequest,
    ) -> std::result::Result<TranscribeResult, String> {
        let text = response["text"].as_str().unwrap_or_default().to_string();

        let language = response["language_code"]
            .as_str()
            .unwrap_or("unknown")
            .to_string();

        let duration = response["audio_duration"].as_f64().unwrap_or(0.0);

        // Parse utterances for speaker diarization
        let segments = if request.speaker_diarization {
            response["utterances"].as_array().map(|arr| {
                arr.iter()
                    .map(|u| Segment {
                        start: u["start"].as_f64().unwrap_or(0.0) / 1000.0,
                        end: u["end"].as_f64().unwrap_or(0.0) / 1000.0,
                        text: u["text"].as_str().unwrap_or("").to_string(),
                        speaker: u["speaker"].as_str().map(|s| s.to_string()),
                        confidence: u["confidence"].as_f64(),
                    })
                    .collect()
            })
        } else {
            None
        };

        // Parse words
        let words = response["words"].as_array().map(|arr| {
            arr.iter()
                .map(|w| Word {
                    word: w["text"].as_str().unwrap_or("").to_string(),
                    start: w["start"].as_f64().unwrap_or(0.0) / 1000.0,
                    end: w["end"].as_f64().unwrap_or(0.0) / 1000.0,
                    confidence: w["confidence"].as_f64(),
                    speaker: w["speaker"].as_str().map(|s| s.to_string()),
                })
                .collect()
        });

        Ok(TranscribeResult {
            text,
            segments,
            language,
            duration,
            provider: "assemblyai".to_string(),
            words,
        })
    }

    /// Transcribe using Deepgram.
    async fn transcribe_deepgram(
        &self,
        file_info: &AudioFileInfo,
        request: &TranscribeRequest,
    ) -> std::result::Result<TranscribeResult, String> {
        let api_key = Self::get_deepgram_key()
            .ok_or_else(|| "DEEPGRAM_API_KEY environment variable not set".to_string())?;

        // Read file data
        let audio_data =
            fs::read(&file_info.path).map_err(|e| format!("Failed to read audio file: {e}"))?;

        // Build query parameters
        let mut params = vec![
            ("model", "nova-2".to_string()),
            ("smart_format", "true".to_string()),
            ("punctuate", "true".to_string()),
        ];

        if let Some(language) = &request.language {
            params.push(("language", language.clone()));
        } else {
            params.push(("detect_language", "true".to_string()));
        }

        if request.speaker_diarization {
            params.push(("diarize", "true".to_string()));
        }

        if request.word_timestamps || request.timestamps {
            params.push(("utterances", "true".to_string()));
        }

        if request.translate_to_english {
            params.push(("translate", "true".to_string()));
        }

        let query_string: String = params
            .iter()
            .map(|(k, v)| format!("{}={}", k, v))
            .collect::<Vec<_>>()
            .join("&");

        let url = format!("https://api.deepgram.com/v1/listen?{}", query_string);

        let mime_type = Self::get_mime_type(&file_info.extension);

        let response = self
            .client
            .post(&url)
            .header("Authorization", format!("Token {}", api_key))
            .header("Content-Type", mime_type)
            .body(audio_data)
            .send()
            .await
            .map_err(|e| format!("Failed to send request: {e}"))?;

        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            return Err(format!("Deepgram API error: {}", error));
        }

        let result: Value = response
            .json()
            .await
            .map_err(|e| format!("Failed to parse response: {e}"))?;

        Self::parse_deepgram_response(&result, request)
    }

    /// Parse Deepgram response.
    fn parse_deepgram_response(
        response: &Value,
        request: &TranscribeRequest,
    ) -> std::result::Result<TranscribeResult, String> {
        let results = &response["results"];
        let channels = &results["channels"];
        let channel = &channels[0];
        let alternatives = &channel["alternatives"];
        let alternative = &alternatives[0];

        let text = alternative["transcript"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let language = channel["detected_language"]
            .as_str()
            .or_else(|| results["metadata"]["language"].as_str())
            .unwrap_or("unknown")
            .to_string();

        let duration = results["metadata"]["duration"].as_f64().unwrap_or(0.0);

        // Parse words
        let words = alternative["words"].as_array().map(|arr| {
            arr.iter()
                .map(|w| Word {
                    word: w["word"].as_str().unwrap_or("").to_string(),
                    start: w["start"].as_f64().unwrap_or(0.0),
                    end: w["end"].as_f64().unwrap_or(0.0),
                    confidence: w["confidence"].as_f64(),
                    speaker: w["speaker"].as_u64().map(|s| format!("Speaker {}", s)),
                })
                .collect()
        });

        // Build segments from paragraphs or utterances
        let segments = if request.speaker_diarization {
            results["utterances"].as_array().map(|arr| {
                arr.iter()
                    .map(|u| Segment {
                        start: u["start"].as_f64().unwrap_or(0.0),
                        end: u["end"].as_f64().unwrap_or(0.0),
                        text: u["transcript"].as_str().unwrap_or("").to_string(),
                        speaker: u["speaker"].as_u64().map(|s| format!("Speaker {}", s)),
                        confidence: u["confidence"].as_f64(),
                    })
                    .collect()
            })
        } else {
            alternative["paragraphs"]["paragraphs"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .flat_map(|p| {
                            p["sentences"].as_array().map(|sentences| {
                                sentences
                                    .iter()
                                    .map(|s| Segment {
                                        start: s["start"].as_f64().unwrap_or(0.0),
                                        end: s["end"].as_f64().unwrap_or(0.0),
                                        text: s["text"].as_str().unwrap_or("").to_string(),
                                        speaker: None,
                                        confidence: None,
                                    })
                                    .collect::<Vec<_>>()
                            })
                        })
                        .flatten()
                        .collect()
                })
        };

        Ok(TranscribeResult {
            text,
            segments,
            language,
            duration,
            provider: "deepgram".to_string(),
            words,
        })
    }

    /// Transcribe using local Whisper (whisper.cpp).
    async fn transcribe_local(
        &self,
        file_info: &AudioFileInfo,
        request: &TranscribeRequest,
    ) -> std::result::Result<TranscribeResult, String> {
        // Check if whisper CLI is available
        let whisper_cmd = Self::find_whisper_command().await?;

        // Determine model
        let model: WhisperModel = request
            .model
            .as_ref()
            .map(|m| m.parse().unwrap_or_default())
            .unwrap_or_default();

        // Build command arguments
        let mut args = vec![
            file_info.path.to_str().unwrap_or("").to_string(),
            "--model".to_string(),
            model.to_string(),
            "--output-json".to_string(),
        ];

        if let Some(language) = &request.language {
            args.push("--language".to_string());
            args.push(language.clone());
        }

        if request.translate_to_english {
            args.push("--translate".to_string());
        }

        if request.word_timestamps {
            args.push("--word-timestamps".to_string());
        }

        // Create temp file for output
        let output_dir = std::env::temp_dir();
        let output_base = output_dir.join(format!("whisper_{}", uuid::Uuid::new_v4()));
        args.push("--output-file".to_string());
        args.push(output_base.to_str().unwrap_or("").to_string());

        // Run whisper
        let output = Command::new(&whisper_cmd)
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Failed to run whisper: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Whisper failed: {}", stderr));
        }

        // Read JSON output
        let json_path = format!("{}.json", output_base.display());
        let json_content = fs::read_to_string(&json_path)
            .map_err(|e| format!("Failed to read whisper output: {e}"))?;

        // Clean up temp file
        let _ = fs::remove_file(&json_path);

        Self::parse_local_whisper_response(&json_content)
    }

    /// Find the whisper command (whisper, whisper.cpp, or whisper-cpp).
    async fn find_whisper_command() -> std::result::Result<String, String> {
        let commands = ["whisper", "whisper.cpp", "whisper-cpp", "main"];

        for cmd in commands {
            let result = Command::new(cmd)
                .arg("--help")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .await;

            if result.is_ok() {
                return Ok(cmd.to_string());
            }
        }

        Err("Local whisper not found. Install whisper.cpp or set WHISPER_PATH environment variable.".to_string())
    }

    /// Parse local whisper JSON response.
    fn parse_local_whisper_response(json: &str) -> std::result::Result<TranscribeResult, String> {
        let parsed: Value =
            serde_json::from_str(json).map_err(|e| format!("JSON parse error: {e}"))?;

        // whisper.cpp output format
        let transcription = &parsed["transcription"];

        let mut full_text = String::new();
        let mut segments = Vec::new();
        let mut duration = 0.0;

        if let Some(arr) = transcription.as_array() {
            for item in arr {
                let text = item["text"].as_str().unwrap_or("").to_string();
                let start =
                    Self::parse_timestamp(item["timestamps"]["from"].as_str().unwrap_or("0"));
                let end = Self::parse_timestamp(item["timestamps"]["to"].as_str().unwrap_or("0"));

                full_text.push_str(&text);
                full_text.push(' ');

                segments.push(Segment {
                    start,
                    end,
                    text,
                    speaker: None,
                    confidence: None,
                });

                if end > duration {
                    duration = end;
                }
            }
        }

        let language = parsed["result"]["language"]
            .as_str()
            .unwrap_or("unknown")
            .to_string();

        Ok(TranscribeResult {
            text: full_text.trim().to_string(),
            segments: Some(segments),
            language,
            duration,
            provider: "local".to_string(),
            words: None,
        })
    }

    /// Parse timestamp string like "00:00:05.000" to seconds.
    fn parse_timestamp(ts: &str) -> f64 {
        let parts: Vec<&str> = ts.split(':').collect();
        if parts.len() == 3 {
            let hours: f64 = parts[0].parse().unwrap_or(0.0);
            let minutes: f64 = parts[1].parse().unwrap_or(0.0);
            let seconds: f64 = parts[2].parse().unwrap_or(0.0);
            hours * 3600.0 + minutes * 60.0 + seconds
        } else {
            ts.parse().unwrap_or(0.0)
        }
    }

    // ========================================================================
    // Output Formatting
    // ========================================================================

    /// Format the transcription result for output.
    fn format_result(result: &TranscribeResult, request: &TranscribeRequest) -> String {
        let mut output = String::new();

        // Header
        output.push_str(&format!(
            "Transcription completed (Provider: {}, Language: {}, Duration: {:.1}s)\n",
            result.provider, result.language, result.duration
        ));
        output.push_str(&"─".repeat(60));
        output.push('\n');

        if request.timestamps {
            if let Some(segments) = &result.segments {
                for segment in segments {
                    let start = Self::format_time(segment.start);
                    let end = Self::format_time(segment.end);

                    if let Some(speaker) = &segment.speaker {
                        output.push_str(&format!(
                            "[{} - {}] {}: {}\n",
                            start,
                            end,
                            speaker,
                            segment.text.trim()
                        ));
                    } else {
                        output.push_str(&format!(
                            "[{} - {}] {}\n",
                            start,
                            end,
                            segment.text.trim()
                        ));
                    }
                }
            } else {
                output.push_str(&result.text);
            }
        } else if request.speaker_diarization {
            if let Some(segments) = &result.segments {
                let mut current_speaker = None;
                for segment in segments {
                    if segment.speaker != current_speaker {
                        if current_speaker.is_some() {
                            output.push('\n');
                        }
                        if let Some(speaker) = &segment.speaker {
                            output.push_str(&format!("\n{}:\n", speaker));
                        }
                        current_speaker = segment.speaker.clone();
                    }
                    output.push_str(&format!("{} ", segment.text.trim()));
                }
            } else {
                output.push_str(&result.text);
            }
        } else {
            output.push_str(&result.text);
        }

        output.push('\n');
        output.push_str(&"─".repeat(60));
        output
    }

    /// Format seconds to MM:SS or HH:MM:SS format.
    fn format_time(seconds: f64) -> String {
        let total_secs = seconds as u64;
        let hours = total_secs / 3600;
        let minutes = (total_secs % 3600) / 60;
        let secs = total_secs % 60;
        let millis = ((seconds - total_secs as f64) * 1000.0) as u64;

        if hours > 0 {
            format!("{:02}:{:02}:{:02}.{:03}", hours, minutes, secs, millis)
        } else {
            format!("{:02}:{:02}.{:03}", minutes, secs, millis)
        }
    }
}

impl Default for TranscribeHandler {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Tool Handler Implementation
// ============================================================================

#[async_trait]
impl ToolHandler for TranscribeHandler {
    fn name(&self) -> &str {
        "Transcribe"
    }

    async fn execute(&self, arguments: Value, context: &ToolContext) -> Result<ToolResult> {
        // Parse request
        let request: TranscribeRequest = serde_json::from_value(arguments)?;

        // Resolve path
        let resolved_path = context.resolve_path(request.file_path.to_str().unwrap_or(""));

        let request = TranscribeRequest {
            file_path: resolved_path.clone(),
            ..request
        };

        // Validate file
        let file_info = match Self::validate_audio_file(&resolved_path, request.provider) {
            Ok(info) => info,
            Err(e) => return Ok(ToolResult::error(e)),
        };

        // Handle video/conversion if needed
        let working_file = if file_info.needs_conversion {
            let temp_path =
                std::env::temp_dir().join(format!("cortex_audio_{}.mp3", uuid::Uuid::new_v4()));

            if let Err(e) = Self::convert_audio(&file_info.path, &temp_path).await {
                return Ok(ToolResult::error(e));
            }

            AudioFileInfo {
                path: temp_path,
                extension: "mp3".to_string(),
                size: 0, // Will be recalculated if needed
                is_video: false,
                needs_conversion: false,
            }
        } else {
            file_info.clone()
        };

        // Perform transcription based on provider
        let result = match request.provider {
            TranscribeProvider::OpenAI => self.transcribe_openai(&working_file, &request).await,
            TranscribeProvider::AssemblyAI => {
                self.transcribe_assemblyai(&working_file, &request).await
            }
            TranscribeProvider::Deepgram => self.transcribe_deepgram(&working_file, &request).await,
            TranscribeProvider::Local => self.transcribe_local(&working_file, &request).await,
        };

        // Clean up temp file if we converted
        if file_info.needs_conversion {
            let _ = fs::remove_file(&working_file.path);
        }

        match result {
            Ok(transcribe_result) => {
                let output = Self::format_result(&transcribe_result, &request);
                Ok(ToolResult::success(output))
            }
            Err(e) => Ok(ToolResult::error(e)),
        }
    }
}

// ============================================================================
// Helper Types
// ============================================================================

/// Information about an audio file.
#[derive(Debug, Clone)]
struct AudioFileInfo {
    path: PathBuf,
    extension: String,
    size: u64,
    is_video: bool,
    needs_conversion: bool,
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_provider_parsing() {
        assert_eq!(
            "openai".parse::<TranscribeProvider>().unwrap(),
            TranscribeProvider::OpenAI
        );
        assert_eq!(
            "local".parse::<TranscribeProvider>().unwrap(),
            TranscribeProvider::Local
        );
        assert_eq!(
            "assemblyai".parse::<TranscribeProvider>().unwrap(),
            TranscribeProvider::AssemblyAI
        );
        assert_eq!(
            "deepgram".parse::<TranscribeProvider>().unwrap(),
            TranscribeProvider::Deepgram
        );
        assert!("invalid".parse::<TranscribeProvider>().is_err());
    }

    #[test]
    fn test_model_parsing() {
        assert_eq!("tiny".parse::<WhisperModel>().unwrap(), WhisperModel::Tiny);
        assert_eq!(
            "large-v3".parse::<WhisperModel>().unwrap(),
            WhisperModel::LargeV3
        );
        assert!("invalid".parse::<WhisperModel>().is_err());
    }

    #[test]
    fn test_mime_type() {
        assert_eq!(TranscribeHandler::get_mime_type("mp3"), "audio/mpeg");
        assert_eq!(TranscribeHandler::get_mime_type("wav"), "audio/wav");
        assert_eq!(TranscribeHandler::get_mime_type("m4a"), "audio/mp4");
        assert_eq!(TranscribeHandler::get_mime_type("webm"), "audio/webm");
        assert_eq!(TranscribeHandler::get_mime_type("ogg"), "audio/ogg");
        assert_eq!(TranscribeHandler::get_mime_type("flac"), "audio/flac");
    }

    #[test]
    fn test_format_time() {
        assert_eq!(TranscribeHandler::format_time(0.0), "00:00.000");
        assert_eq!(TranscribeHandler::format_time(65.5), "01:05.500");
        assert_eq!(TranscribeHandler::format_time(3665.123), "01:01:05.123");
    }

    #[test]
    fn test_parse_timestamp() {
        assert!((TranscribeHandler::parse_timestamp("00:01:05.500") - 65.5).abs() < 0.001);
        assert!((TranscribeHandler::parse_timestamp("01:30:00.000") - 5400.0).abs() < 0.001);
    }

    #[test]
    fn test_validate_nonexistent_file() {
        let result = TranscribeHandler::validate_audio_file(
            &PathBuf::from("/nonexistent/file.mp3"),
            TranscribeProvider::OpenAI,
        );
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not found"));
    }

    #[test]
    fn test_default_request() {
        let request: TranscribeRequest = serde_json::from_value(serde_json::json!({
            "file_path": "test.mp3"
        }))
        .unwrap();

        assert_eq!(request.provider, TranscribeProvider::OpenAI);
        assert_eq!(request.response_format, "verbose_json");
        assert!(!request.timestamps);
        assert!(!request.speaker_diarization);
        assert!(!request.translate_to_english);
        assert!(request.language.is_none());
    }

    #[test]
    fn test_transcribe_result_serialization() {
        let result = TranscribeResult {
            text: "Hello world".to_string(),
            segments: Some(vec![Segment {
                start: 0.0,
                end: 1.0,
                text: "Hello world".to_string(),
                speaker: Some("Speaker 1".to_string()),
                confidence: Some(0.95),
            }]),
            language: "en".to_string(),
            duration: 1.0,
            provider: "openai".to_string(),
            words: None,
        };

        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("Hello world"));
        assert!(json.contains("Speaker 1"));
    }

    #[test]
    fn test_parse_openai_verbose_response() {
        let response = r#"{
            "text": "Hello world",
            "language": "en",
            "duration": 1.5,
            "segments": [
                {
                    "start": 0.0,
                    "end": 1.5,
                    "text": " Hello world",
                    "avg_logprob": -0.2
                }
            ]
        }"#;

        let result = TranscribeHandler::parse_openai_response(response, "verbose_json").unwrap();
        assert_eq!(result.text, "Hello world");
        assert_eq!(result.language, "en");
        assert!((result.duration - 1.5).abs() < 0.001);
        assert!(result.segments.is_some());
    }

    #[test]
    fn test_tool_definition() {
        let def = TranscribeHandler::definition();
        assert_eq!(def.name, "Transcribe");
        assert!(def.description.contains("Transcribe"));
        assert!(def.parameters["properties"]["file_path"].is_object());
        assert!(def.parameters["properties"]["provider"].is_object());
    }
}
