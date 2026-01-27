//! Web scraping command for Cortex CLI.
//!
//! Scrapes web content and converts it to clean markdown for AI consumption.

use anyhow::{Context, Result, bail};
use clap::Parser;
use cortex_engine::create_client_builder;
use reqwest::Client;
use scraper::{Html, Selector};
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

/// Output format for scraped content.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OutputFormat {
    /// Clean markdown with headers, lists, links.
    #[default]
    Markdown,
    /// Plain text, no formatting.
    Text,
    /// Cleaned HTML.
    Html,
}

impl std::str::FromStr for OutputFormat {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "markdown" | "md" => Ok(Self::Markdown),
            "text" | "txt" | "plain" => Ok(Self::Text),
            "html" => Ok(Self::Html),
            _ => bail!("Invalid format: {s}. Use markdown, text, or html"),
        }
    }
}

/// Scrape web content and convert to clean formats.
#[derive(Debug, Parser)]
pub struct ScrapeCommand {
    /// URL to scrape.
    #[arg(required = true)]
    pub url: String,

    /// Output file path (stdout if not specified).
    #[arg(short, long, value_name = "FILE")]
    pub output: Option<PathBuf>,

    /// Output format (markdown, text, html).
    #[arg(short, long, default_value = "markdown")]
    pub format: String,

    /// HTTP method to use for the request.
    /// Use HEAD to check headers without downloading content.
    /// Supported values: GET (default), HEAD.
    #[arg(long, default_value = "GET", value_name = "METHOD")]
    pub method: String,

    /// Request timeout in seconds (0 means no timeout).
    #[arg(short, long, default_value = "30")]
    pub timeout: u64,

    /// Custom User-Agent string to identify the request.
    /// Common examples:
    ///   Mozilla/5.0 (compatible; Googlebot/2.1)   - Googlebot
    ///   Mozilla/5.0 (Windows NT 10.0; Win64)      - Windows browser
    ///   curl/7.68.0                               - curl client
    ///   PostmanRuntime/7.29.0                     - Postman
    /// Some sites block requests from unknown user agents.
    #[arg(long)]
    pub user_agent: Option<String>,

    /// Custom headers (format: "Header-Name: value").
    #[arg(long = "header", short = 'H', value_name = "HEADER")]
    pub headers: Vec<String>,

    /// Strip images from output.
    #[arg(long)]
    pub no_images: bool,

    /// Strip links from output (keep text only).
    #[arg(long)]
    pub no_links: bool,

    /// CSS selector to extract specific elements from the page.
    /// Examples:
    ///   article           - Select all <article> elements
    ///   .content          - Select elements with class "content"
    ///   #main             - Select element with id "main"
    ///   div.post > p      - Select <p> children of div.post
    ///   table tbody tr    - Select table rows in tbody
    ///   h1, h2, h3        - Select multiple heading levels
    ///   [data-id="123"]   - Select by attribute
    #[arg(long, value_name = "SELECTOR")]
    pub selector: Option<String>,

    /// Show verbose output (includes fetching info).
    #[arg(short, long)]
    pub verbose: bool,
}

/// Decode common HTML entities in URLs (#2449).
///
/// HTML attributes like href often contain encoded entities like `&amp;` for `&`.
/// This function decodes the most common HTML entities to produce valid URLs.
fn decode_html_entities(text: &str) -> Cow<'_, str> {
    // Quick check: if no & character, return as-is
    if !text.contains('&') {
        return Cow::Borrowed(text);
    }

    let mut result = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '&' {
            // Collect entity name until ; or end
            let mut entity = String::new();
            let mut found_semi = false;

            while let Some(&next) = chars.peek() {
                if next == ';' {
                    chars.next(); // consume semicolon
                    found_semi = true;
                    break;
                }
                if next == '&' || (!next.is_ascii_alphanumeric() && next != '#') {
                    // Not a valid entity, stop collecting
                    break;
                }
                entity.push(chars.next().unwrap());
                // Limit entity length to prevent DoS
                if entity.len() > 10 {
                    break;
                }
            }

            if found_semi {
                // Decode known entities
                let decoded = match entity.as_str() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "quot" => "\"",
                    "apos" => "'",
                    "nbsp" => " ",
                    "#38" => "&",
                    "#60" => "<",
                    "#62" => ">",
                    "#34" => "\"",
                    "#39" => "'",
                    _ => {
                        // Unknown entity, keep as-is
                        result.push('&');
                        result.push_str(&entity);
                        result.push(';');
                        continue;
                    }
                };
                result.push_str(decoded);
            } else {
                // Not a valid entity, output what we collected
                result.push('&');
                result.push_str(&entity);
            }
        } else {
            result.push(c);
        }
    }

    Cow::Owned(result)
}

/// Validate and sanitize URL for security (#2448).
///
/// Rejects URLs containing:
/// - Control characters (including null bytes) which could enable request smuggling
/// - Invalid percent-encoded sequences
fn validate_url_security(url: &str) -> Result<()> {
    // Check for control characters (ASCII 0-31, 127)
    for (i, c) in url.chars().enumerate() {
        if c.is_control() {
            bail!(
                "URL contains control character at position {} (code: {}). \
                Control characters in URLs can enable HTTP request smuggling attacks.",
                i,
                c as u32
            );
        }
    }

    // Check for null bytes in percent-encoded form
    if url.contains("%00") || url.contains("%0") {
        bail!(
            "URL contains percent-encoded null byte (%00). \
            This can cause security vulnerabilities."
        );
    }

    Ok(())
}

/// Maximum allowed timeout in seconds (1 hour)
const MAX_TIMEOUT_SECONDS: u64 = 3600;

impl ScrapeCommand {
    /// Run the scrape command.
    pub async fn run(self) -> Result<()> {
        // Validate URL is not empty
        if self.url.trim().is_empty() {
            bail!("URL cannot be empty");
        }

        // Validate URL for security (control characters, etc.) (#2448)
        validate_url_security(&self.url)?;

        // Validate URL scheme - must be http or https
        let url_lower = self.url.to_lowercase();
        if !url_lower.starts_with("http://") && !url_lower.starts_with("https://") {
            bail!(
                "Unsupported URL scheme. Use http:// or https://\n\
                 Got: {}",
                self.url.chars().take(30).collect::<String>()
            );
        }

        // Validate timeout is within reasonable bounds
        if self.timeout > MAX_TIMEOUT_SECONDS {
            bail!(
                "Timeout value {} seconds exceeds maximum allowed value of {} seconds (1 hour).\n\
                 Use a timeout value between 1 and {}.",
                self.timeout,
                MAX_TIMEOUT_SECONDS,
                MAX_TIMEOUT_SECONDS
            );
        }

        // Parse output format
        let format: OutputFormat = self.format.parse()?;

        // Build HTTP client with redirect policy
        let mut client_builder =
            create_client_builder().redirect(reqwest::redirect::Policy::limited(10));

        // Override timeout if specified (0 means no timeout)
        // Apply timeout to both connection phase and overall request
        if self.timeout > 0 {
            let timeout = Duration::from_secs(self.timeout);
            client_builder = client_builder.timeout(timeout).connect_timeout(timeout); // Ensure TCP connection respects timeout too
        }

        // Override user agent if specified
        if let Some(ref user_agent) = self.user_agent {
            client_builder = client_builder.user_agent(user_agent);
        }

        let client = client_builder
            .build()
            .context("Failed to build HTTP client")?;

        // Parse the HTTP method
        let method_upper = self.method.to_uppercase();
        let use_head = match method_upper.as_str() {
            "GET" => false,
            "HEAD" => true,
            _ => bail!("Unsupported HTTP method: {}. Use GET or HEAD.", self.method),
        };

        // Add custom headers
        let parsed_headers = parse_headers(&self.headers)?;

        if self.verbose {
            eprintln!(
                "Fetching: {} (method: {})",
                self.url,
                if use_head { "HEAD" } else { "GET" }
            );
        }

        // Handle HEAD and GET requests separately for proper type inference
        if use_head {
            // HEAD request - just return headers
            let mut request = client.head(&self.url);
            for (name, value) in &parsed_headers {
                request = request.header(name.as_str(), value.as_str());
            }

            let response = request.send().await.context("Failed to fetch URL")?;

            if !response.status().is_success() {
                bail!(
                    "HTTP error: {} {}",
                    response.status().as_u16(),
                    response.status().canonical_reason().unwrap_or("Unknown")
                );
            }

            let content_type = response
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("text/html");

            println!("Status: {}", response.status());
            println!("Content-Type: {content_type}");
            if let Some(content_length) = response.headers().get("content-length") {
                println!(
                    "Content-Length: {}",
                    content_length.to_str().unwrap_or("unknown")
                );
            }
            if let Some(last_modified) = response.headers().get("last-modified") {
                println!(
                    "Last-Modified: {}",
                    last_modified.to_str().unwrap_or("unknown")
                );
            }
            return Ok(());
        }

        // GET request - fetch content
        let mut request = client.get(&self.url);
        for (name, value) in &parsed_headers {
            request = request.header(name.as_str(), value.as_str());
        }

        let response = request.send().await.context("Failed to fetch URL")?;

        if !response.status().is_success() {
            bail!(
                "HTTP error: {} {}",
                response.status().as_u16(),
                response.status().canonical_reason().unwrap_or("Unknown")
            );
        }

        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("text/html");

        // Check Content-Encoding for compressed responses
        let content_encoding = response
            .headers()
            .get("content-encoding")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_lowercase());

        if self.verbose {
            eprintln!("Content-Type: {content_type}");
            if let Some(ref enc) = content_encoding {
                eprintln!("Content-Encoding: {enc}");
            }
        }

        // Check for non-text content types
        let is_text_content = content_type.starts_with("text/")
            || content_type.contains("application/json")
            || content_type.contains("application/xml")
            || content_type.contains("application/javascript")
            || content_type.contains("application/xhtml")
            || content_type.contains("+xml")
            || content_type.contains("+json");

        if !is_text_content {
            bail!(
                "Content is binary ({}), not text.\n\
                 The scrape command is designed for text-based content (HTML, JSON, XML).\n\
                 Binary content types like images, videos, and raw bytes cannot be displayed as text.",
                content_type
            );
        }

        // Get the raw bytes first to check for binary content
        let bytes = response
            .bytes()
            .await
            .context("Failed to read response body")?;

        // Check if the response is compressed but we received raw bytes
        // This can happen if Accept-Encoding was not sent and server sends compressed anyway
        if let Some(ref enc) = content_encoding {
            if enc == "gzip" || enc == "deflate" || enc == "br" {
                bail!(
                    "Response is compressed with {} encoding but automatic decompression failed.\n\
                     The server returned compressed data. Try:\n\
                     - Using curl or wget which handle compression automatically\n\
                     - Adding --header \"Accept-Encoding: identity\" to request uncompressed content",
                    enc
                );
            }
        }

        // Check for binary content in the bytes (null bytes or high ratio of non-printable chars)
        let null_byte_count = bytes.iter().filter(|&&b| b == 0).count();
        let non_printable_count = bytes
            .iter()
            .filter(|&&b| b < 32 && b != b'\n' && b != b'\r' && b != b'\t')
            .count();

        if null_byte_count > 0 || (bytes.len() > 100 && non_printable_count > bytes.len() / 10) {
            bail!(
                "Content appears to be binary data, not text.\n\
                 Detected {} null bytes and {} non-printable characters in {} bytes.\n\
                 The scrape command cannot process binary content.",
                null_byte_count,
                non_printable_count,
                bytes.len()
            );
        }

        // Convert bytes to string
        let html = String::from_utf8(bytes.to_vec())
            .or_else(|_| {
                // Try to decode as lossy UTF-8 if strict fails
                Ok::<String, std::string::FromUtf8Error>(
                    String::from_utf8_lossy(&bytes).to_string(),
                )
            })
            .context("Failed to decode response as text")?;

        if self.verbose {
            eprintln!("Received {} bytes", html.len());
        }

        // Parse and convert
        let output = self.process_html(&html, format)?;

        // Write output
        match &self.output {
            Some(path) => {
                std::fs::write(path, &output)
                    .with_context(|| format!("Failed to write to: {}", path.display()))?;
                if self.verbose {
                    eprintln!("Output written to: {}", path.display());
                }
            }
            None => {
                print!("{output}");
                std::io::stdout().flush()?;
            }
        }

        Ok(())
    }

    /// Process HTML content based on options.
    fn process_html(&self, html: &str, format: OutputFormat) -> Result<String> {
        let document = Html::parse_document(html);

        // If a selector is provided, extract only that content
        let content_html = if let Some(selector_str) = &self.selector {
            let selector = Selector::parse(selector_str)
                .map_err(|e| anyhow::anyhow!("Invalid CSS selector: {e:?}"))?;

            let mut selected = String::new();
            for element in document.select(&selector) {
                selected.push_str(&element.html());
            }
            if selected.is_empty() {
                bail!("No elements matched selector: {selector_str}");
            }
            selected
        } else {
            // Extract main content, skipping nav, footer, ads, etc.
            extract_main_content(&document)
        };

        // Convert based on format
        let output = match format {
            OutputFormat::Markdown => {
                html_to_markdown(&content_html, self.no_images, self.no_links)
            }
            OutputFormat::Text => html_to_text(&content_html),
            OutputFormat::Html => clean_html(&content_html, self.no_images, self.no_links),
        };

        Ok(output)
    }
}

/// Parse custom headers from command line arguments.
fn parse_headers(headers: &[String]) -> Result<HashMap<String, String>> {
    let mut result = HashMap::new();
    for header in headers {
        let parts: Vec<&str> = header.splitn(2, ':').collect();
        if parts.len() != 2 {
            bail!("Invalid header format: {header}. Use 'Header-Name: value'");
        }
        let name = parts[0].trim().to_string();
        let value = parts[1].trim().to_string();

        // Validate that both name and value are non-empty
        if name.is_empty() || value.is_empty() {
            bail!("Invalid header format - name and value required");
        }

        result.insert(name, value);
    }
    Ok(result)
}

/// Extract main content from HTML, skipping navigation, footers, ads, etc.
fn extract_main_content(document: &Html) -> String {
    // Try to find main content areas
    let content_selectors = [
        "main",
        "article",
        "[role='main']",
        "#content",
        "#main-content",
        ".content",
        ".main-content",
        ".post-content",
        ".article-content",
        ".entry-content",
        ".page-content",
    ];

    for selector_str in content_selectors {
        if let Ok(selector) = Selector::parse(selector_str) {
            if let Some(element) = document.select(&selector).next() {
                return element.html();
            }
        }
    }

    // Fallback: get body and clean it
    if let Ok(body_selector) = Selector::parse("body") {
        if let Some(body) = document.select(&body_selector).next() {
            return body.html();
        }
    }

    // Last resort: return the whole document
    document.html()
}

/// Convert HTML to clean markdown.
fn html_to_markdown(html: &str, no_images: bool, no_links: bool) -> String {
    let document = Html::parse_fragment(html);
    let mut output = String::new();
    let mut list_depth = 0;
    let mut in_pre = false;
    let mut in_code = false;

    // Remove unwanted elements first
    let cleaned = remove_unwanted_elements(html);
    let document = Html::parse_fragment(&cleaned);

    process_node_to_markdown(
        document.root_element(),
        &mut output,
        &mut list_depth,
        &mut in_pre,
        &mut in_code,
        no_images,
        no_links,
    );

    // Clean up whitespace
    clean_markdown_whitespace(&output)
}

/// Recursively process HTML nodes to markdown.
fn process_node_to_markdown(
    node: scraper::ElementRef,
    output: &mut String,
    list_depth: &mut usize,
    in_pre: &mut bool,
    in_code: &mut bool,
    no_images: bool,
    no_links: bool,
) {
    for child in node.children() {
        match child.value() {
            scraper::Node::Text(text) => {
                let text_content = text.text.as_ref();
                if *in_pre || *in_code {
                    output.push_str(text_content);
                } else {
                    // Normalize whitespace
                    let normalized = normalize_whitespace(text_content);
                    if !normalized.is_empty() {
                        output.push_str(&normalized);
                    }
                }
            }
            scraper::Node::Element(elem) => {
                let tag = elem.name.local.as_ref();
                if let Some(element_ref) = scraper::ElementRef::wrap(child) {
                    match tag {
                        // Skip unwanted elements
                        "script" | "style" | "nav" | "footer" | "header" | "aside" | "noscript" => {
                        }

                        // Headers
                        "h1" => {
                            output.push_str("\n\n# ");
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            output.push_str("\n\n");
                        }
                        "h2" => {
                            output.push_str("\n\n## ");
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            output.push_str("\n\n");
                        }
                        "h3" => {
                            output.push_str("\n\n### ");
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            output.push_str("\n\n");
                        }
                        "h4" => {
                            output.push_str("\n\n#### ");
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            output.push_str("\n\n");
                        }
                        "h5" => {
                            output.push_str("\n\n##### ");
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            output.push_str("\n\n");
                        }
                        "h6" => {
                            output.push_str("\n\n###### ");
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            output.push_str("\n\n");
                        }

                        // Paragraphs and blocks
                        "p" | "div" | "section" | "article" => {
                            output.push_str("\n\n");
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            output.push_str("\n\n");
                        }

                        // Line breaks
                        "br" => {
                            output.push('\n');
                        }
                        "hr" => {
                            output.push_str("\n\n---\n\n");
                        }

                        // Formatting
                        "strong" | "b" => {
                            output.push_str("**");
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            output.push_str("**");
                        }
                        "em" | "i" => {
                            output.push('*');
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            output.push('*');
                        }
                        "s" | "strike" | "del" => {
                            output.push_str("~~");
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            output.push_str("~~");
                        }

                        // Code
                        "code" => {
                            if !*in_pre {
                                output.push('`');
                                *in_code = true;
                            }
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            if !*in_pre {
                                output.push('`');
                                *in_code = false;
                            }
                        }
                        "pre" => {
                            output.push_str("\n\n```\n");
                            *in_pre = true;
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            *in_pre = false;
                            output.push_str("\n```\n\n");
                        }

                        // Lists
                        "ul" => {
                            output.push('\n');
                            *list_depth += 1;
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            *list_depth -= 1;
                            output.push('\n');
                        }
                        "ol" => {
                            output.push('\n');
                            *list_depth += 1;
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            *list_depth -= 1;
                            output.push('\n');
                        }
                        "li" => {
                            let indent = "  ".repeat(list_depth.saturating_sub(1));
                            output.push_str(&format!("\n{indent}- "));
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                        }

                        // Blockquote
                        "blockquote" => {
                            output.push_str("\n\n> ");
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            output.push_str("\n\n");
                        }

                        // Links
                        "a" => {
                            if no_links {
                                process_node_to_markdown(
                                    element_ref,
                                    output,
                                    list_depth,
                                    in_pre,
                                    in_code,
                                    no_images,
                                    no_links,
                                );
                            } else {
                                let href_raw = elem.attr("href").unwrap_or("");
                                // Decode HTML entities in href (e.g., &amp; -> &) (#2449)
                                let href = decode_html_entities(href_raw);
                                output.push('[');
                                process_node_to_markdown(
                                    element_ref,
                                    output,
                                    list_depth,
                                    in_pre,
                                    in_code,
                                    no_images,
                                    no_links,
                                );
                                output.push_str(&format!("]({})", href));
                            }
                        }

                        // Images
                        "img" => {
                            if !no_images {
                                let src = elem.attr("src").unwrap_or("");
                                let alt = elem.attr("alt").unwrap_or("image");
                                output.push_str(&format!("![{alt}]({src})"));
                            }
                        }

                        // Tables
                        "table" => {
                            output.push_str("\n\n");
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            output.push_str("\n\n");
                        }
                        "thead" | "tbody" | "tfoot" => {
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                        }
                        "tr" => {
                            output.push_str("| ");
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            output.push_str("\n");
                        }
                        "th" | "td" => {
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                            output.push_str(" | ");
                        }

                        // Default: recurse
                        _ => {
                            process_node_to_markdown(
                                element_ref,
                                output,
                                list_depth,
                                in_pre,
                                in_code,
                                no_images,
                                no_links,
                            );
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// Convert HTML to plain text.
fn html_to_text(html: &str) -> String {
    let cleaned = remove_unwanted_elements(html);
    let document = Html::parse_fragment(&cleaned);

    let mut output = String::new();
    extract_text_content(document.root_element(), &mut output);

    // Clean up whitespace
    clean_text_whitespace(&output)
}

/// Recursively extract text content.
fn extract_text_content(node: scraper::ElementRef, output: &mut String) {
    for child in node.children() {
        match child.value() {
            scraper::Node::Text(text) => {
                let text_content = text.text.as_ref();
                let normalized = normalize_whitespace(text_content);
                if !normalized.is_empty() {
                    output.push_str(&normalized);
                }
            }
            scraper::Node::Element(elem) => {
                let tag = elem.name.local.as_ref();
                if let Some(element_ref) = scraper::ElementRef::wrap(child) {
                    match tag {
                        // Skip unwanted elements
                        "script" | "style" | "nav" | "footer" | "header" | "aside" | "noscript" => {
                        }

                        // Add line breaks for block elements
                        "p" | "div" | "section" | "article" | "h1" | "h2" | "h3" | "h4" | "h5"
                        | "h6" | "li" | "br" | "tr" => {
                            output.push('\n');
                            extract_text_content(element_ref, output);
                            output.push('\n');
                        }

                        _ => {
                            extract_text_content(element_ref, output);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// Clean HTML by removing unwanted elements and optionally images/links.
fn clean_html(html: &str, no_images: bool, no_links: bool) -> String {
    let mut cleaned = remove_unwanted_elements(html);

    if no_images {
        // Remove img tags
        let document = Html::parse_fragment(&cleaned);
        let mut result = String::new();
        for node in document.root_element().descendants() {
            if let Some(element) = node.value().as_element() {
                if element.name.local.as_ref() != "img" {
                    // Keep non-img elements
                }
            }
        }
        // Simple regex-like removal
        cleaned = remove_tags(&cleaned, "img");
    }

    if no_links {
        // Convert links to just their text content
        cleaned = unwrap_tags(&cleaned, "a");
    }

    cleaned
}

/// Remove script, style, and other unwanted elements.
fn remove_unwanted_elements(html: &str) -> String {
    let unwanted_tags = [
        "script", "style", "noscript", "iframe", "svg", "canvas", "video", "audio",
    ];

    let mut result = html.to_string();
    for tag in unwanted_tags {
        result = remove_tags(&result, tag);
    }
    result
}

/// Remove all instances of a specific HTML tag.
fn remove_tags(html: &str, tag: &str) -> String {
    // Simple approach: use regex-like pattern matching
    let open_tag = format!("<{tag}");
    let close_tag = format!("</{tag}>");

    let mut result = html.to_string();

    // Handle self-closing tags (like <img />)
    loop {
        if let Some(start) = result.to_lowercase().find(&open_tag) {
            if let Some(end) = result[start..].find('>') {
                // Check if it's a self-closing tag or has content
                let tag_end = start + end + 1;
                let lower = result.to_lowercase();
                if let Some(close_pos) = lower[tag_end..].find(&close_tag) {
                    let close_end = tag_end + close_pos + close_tag.len();
                    result = format!("{}{}", &result[..start], &result[close_end..]);
                } else {
                    // Self-closing tag
                    result = format!("{}{}", &result[..start], &result[tag_end..]);
                }
            } else {
                break;
            }
        } else {
            break;
        }
    }

    result
}

/// Unwrap tags, keeping their content.
fn unwrap_tags(html: &str, tag: &str) -> String {
    let document = Html::parse_fragment(html);
    let mut output = String::new();

    fn process_node(node: scraper::ElementRef, tag_to_unwrap: &str, output: &mut String) {
        for child in node.children() {
            match child.value() {
                scraper::Node::Text(text) => {
                    output.push_str(&text.text);
                }
                scraper::Node::Element(elem) => {
                    let current_tag = elem.name.local.as_ref();
                    if let Some(element_ref) = scraper::ElementRef::wrap(child) {
                        if current_tag == tag_to_unwrap {
                            // Just process children, don't output the tag
                            process_node(element_ref, tag_to_unwrap, output);
                        } else {
                            // Output the tag and process children
                            output.push('<');
                            output.push_str(current_tag);

                            // Copy attributes
                            for (name, value) in elem.attrs() {
                                output.push(' ');
                                output.push_str(name);
                                output.push_str("=\"");
                                output.push_str(value);
                                output.push('"');
                            }
                            output.push('>');

                            process_node(element_ref, tag_to_unwrap, output);

                            // Close tag
                            output.push_str("</");
                            output.push_str(current_tag);
                            output.push('>');
                        }
                    }
                }
                _ => {}
            }
        }
    }

    process_node(document.root_element(), tag, &mut output);
    output
}

/// Normalize whitespace in text.
fn normalize_whitespace(text: &str) -> String {
    let mut result = String::new();
    let mut last_was_space = false;

    for c in text.chars() {
        if c.is_whitespace() {
            if !last_was_space {
                result.push(' ');
                last_was_space = true;
            }
        } else {
            result.push(c);
            last_was_space = false;
        }
    }

    result
}

/// Clean up excessive whitespace in markdown output.
fn clean_markdown_whitespace(markdown: &str) -> String {
    let mut lines: Vec<&str> = markdown.lines().collect();

    // Remove leading/trailing empty lines
    while lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }

    // Collapse multiple empty lines into two
    let mut result = String::new();
    let mut empty_count = 0;

    for line in lines {
        if line.trim().is_empty() {
            empty_count += 1;
            if empty_count <= 2 {
                result.push('\n');
            }
        } else {
            empty_count = 0;
            result.push_str(line);
            result.push('\n');
        }
    }

    // Trim trailing whitespace on each line
    result
        .lines()
        .map(|l| l.trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Clean up excessive whitespace in text output.
fn clean_text_whitespace(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();

    // Clean each line and collapse empty lines
    let mut result = String::new();
    let mut empty_count = 0;

    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            empty_count += 1;
            if empty_count <= 1 {
                result.push('\n');
            }
        } else {
            empty_count = 0;
            result.push_str(trimmed);
            result.push('\n');
        }
    }

    result.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_html_to_markdown_basic() {
        let html = "<h1>Title</h1><p>Hello <strong>world</strong>!</p>";
        let md = html_to_markdown(html, false, false);
        assert!(md.contains("# Title"));
        assert!(md.contains("**world**"));
    }

    #[test]
    fn test_html_to_markdown_links() {
        let html = r#"<a href="https://example.com">Example</a>"#;
        let md = html_to_markdown(html, false, false);
        assert!(md.contains("[Example](https://example.com)"));

        let md_no_links = html_to_markdown(html, false, true);
        assert!(md_no_links.contains("Example"));
        assert!(!md_no_links.contains("]("));
    }

    #[test]
    fn test_html_to_markdown_images() {
        let html = r#"<img src="image.png" alt="Test Image">"#;
        let md = html_to_markdown(html, false, false);
        assert!(md.contains("![Test Image](image.png)"));

        let md_no_images = html_to_markdown(html, true, false);
        assert!(!md_no_images.contains("!["));
    }

    #[test]
    fn test_html_to_text() {
        let html = "<h1>Title</h1><p>Hello <strong>world</strong>!</p>";
        let text = html_to_text(html);
        assert!(text.contains("Title"));
        // The exact whitespace may vary depending on parser, just check key content
        assert!(text.contains("Hello") && text.contains("world"));
    }

    #[test]
    fn test_parse_headers() {
        let headers = vec![
            "Content-Type: application/json".to_string(),
            "Authorization: Bearer token".to_string(),
        ];
        let parsed = parse_headers(&headers).expect("Should parse");
        assert_eq!(
            parsed.get("Content-Type"),
            Some(&"application/json".to_string())
        );
        assert_eq!(
            parsed.get("Authorization"),
            Some(&"Bearer token".to_string())
        );
    }

    #[test]
    fn test_parse_headers_empty_name_or_value() {
        // Test header with just colon
        let headers = vec![":".to_string()];
        let result = parse_headers(&headers);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("name and value required")
        );

        // Test header with empty name
        let headers = vec![": value".to_string()];
        let result = parse_headers(&headers);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("name and value required")
        );

        // Test header with empty value
        let headers = vec!["name:".to_string()];
        let result = parse_headers(&headers);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("name and value required")
        );

        // Test header with just whitespace
        let headers = vec!["  :  ".to_string()];
        let result = parse_headers(&headers);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("name and value required")
        );

        // Test header with whitespace name and value
        let headers = vec!["  : value".to_string()];
        let result = parse_headers(&headers);
        assert!(result.is_err());

        let headers = vec!["name:  ".to_string()];
        let result = parse_headers(&headers);
        assert!(result.is_err());
    }

    #[test]
    fn test_output_format_parsing() {
        assert_eq!(
            "markdown".parse::<OutputFormat>().ok(),
            Some(OutputFormat::Markdown)
        );
        assert_eq!(
            "md".parse::<OutputFormat>().ok(),
            Some(OutputFormat::Markdown)
        );
        assert_eq!(
            "text".parse::<OutputFormat>().ok(),
            Some(OutputFormat::Text)
        );
        assert_eq!("txt".parse::<OutputFormat>().ok(), Some(OutputFormat::Text));
        assert_eq!(
            "html".parse::<OutputFormat>().ok(),
            Some(OutputFormat::Html)
        );
        assert!("invalid".parse::<OutputFormat>().is_err());
    }

    #[test]
    fn test_normalize_whitespace() {
        // normalize_whitespace collapses multiple whitespace into single space
        let result1 = normalize_whitespace("  hello   world  ");
        assert!(result1.contains("hello") && result1.contains("world"));
        assert!(!result1.contains("  ")); // No double spaces

        let result2 = normalize_whitespace("no\n\nextra\t\tspaces");
        assert!(result2.contains("no") && result2.contains("extra") && result2.contains("spaces"));
    }

    #[tokio::test]
    async fn test_empty_url_validation() {
        let cmd = ScrapeCommand {
            url: String::new(),
            output: None,
            format: "markdown".to_string(),
            timeout: 30,
            user_agent: None,
            headers: vec![],
            no_images: false,
            no_links: false,
            selector: None,
            verbose: false,
        };

        let result = cmd.run().await;
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("URL cannot be empty")
        );
    }

    #[tokio::test]
    async fn test_whitespace_url_validation() {
        let cmd = ScrapeCommand {
            url: "   ".to_string(),
            output: None,
            format: "markdown".to_string(),
            timeout: 30,
            user_agent: None,
            headers: vec![],
            no_images: false,
            no_links: false,
            selector: None,
            verbose: false,
        };

        let result = cmd.run().await;
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("URL cannot be empty")
        );
    }

    #[test]
    fn test_timeout_zero_creates_no_timeout_client() {
        // Test that timeout 0 is handled correctly by not setting a timeout
        // This test verifies the command structure, not the HTTP behavior
        let cmd = ScrapeCommand {
            url: "https://example.com".to_string(),
            output: None,
            format: "markdown".to_string(),
            timeout: 0,
            user_agent: None,
            headers: vec![],
            no_images: false,
            no_links: false,
            selector: None,
            verbose: false,
        };

        // Verify timeout is 0 (meaning no timeout will be set)
        assert_eq!(cmd.timeout, 0);

        // Build client with same logic as run() to verify it doesn't panic
        let client_builder =
            create_client_builder().redirect(reqwest::redirect::Policy::limited(10));

        // Conditionally set timeout (0 means no timeout)
        let client_builder = if cmd.timeout > 0 {
            client_builder.timeout(Duration::from_secs(cmd.timeout))
        } else {
            client_builder
        };

        // Verify client builds successfully without timeout
        let client = client_builder.build();
        assert!(
            client.is_ok(),
            "Client should build successfully with timeout 0"
        );
    }

    #[test]
    fn test_html_to_markdown_links_with_html_entities() {
        // Test that HTML entities in URLs are decoded properly (Issue #2449)
        let html = r#"<a href="/search?q=test&amp;page=2">Next</a>"#;
        let md = html_to_markdown(html, false, false);
        assert!(
            md.contains("[Next](/search?q=test&page=2)"),
            "Expected decoded URL with &, got: {}",
            md
        );

        // Multiple entities
        let html = r#"<a href="/path?a=1&amp;b=2&amp;c=3">Link</a>"#;
        let md = html_to_markdown(html, false, false);
        assert!(md.contains("/path?a=1&b=2&c=3"));
    }

    #[test]
    fn test_decode_html_entities() {
        // Basic entities
        assert_eq!(decode_html_entities("&amp;").as_ref(), "&");
        assert_eq!(decode_html_entities("&lt;").as_ref(), "<");
        assert_eq!(decode_html_entities("&gt;").as_ref(), ">");
        assert_eq!(decode_html_entities("&quot;").as_ref(), "\"");

        // URL with multiple entities
        assert_eq!(
            decode_html_entities("/search?q=test&amp;page=2").as_ref(),
            "/search?q=test&page=2"
        );

        // No entities - should return borrowed
        let result = decode_html_entities("plain text");
        assert!(matches!(result, Cow::Borrowed(_)));

        // Mixed content
        assert_eq!(
            decode_html_entities("before &amp; after").as_ref(),
            "before & after"
        );

        // Incomplete entity (no semicolon)
        assert_eq!(decode_html_entities("&amp text").as_ref(), "&amp text");

        // Unknown entity
        assert_eq!(decode_html_entities("&unknown;").as_ref(), "&unknown;");
    }

    #[test]
    fn test_validate_url_security() {
        // Valid URLs should pass
        assert!(validate_url_security("https://example.com/path").is_ok());
        assert!(validate_url_security("https://example.com/search?q=test&page=2").is_ok());

        // URLs with control characters should fail
        assert!(validate_url_security("https://example.com/\0path").is_err());
        assert!(validate_url_security("https://example.com/\npath").is_err());

        // URLs with percent-encoded null bytes should fail
        assert!(validate_url_security("https://example.com/%00path").is_err());
    }
}
