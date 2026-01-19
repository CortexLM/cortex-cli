//! Code search tool handler using Exa AI API.
//!
//! Provides specialized code and documentation search using Exa AI.
//! Targets GitHub, docs.rs, StackOverflow, MDN, and other developer resources.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{ToolContext, ToolHandler, ToolResult};
use crate::error::Result;
use crate::tools::spec::ToolMetadata;

const EXA_API_URL: &str = "https://api.exa.ai/search";
const DEFAULT_NUM_RESULTS: u32 = 5;
const MAX_NUM_RESULTS: u32 = 10;

/// Handler for CodeSearch tool.
pub struct CodeSearchHandler {
    client: Client,
}

/// Arguments for the CodeSearch tool.
#[derive(Debug, Serialize, Deserialize)]
pub struct CodeSearchArgs {
    /// The search query for code or documentation.
    pub query: String,
    /// Number of results to return (default: 5, max: 10).
    #[serde(default)]
    pub num_results: Option<u32>,
    /// Filter by programming language (rust, python, javascript, go, etc.).
    #[serde(default)]
    pub language: Option<String>,
}

/// Request body for Exa API.
#[derive(Debug, Serialize)]
struct ExaSearchRequest {
    query: String,
    #[serde(rename = "type")]
    search_type: String,
    #[serde(rename = "numResults")]
    num_results: u32,
    contents: ExaContents,
    #[serde(rename = "includeDomains")]
    include_domains: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    category: Option<String>,
}

#[derive(Debug, Serialize)]
struct ExaContents {
    text: bool,
    highlights: bool,
}

/// Response from Exa API.
#[derive(Debug, Deserialize)]
struct ExaResponse {
    results: Vec<ExaResult>,
    #[serde(rename = "autopromptString")]
    #[allow(dead_code)]
    autoprompt_string: Option<String>,
}

/// Individual search result from Exa.
#[derive(Debug, Deserialize)]
struct ExaResult {
    title: String,
    url: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    highlights: Option<Vec<String>>,
    #[serde(rename = "publishedDate")]
    #[serde(default)]
    published_date: Option<String>,
    #[serde(default)]
    score: Option<f64>,
}

/// Domain categories for code-related searches.
const CODE_DOMAINS: &[&str] = &[
    "github.com",
    "docs.rs",
    "stackoverflow.com",
    "dev.to",
    "medium.com",
    "developer.mozilla.org",
    "crates.io",
    "npmjs.com",
    "pypi.org",
    "pkg.go.dev",
    "rust-lang.org",
    "python.org",
    "typescriptlang.org",
    "kotlinlang.org",
    "learn.microsoft.com",
    "wiki.archlinux.org",
    "hackernews.com",
    "lobste.rs",
    "reddit.com/r/programming",
    "reddit.com/r/rust",
    "reddit.com/r/python",
    "reddit.com/r/javascript",
];

impl CodeSearchHandler {
    /// Create a new CodeSearchHandler.
    pub fn new() -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("Cortex CLI/1.0")
            .build()
            .unwrap_or_else(|_| Client::new());

        Self { client }
    }

    /// Get the tool definition for registration.
    pub fn definition() -> crate::tools::spec::ToolDefinition {
        crate::tools::spec::ToolDefinition::new(
            "CodeSearch",
            "Search for code examples, documentation, and technical resources using Exa AI. \
             Use this to find code patterns, library documentation, API references, or technical solutions. \
             Targets developer-focused sites like GitHub, docs.rs, StackOverflow, MDN, and more.",
            json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "The search query for code or documentation. Be specific about what you're looking for (e.g., 'rust async stream implementation', 'python dataclass inheritance example')."
                    },
                    "num_results": {
                        "type": "integer",
                        "description": "Number of results to return (default: 5, max: 10).",
                        "minimum": 1,
                        "maximum": 10,
                        "default": 5
                    },
                    "language": {
                        "type": "string",
                        "description": "Filter results by programming language (e.g., 'rust', 'python', 'javascript', 'go', 'typescript')."
                    }
                },
                "required": ["query"]
            }),
        )
    }

    /// Build the search query with optional language filter.
    fn build_query(&self, args: &CodeSearchArgs) -> String {
        let mut query = args.query.clone();

        // Add language-specific context if provided
        if let Some(lang) = &args.language {
            let lang_lower = lang.to_lowercase();
            // Only add language context if not already in query
            if !query.to_lowercase().contains(&lang_lower) {
                query = format!("{} {}", lang_lower, query);
            }
        }

        query
    }

    /// Get domains filtered by language if applicable.
    fn get_domains(&self, language: &Option<String>) -> Vec<String> {
        let mut domains: Vec<String> = CODE_DOMAINS.iter().map(|s| s.to_string()).collect();

        // Add language-specific domains
        if let Some(lang) = language {
            match lang.to_lowercase().as_str() {
                "rust" => {
                    // Prioritize Rust-specific resources (they're already included)
                }
                "python" => {
                    domains.push("docs.python.org".to_string());
                    domains.push("realpython.com".to_string());
                }
                "javascript" | "js" | "typescript" | "ts" => {
                    domains.push("javascript.info".to_string());
                    domains.push("nodejs.org".to_string());
                }
                "go" | "golang" => {
                    domains.push("go.dev".to_string());
                    domains.push("gobyexample.com".to_string());
                }
                "java" => {
                    domains.push("docs.oracle.com".to_string());
                    domains.push("baeldung.com".to_string());
                }
                "c" | "cpp" | "c++" => {
                    domains.push("cppreference.com".to_string());
                    domains.push("cplusplus.com".to_string());
                }
                _ => {}
            }
        }

        domains
    }

    /// Format the results into a readable markdown output.
    fn format_results(&self, results: &[ExaResult], query: &str) -> String {
        if results.is_empty() {
            return format!(
                "No code or documentation found for: **{}**\n\n\
                 Try:\n\
                 - Using different keywords\n\
                 - Being more specific about the library or framework\n\
                 - Including the programming language in your query",
                query
            );
        }

        let mut output = format!("## Code Search Results for: *{}*\n\n", query);
        output.push_str(&format!("Found {} result(s):\n\n", results.len()));

        for (i, result) in results.iter().enumerate() {
            output.push_str(&format!("### {}. {}\n", i + 1, result.title));
            output.push_str(&format!("**URL:** {}\n", result.url));

            // Add published date if available
            if let Some(date) = &result.published_date {
                output.push_str(&format!("**Published:** {}\n", date));
            }

            // Add relevance score if available
            if let Some(score) = result.score {
                output.push_str(&format!("**Relevance:** {:.1}%\n", score * 100.0));
            }

            output.push('\n');

            // Add highlights if available (preferred over full text)
            if let Some(highlights) = &result.highlights {
                if !highlights.is_empty() {
                    output.push_str("**Key Excerpts:**\n");
                    for highlight in highlights.iter().take(3) {
                        let cleaned = highlight.trim();
                        if !cleaned.is_empty() {
                            output.push_str(&format!("> {}\n", cleaned));
                        }
                    }
                    output.push('\n');
                }
            } else if let Some(text) = &result.text {
                // Fallback to text snippet
                let snippet = if text.len() > 500 {
                    format!("{}...", &text[..500])
                } else {
                    text.clone()
                };
                if !snippet.trim().is_empty() {
                    output.push_str(&format!("**Excerpt:**\n> {}\n\n", snippet.trim()));
                }
            }

            output.push_str("---\n\n");
        }

        output
    }
}

impl Default for CodeSearchHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ToolHandler for CodeSearchHandler {
    fn name(&self) -> &str {
        "CodeSearch"
    }

    async fn execute(&self, arguments: Value, _context: &ToolContext) -> Result<ToolResult> {
        // Parse arguments
        let args: CodeSearchArgs = match serde_json::from_value(arguments) {
            Ok(a) => a,
            Err(e) => return Ok(ToolResult::error(format!("Invalid arguments: {e}"))),
        };

        // Validate and cap num_results
        let num_results = args
            .num_results
            .unwrap_or(DEFAULT_NUM_RESULTS)
            .min(MAX_NUM_RESULTS);

        // Get API key from environment
        let api_key = match std::env::var("EXA_API_KEY") {
            Ok(key) if !key.is_empty() => key,
            _ => {
                return Ok(ToolResult::error(
                    "EXA_API_KEY environment variable is not set. \
                     Please set your Exa API key to use CodeSearch.\n\
                     Get an API key at: https://exa.ai",
                ));
            }
        };

        // Build the search request
        let query = self.build_query(&args);
        let domains = self.get_domains(&args.language);

        let request_body = ExaSearchRequest {
            query: query.clone(),
            search_type: "auto".to_string(),
            num_results,
            contents: ExaContents {
                text: true,
                highlights: true,
            },
            include_domains: domains,
            category: Some("github".to_string()), // Prioritize code repositories
        };

        // Make the API request
        let response = match self
            .client
            .post(EXA_API_URL)
            .header("Authorization", format!("Bearer {}", api_key))
            .header("Content-Type", "application/json")
            .json(&request_body)
            .send()
            .await
        {
            Ok(resp) => resp,
            Err(e) => {
                return Ok(ToolResult::error(format!(
                    "Failed to connect to Exa API: {e}"
                )));
            }
        };

        // Check response status
        if !response.status().is_success() {
            let status = response.status();
            let error_text = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".to_string());
            return Ok(ToolResult::error(format!(
                "Exa API error ({status}): {error_text}"
            )));
        }

        // Parse response
        let exa_response: ExaResponse = match response.json().await {
            Ok(r) => r,
            Err(e) => {
                return Ok(ToolResult::error(format!(
                    "Failed to parse Exa response: {e}"
                )));
            }
        };

        // Format results
        let output = self.format_results(&exa_response.results, &args.query);

        // Build metadata
        let metadata = ToolMetadata {
            duration_ms: 0, // Will be filled by executor
            exit_code: Some(0),
            files_modified: vec![],
            data: Some(json!({
                "query": args.query,
                "language": args.language,
                "num_results": exa_response.results.len(),
                "engine": "exa"
            })),
        };

        Ok(ToolResult::success(output).with_metadata(metadata))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_build_query_with_language() {
        let handler = CodeSearchHandler::new();

        let args = CodeSearchArgs {
            query: "async stream implementation".to_string(),
            num_results: None,
            language: Some("rust".to_string()),
        };

        let query = handler.build_query(&args);
        assert!(query.contains("rust"));
        assert!(query.contains("async stream implementation"));
    }

    #[test]
    fn test_build_query_without_language() {
        let handler = CodeSearchHandler::new();

        let args = CodeSearchArgs {
            query: "async stream implementation".to_string(),
            num_results: None,
            language: None,
        };

        let query = handler.build_query(&args);
        assert_eq!(query, "async stream implementation");
    }

    #[test]
    fn test_get_domains_with_rust() {
        let handler = CodeSearchHandler::new();
        let domains = handler.get_domains(&Some("rust".to_string()));

        assert!(domains.contains(&"github.com".to_string()));
        assert!(domains.contains(&"docs.rs".to_string()));
        assert!(domains.contains(&"crates.io".to_string()));
    }

    #[test]
    fn test_get_domains_with_python() {
        let handler = CodeSearchHandler::new();
        let domains = handler.get_domains(&Some("python".to_string()));

        assert!(domains.contains(&"github.com".to_string()));
        assert!(domains.contains(&"docs.python.org".to_string()));
        assert!(domains.contains(&"realpython.com".to_string()));
    }

    #[test]
    fn test_format_empty_results() {
        let handler = CodeSearchHandler::new();
        let output = handler.format_results(&[], "test query");

        assert!(output.contains("No code or documentation found"));
        assert!(output.contains("test query"));
    }

    #[test]
    fn test_format_results() {
        let handler = CodeSearchHandler::new();
        let results = vec![ExaResult {
            title: "Test Result".to_string(),
            url: "https://github.com/test/repo".to_string(),
            text: Some("This is a test snippet".to_string()),
            highlights: Some(vec!["Important highlight".to_string()]),
            published_date: Some("2024-01-01".to_string()),
            score: Some(0.95),
        }];

        let output = handler.format_results(&results, "test query");

        assert!(output.contains("Test Result"));
        assert!(output.contains("https://github.com/test/repo"));
        assert!(output.contains("Important highlight"));
        assert!(output.contains("95.0%"));
    }

    #[test]
    fn test_definition() {
        let def = CodeSearchHandler::definition();
        assert_eq!(def.name, "CodeSearch");
        assert!(def.description.contains("code examples"));
        assert!(def.description.contains("Exa AI"));
    }

    #[tokio::test]
    async fn test_missing_api_key() {
        // Temporarily unset the API key
        // SAFETY: This is safe in single-threaded test context
        unsafe { std::env::remove_var("EXA_API_KEY") };

        let handler = CodeSearchHandler::new();
        let context = ToolContext::new(PathBuf::from("."));

        let result = handler
            .execute(serde_json::json!({ "query": "rust async" }), &context)
            .await;

        assert!(result.is_ok());
        let tool_result = result.unwrap();
        assert!(tool_result.is_error());
        assert!(tool_result.output.contains("EXA_API_KEY"));
    }
}
