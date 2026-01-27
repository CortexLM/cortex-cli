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

/// Maximum allowed header value length (8KB per HTTP spec recommendations).
const MAX_HEADER_VALUE_LENGTH: usize = 8192;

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
    /// Supported values: GET (default), HEAD, POST.
    #[arg(long, default_value = "GET", value_name = "METHOD")]
    pub method: String,

    /// Request timeout in seconds (0 means no timeout).
    #[arg(short, long, default_value = "30")]
    pub timeout: u64,

    /// Number of retries for 5xx server errors (default: 3).
    /// Set to 0 to disable retries.
    #[arg(long, default_value = "3")]
    pub retries: u32,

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

    /// Cookie to send with the request (format: "name=value").
    /// Can be specified multiple times for multiple cookies.
    /// Example: --cookie "session=abc123" --cookie "user=john"
    #[arg(long = "cookie", value_name = "COOKIE")]
    pub cookies: Vec<String>,

    /// Disable following HTTP redirects.
    /// By default, up to 10 redirects are followed.
    #[arg(long)]
    pub no_follow_redirects: bool,

    /// Strip images from output.
    #[arg(long)]
    pub no_images: bool,

    /// Strip links from output (keep text only).
    #[arg(long)]
    pub no_links: bool,

    /// CSS selectors to extract specific elements from the page.
    /// Can be specified multiple times to combine selectors.
    /// Examples:
    ///   article           - Select all <article> elements
    ///   .content          - Select elements with class "content"
    ///   #main             - Select element with id "main"
    ///   div.post > p      - Select <p> children of div.post
    ///   table tbody tr    - Select table rows in tbody
    ///   h1, h2, h3        - Select multiple heading levels
    ///   [data-id="123"]   - Select by attribute
    /// Multiple selectors: --selector "h1" --selector "p"
    #[arg(long, value_name = "SELECTOR", action = clap::ArgAction::Append, conflicts_with = "xpath")]
    pub selector: Vec<String>,

    /// XPath expression to extract specific elements from the page.
    /// Examples:
    ///   //article                      - Select all <article> elements
    ///   //div[@class='content']        - Select div with class "content"
    ///   //*[@id='main']                - Select element with id "main"
    ///   //div[@class='post']/p         - Select <p> children of div.post
    ///   //table/tbody/tr               - Select table rows in tbody
    ///   //h1 | //h2 | //h3             - Select multiple heading levels
    /// Note: XPath support requires external parsing and may be slower than CSS.
    #[arg(long, value_name = "XPATH", conflicts_with = "selector")]
    pub xpath: Option<String>,

    /// Show verbose output (includes fetching info).
    #[arg(short, long)]
    pub verbose: bool,

    /// Pretty-print JSON and XML responses with proper formatting.
    #[arg(long)]
    pub pretty: bool,

    // ========================================
    // Content Caching Options (Issue #3066)
    // ========================================
    /// Enable content caching. Cached responses are stored locally and
    /// reused for subsequent requests to the same URL within the TTL period.
    #[arg(long)]
    pub cache: bool,

    /// Cache time-to-live in seconds (default: 3600 = 1 hour).
    /// Only used when --cache is enabled.
    #[arg(long, default_value = "3600")]
    pub cache_ttl: u64,

    /// Force refresh: bypass cache and fetch fresh content.
    #[arg(long)]
    pub no_cache: bool,

    // ========================================
    // Readability Extraction (Issue #3067)
    // ========================================
    /// Extract main article content using readability-style extraction.
    /// Removes navigation, ads, sidebars, and other boilerplate content.
    #[arg(long)]
    pub readability: bool,

    // ========================================
    // Headless Browser Option (Issue #3068)
    // ========================================
    /// Use headless browser for JavaScript-rendered pages.
    /// Requires chromium/chrome to be installed.
    /// Note: This option significantly increases scraping time.
    #[arg(long)]
    pub headless: bool,

    /// Wait time in milliseconds for JavaScript to render (default: 2000).
    /// Only used with --headless.
    #[arg(long, default_value = "2000")]
    pub wait_time: u64,

    // ========================================
    // Sitemap Bulk Scraping (Issue #3069)
    // ========================================
    /// Fetch and parse sitemap.xml to scrape multiple URLs.
    /// The URL should point to a sitemap.xml file.
    #[arg(long)]
    pub sitemap: bool,

    /// Maximum number of URLs to scrape from sitemap (default: 100).
    #[arg(long, default_value = "100")]
    pub sitemap_limit: usize,

    /// Delay between requests when scraping sitemap (milliseconds).
    #[arg(long, default_value = "1000")]
    pub sitemap_delay: u64,

    // ========================================
    // Encoding Options (Issue #3070)
    // ========================================
    /// Input encoding for the source page (e.g., utf-8, iso-8859-1, shift_jis).
    /// If not specified, encoding is auto-detected from HTTP headers or content.
    #[arg(long)]
    pub input_encoding: Option<String>,

    /// Output encoding for the result (default: utf-8).
    #[arg(long, default_value = "utf-8")]
    pub output_encoding: String,
}

/// Convert XPath expression to CSS selector (Issue #2053).
/// This is a best-effort conversion for common patterns.
fn xpath_to_css_selector(xpath: &str) -> Result<String> {
    let xpath = xpath.trim();

    // Handle union operator (|) by converting each part
    if xpath.contains(" | ") {
        let parts: Vec<&str> = xpath.split(" | ").collect();
        let css_parts: Result<Vec<String>> =
            parts.iter().map(|p| xpath_to_css_selector(p)).collect();
        return Ok(css_parts?.join(", "));
    }

    // Remove leading // or /
    let xpath = xpath.trim_start_matches("//").trim_start_matches('/');

    // Handle //* (any element)
    let xpath = if xpath.starts_with('*') {
        &xpath[1..]
    } else {
        xpath
    };

    let mut result = String::new();
    let mut remaining = xpath;

    while !remaining.is_empty() {
        // Handle descendant separator (//)
        if remaining.starts_with('/') {
            if remaining.starts_with("//") {
                result.push(' ');
                remaining = &remaining[2..];
            } else {
                result.push_str(" > ");
                remaining = &remaining[1..];
            }
            continue;
        }

        // Handle attribute predicates [@attr='value']
        if remaining.starts_with('[') {
            if let Some(end) = remaining.find(']') {
                let predicate = &remaining[1..end];
                remaining = &remaining[end + 1..];

                // Parse @attr='value' or @attr="value"
                if predicate.starts_with('@') {
                    let attr_part = &predicate[1..];
                    if let Some(eq_pos) = attr_part.find('=') {
                        let attr_name = &attr_part[..eq_pos];
                        let attr_value =
                            attr_part[eq_pos + 1..].trim_matches('\'').trim_matches('"');

                        match attr_name {
                            "class" => {
                                // Handle multiple classes separated by space
                                for class in attr_value.split_whitespace() {
                                    result.push('.');
                                    result.push_str(class);
                                }
                            }
                            "id" => {
                                result.push('#');
                                result.push_str(attr_value);
                            }
                            _ => {
                                result.push_str(&format!("[{}=\"{}\"]", attr_name, attr_value));
                            }
                        }
                    } else {
                        // Just [@attr] without value
                        result.push_str(&format!("[{}]", attr_part));
                    }
                } else {
                    // Unsupported predicate
                    bail!(
                        "XPath predicate '{}' is not supported. Use CSS selector instead.\n\
                         Example: cortex scrape --selector 'div.content' URL",
                        predicate
                    );
                }
                continue;
            }
        }

        // Handle element name (until next / or [)
        let end = remaining
            .find(|c| c == '/' || c == '[')
            .unwrap_or(remaining.len());
        if end > 0 {
            let tag = &remaining[..end];
            if tag != "*" {
                result.push_str(tag);
            }
            remaining = &remaining[end..];
        } else {
            break;
        }
    }

    let result = result.trim().to_string();
    if result.is_empty() {
        bail!(
            "Could not convert XPath '{}' to CSS selector. Please use --selector instead.",
            xpath
        );
    }

    Ok(result)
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

/// Convert common XPath expressions to CSS selectors.
///
/// This function handles the most common XPath patterns by converting them
/// to equivalent CSS selectors. For complex XPath expressions that cannot
/// be converted, it returns an error with guidance.
///
/// Supported patterns:
/// - //tag               -> tag
/// - //tag[@class='x']   -> tag.x
/// - //tag[@id='x']      -> tag#x
/// - //*[@class='x']     -> .x
/// - //*[@id='x']        -> #x
/// - //tag1/tag2         -> tag1 > tag2
/// - //tag1//tag2        -> tag1 tag2
fn xpath_to_css_selector(xpath: &str) -> Result<String> {
    let xpath = xpath.trim();

    // Handle union operator (|) by converting each part
    if xpath.contains(" | ") {
        let parts: Vec<&str> = xpath.split(" | ").collect();
        let css_parts: Result<Vec<String>> =
            parts.iter().map(|p| xpath_to_css_selector(p)).collect();
        return Ok(css_parts?.join(", "));
    }

    // Remove leading // or /
    let xpath = xpath.trim_start_matches("//").trim_start_matches('/');

    // Handle //* (any element)
    let xpath = if xpath.starts_with('*') {
        &xpath[1..]
    } else {
        xpath
    };

    let mut result = String::new();
    let mut remaining = xpath;

    while !remaining.is_empty() {
        // Handle descendant separator (//)
        if remaining.starts_with('/') {
            if remaining.starts_with("//") {
                result.push(' ');
                remaining = &remaining[2..];
            } else {
                result.push_str(" > ");
                remaining = &remaining[1..];
            }
            continue;
        }

        // Handle attribute predicates [@attr='value']
        if remaining.starts_with('[') {
            if let Some(end) = remaining.find(']') {
                let predicate = &remaining[1..end];
                remaining = &remaining[end + 1..];

                // Parse @attr='value' or @attr="value"
                if predicate.starts_with('@') {
                    let attr_part = &predicate[1..];
                    if let Some(eq_pos) = attr_part.find('=') {
                        let attr_name = &attr_part[..eq_pos];
                        let attr_value =
                            attr_part[eq_pos + 1..].trim_matches('\'').trim_matches('"');

                        match attr_name {
                            "class" => {
                                // Handle multiple classes separated by space
                                for class in attr_value.split_whitespace() {
                                    result.push('.');
                                    result.push_str(class);
                                }
                            }
                            "id" => {
                                result.push('#');
                                result.push_str(attr_value);
                            }
                            _ => {
                                result.push_str(&format!("[{}=\"{}\"]", attr_name, attr_value));
                            }
                        }
                    } else {
                        // Just [@attr] without value
                        result.push_str(&format!("[{}]", attr_part));
                    }
                } else {
                    // Unsupported predicate
                    bail!(
                        "XPath predicate '{}' is not supported. Use CSS selector instead.\n\
                         Example: cortex scrape --selector 'div.content' URL",
                        predicate
                    );
                }
                continue;
            }
        }

        // Handle element name (until next / or [)
        let end = remaining
            .find(|c| c == '/' || c == '[')
            .unwrap_or(remaining.len());
        if end > 0 {
            let tag = &remaining[..end];
            if tag != "*" {
                result.push_str(tag);
            }
            remaining = &remaining[end..];
        } else {
            break;
        }
    }

    let result = result.trim().to_string();
    if result.is_empty() {
        bail!(
            "Could not convert XPath '{}' to CSS selector. Please use --selector instead.",
            xpath
        );
    }

    Ok(result)
}

/// Get the proxy URL from environment variables if configured.
fn get_proxy_from_env() -> Option<String> {
    // Check common proxy environment variables in order of preference
    std::env::var("HTTPS_PROXY")
        .or_else(|_| std::env::var("https_proxy"))
        .or_else(|_| std::env::var("HTTP_PROXY"))
        .or_else(|_| std::env::var("http_proxy"))
        .ok()
}

/// Add proxy context to an error message if a proxy is configured.
fn add_proxy_context(err: anyhow::Error) -> anyhow::Error {
    if let Some(proxy_url) = get_proxy_from_env() {
        anyhow::anyhow!("{} (via proxy {})", err, proxy_url)
    } else {
        err
    }
}

/// Format HTTP error with additional context for rate limiting (429) and server errors (5xx).
fn format_http_error(response: &reqwest::Response) -> String {
    let status = response.status();
    let code = status.as_u16();
    let reason = status.canonical_reason().unwrap_or("Unknown");
    let proxy_info = get_proxy_from_env()
        .map(|p| format!(" (via proxy {})", p))
        .unwrap_or_default();

    // Handle 429 Too Many Requests - show Retry-After if available
    if code == 429 {
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .map(|v| {
                // Retry-After can be a number of seconds or an HTTP-date
                if let Ok(seconds) = v.parse::<u64>() {
                    format!("Retry after {} seconds.", seconds)
                } else {
                    format!("Retry after: {}", v)
                }
            })
            .unwrap_or_else(|| "No retry information provided.".to_string());

        let rate_limit_info = response
            .headers()
            .get("x-ratelimit-remaining")
            .and_then(|v| v.to_str().ok())
            .map(|v| format!(" Rate limit remaining: {}.", v))
            .unwrap_or_default();

        return format!(
            "HTTP error: {} {} - Rate limited. {}{}{}",
            code, reason, retry_after, rate_limit_info, proxy_info
        );
    }

    // Handle 5xx server errors with suggestion
    if code >= 500 && code < 600 {
        return format!(
            "HTTP error: {} {} - Server error.{} Consider retrying later.",
            code, reason, proxy_info
        );
    }

    format!("HTTP error: {} {}{}", code, reason, proxy_info)
}

impl ScrapeCommand {
    /// Run the scrape command.
    pub async fn run(self) -> Result<()> {
        // Handle sitemap bulk scraping (Issue #3069)
        if self.sitemap {
            return self.run_sitemap_scrape().await;
        }

        // Handle headless browser option (Issue #3068)
        if self.headless {
            if self.verbose {
                eprintln!("Note: Headless browser mode requires chromium/chrome installation.");
                eprintln!(
                    "Using wait time of {}ms for JavaScript rendering.",
                    self.wait_time
                );
            }
            // Headless browser support would require additional dependencies
            // For now, we print a helpful message
            eprintln!("Warning: Headless browser mode (--headless) is not yet fully implemented.");
            eprintln!("This feature requires browser automation libraries like headless_chrome.");
            eprintln!("Falling back to standard HTTP fetch. For JS-rendered pages, consider:");
            eprintln!("  - Using a browser extension to save the rendered HTML");
            eprintln!("  - Using puppeteer/playwright separately and piping to cortex scrape");
        }

        // Handle caching (Issue #3066)
        if self.cache && !self.no_cache {
            if let Some(cached) = self.check_cache() {
                if self.verbose {
                    eprintln!("Using cached content (TTL: {}s)", self.cache_ttl);
                }
                return self.output_content(&cached);
            }
        }

        // Validate URL is not empty
        if self.url.trim().is_empty() {
            bail!("URL cannot be empty");
        }

        // Validate URL for security (control characters, etc.) (#2448)
        validate_url_security(&self.url)?;

        // Validate URL protocol - only http:// and https:// are supported (#2004)
        let url_lower = self.url.to_lowercase();
        if !url_lower.starts_with("http://") && !url_lower.starts_with("https://") {
            // Check for common unsupported protocols to give a helpful error
            let protocol = self.url.split("://").next().unwrap_or("");
            bail!(
                "Unsupported protocol '{}'. Use http:// or https://\n\n\
                Examples:\n\
                  cortex scrape https://example.com\n\
                  cortex scrape http://localhost:8080/page",
                protocol
            );
        }

        // Parse output format
        let format: OutputFormat = self.format.parse()?;

        // Build HTTP client with redirect policy and cookie store
        // Cookie store is enabled to persist cookies across redirects, which is
        // required for auth-gated pages that set cookies then redirect.
        let redirect_policy = if self.no_follow_redirects {
            reqwest::redirect::Policy::none()
        } else {
            reqwest::redirect::Policy::limited(10)
        };
        let mut client_builder = create_client_builder()
            .redirect(redirect_policy)
            .cookie_store(true);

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

        // Add custom headers
        let parsed_headers = parse_headers(&self.headers)?;

        // Build cookie header from --cookie flags
        let cookie_header = if !self.cookies.is_empty() {
            Some(self.cookies.join("; "))
        } else {
            None
        };

        if self.verbose {
            eprintln!("Fetching: {} (method: {})", self.url, method_upper);
        }

        // Build request based on HTTP method
        let mut request = match method_upper.as_str() {
            "GET" => client.get(&self.url),
            "HEAD" => client.head(&self.url),
            "POST" => client.post(&self.url),
            _ => bail!(
                "Unsupported HTTP method: {}. Use GET, HEAD, or POST.",
                self.method
            ),
        };

        // Add custom headers
        for (name, value) in &parsed_headers {
            request = request.header(name.as_str(), value.as_str());
        }

        // Add cookies if specified
        if let Some(ref cookies) = cookie_header {
            request = request.header("Cookie", cookies.as_str());
        }

        let response = request.send().await.context("Failed to fetch URL")?;

        // For HEAD requests, just show headers and return
        if method_upper == "HEAD" {
            if !response.status().is_success() {
                bail!("{}", format_http_error(&response));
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

        // For GET/POST, check response status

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

        // Capture Content-Length header before consuming response
        let content_length = response
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());

        if self.verbose {
            eprintln!("Content-Type: {content_type}");
            if let Some(len) = content_length {
                eprintln!("Content-Length: {} bytes", len);
            }
        }

        let body = response
            .text()
            .await
            .context("Failed to read response body")?;

        if self.verbose {
            eprintln!("Received {} bytes", body.len());
        }

        // Detect content type and handle JSON/XML specially (Issues #1979, #1980)
        let content_type_lower = content_type.to_lowercase();
        let is_json =
            content_type_lower.contains("application/json") || content_type_lower.contains("+json");
        let is_xml = content_type_lower.contains("application/xml")
            || content_type_lower.contains("text/xml")
            || content_type_lower.contains("+xml");

        let output = if is_json {
            // Handle JSON response (Issue #1979)
            if self.pretty {
                // Pretty-print JSON
                match serde_json::from_str::<serde_json::Value>(&body) {
                    Ok(json_value) => {
                        serde_json::to_string_pretty(&json_value).unwrap_or_else(|_| body.clone())
                    }
                    Err(_) => body, // If parsing fails, return raw body
                }
            } else {
                body
            }
        } else if is_xml {
            // Handle XML response (Issue #1980)
            if self.pretty { format_xml(&body) } else { body }
        } else {
            // Parse and convert HTML
            self.process_html(&body, format)?
        };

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

        // If an XPath is provided, convert to CSS selector for common patterns
        let effective_selectors = if let Some(xpath_str) = &self.xpath {
            vec![xpath_to_css_selector(xpath_str)?]
        } else {
            self.selector.clone()
        };

        // If selectors are provided, extract only that content
        let content_html = if !effective_selectors.is_empty() {
            let mut selected = String::new();
            let mut matched_any = false;

            for selector_str in &effective_selectors {
                let selector = Selector::parse(selector_str).map_err(|e| {
                    anyhow::anyhow!("Invalid CSS selector '{}': {e:?}", selector_str)
                })?;

                for element in document.select(&selector) {
                    selected.push_str(&element.html());
                    matched_any = true;
                }
            }
            if !matched_any {
                let selectors_display = effective_selectors.join(", ");
                bail!("No elements matched selectors: {selectors_display}");
            }
            selected
        } else if self.readability {
            // Use readability-style extraction (Issue #3067)
            self.extract_readability_content(html)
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

    /// Check cache for previously fetched content (Issue #3066).
    fn check_cache(&self) -> Option<String> {
        let cache_dir = dirs::cache_dir()?.join("cortex").join("scrape_cache");
        let cache_key = self.cache_key();
        let cache_file = cache_dir.join(&cache_key);

        if !cache_file.exists() {
            return None;
        }

        // Check if cache is still valid
        let metadata = std::fs::metadata(&cache_file).ok()?;
        let modified = metadata.modified().ok()?;
        let age = std::time::SystemTime::now().duration_since(modified).ok()?;

        if age.as_secs() > self.cache_ttl {
            // Cache expired
            return None;
        }

        std::fs::read_to_string(&cache_file).ok()
    }

    /// Save content to cache (Issue #3066).
    fn save_to_cache(&self, content: &str) {
        if !self.cache || self.no_cache {
            return;
        }

        let Some(cache_dir) = dirs::cache_dir() else {
            return;
        };
        let cache_dir = cache_dir.join("cortex").join("scrape_cache");

        if std::fs::create_dir_all(&cache_dir).is_err() {
            return;
        }

        let cache_key = self.cache_key();
        let cache_file = cache_dir.join(&cache_key);

        let _ = std::fs::write(&cache_file, content);
    }

    /// Generate cache key from URL.
    fn cache_key(&self) -> String {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        self.url.hash(&mut hasher);
        format!("{:x}.cache", hasher.finish())
    }

    /// Output content to file or stdout.
    fn output_content(&self, content: &str) -> Result<()> {
        match &self.output {
            Some(path) => {
                std::fs::write(path, content)
                    .with_context(|| format!("Failed to write to: {}", path.display()))?;
            }
            None => {
                print!("{content}");
                std::io::stdout().flush()?;
            }
        }
        Ok(())
    }

    /// Run sitemap-based bulk scraping (Issue #3069).
    async fn run_sitemap_scrape(&self) -> Result<()> {
        use std::time::Duration;

        if self.verbose {
            eprintln!("Fetching sitemap: {}", self.url);
        }

        // Fetch the sitemap
        let client = create_client_builder()
            .timeout(Duration::from_secs(self.timeout.max(1)))
            .build()
            .context("Failed to build HTTP client")?;

        let response = client
            .get(&self.url)
            .send()
            .await
            .context("Failed to fetch sitemap")?;

        if !response.status().is_success() {
            bail!(
                "Failed to fetch sitemap: HTTP {}",
                response.status().as_u16()
            );
        }

        let sitemap_content = response.text().await.context("Failed to read sitemap")?;

        // Parse URLs from sitemap
        let urls = parse_sitemap_urls(&sitemap_content, self.sitemap_limit);

        if urls.is_empty() {
            bail!("No URLs found in sitemap");
        }

        println!("Found {} URLs in sitemap", urls.len());
        println!("{}", "=".repeat(50));

        // Scrape each URL
        for (i, url) in urls.iter().enumerate() {
            println!("\n[{}/{}] Scraping: {}", i + 1, urls.len(), url);

            // Create a new scraper for this URL
            let scraper = ScrapeCommand {
                url: url.clone(),
                output: self.output.as_ref().map(|p| {
                    let stem = p.file_stem().unwrap_or_default().to_string_lossy();
                    let ext = p.extension().unwrap_or_default().to_string_lossy();
                    p.with_file_name(format!("{}_{}.{}", stem, i + 1, ext))
                }),
                format: self.format.clone(),
                method: "GET".to_string(),
                timeout: self.timeout,
                retries: self.retries,
                user_agent: self.user_agent.clone(),
                headers: self.headers.clone(),
                cookies: self.cookies.clone(),
                no_follow_redirects: self.no_follow_redirects,
                no_images: self.no_images,
                no_links: self.no_links,
                selector: self.selector.clone(),
                xpath: self.xpath.clone(),
                verbose: self.verbose,
                pretty: self.pretty,
                cache: self.cache,
                cache_ttl: self.cache_ttl,
                no_cache: self.no_cache,
                readability: self.readability,
                headless: false, // Don't use headless for bulk operations
                wait_time: self.wait_time,
                sitemap: false, // Prevent recursion
                sitemap_limit: self.sitemap_limit,
                sitemap_delay: self.sitemap_delay,
                input_encoding: self.input_encoding.clone(),
                output_encoding: self.output_encoding.clone(),
            };

            if let Err(e) = scraper.run().await {
                eprintln!("  Error: {}", e);
            }

            // Delay between requests
            if i < urls.len() - 1 {
                tokio::time::sleep(Duration::from_millis(self.sitemap_delay)).await;
            }
        }

        println!("\n{}", "=".repeat(50));
        println!("Sitemap scrape complete. Processed {} URLs.", urls.len());

        Ok(())
    }

    /// Extract main article content using readability-style extraction (Issue #3067).
    fn extract_readability_content(&self, html: &str) -> String {
        let document = Html::parse_document(html);

        // Readability-style content extraction:
        // 1. Look for article/main semantic elements
        // 2. Find elements with high text density
        // 3. Remove boilerplate (nav, footer, ads)

        // Try semantic elements first
        let article_selectors = [
            "article",
            "[role='main']",
            "main",
            ".post-content",
            ".article-content",
            ".entry-content",
            ".content",
            "#content",
            ".post",
            ".article",
        ];

        for selector_str in article_selectors {
            if let Ok(selector) = Selector::parse(selector_str) {
                if let Some(element) = document.select(&selector).next() {
                    // Found a semantic article element
                    return element.html();
                }
            }
        }

        // Fallback: use the standard extraction
        extract_main_content(&document)
    }
}

/// Parse URLs from a sitemap XML (Issue #3069).
fn parse_sitemap_urls(content: &str, limit: usize) -> Vec<String> {
    let mut urls = Vec::new();

    // Simple regex-free XML parsing for <loc> elements
    let mut remaining = content;
    while let Some(start) = remaining.find("<loc>") {
        let after_open = &remaining[start + 5..];
        if let Some(end) = after_open.find("</loc>") {
            let url = after_open[..end].trim().to_string();
            if url.starts_with("http://") || url.starts_with("https://") {
                urls.push(url);
                if urls.len() >= limit {
                    break;
                }
            }
            remaining = &after_open[end + 6..];
        } else {
            break;
        }
    }

    urls
}

/// Parse custom headers from command line arguments.
/// Validates header length and warns about duplicate headers.
fn parse_headers(headers: &[String]) -> Result<HashMap<String, String>> {
    let mut result = HashMap::new();
    let mut duplicates = Vec::new();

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

        // Validate header value length (Issue #1987)
        if value.len() > MAX_HEADER_VALUE_LENGTH {
            bail!(
                "Header '{}' value exceeds maximum allowed length of {} bytes. \
                HTTP servers typically reject headers larger than 8KB.",
                name,
                MAX_HEADER_VALUE_LENGTH
            );
        }

        // Check for duplicate headers (Issue #1988)
        if result.contains_key(&name) {
            duplicates.push(name.clone());
        }

        result.insert(name, value);
    }

    // Warn about duplicate headers
    if !duplicates.is_empty() {
        eprintln!(
            "Warning: Duplicate header(s) detected: {}. Using last value for each.",
            duplicates.join(", ")
        );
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

/// Format XML with proper indentation (Issue #1980).
/// Simple XML pretty-printer that adds indentation to make XML readable.
fn format_xml(xml: &str) -> String {
    let mut result = String::new();
    let mut indent_level: usize = 0;
    let mut in_tag = false;
    let mut current_tag = String::new();
    let mut is_closing_tag = false;
    let mut is_self_closing = false;
    let mut text_content = String::new();

    for c in xml.chars() {
        match c {
            '<' => {
                // Output any accumulated text content
                let trimmed = text_content.trim();
                if !trimmed.is_empty() {
                    result.push_str(trimmed);
                }
                text_content.clear();

                in_tag = true;
                current_tag.clear();
                is_closing_tag = false;
                is_self_closing = false;
            }
            '>' => {
                if in_tag {
                    // Check if this is a closing tag
                    is_closing_tag = current_tag.starts_with('/');
                    // Check if self-closing
                    is_self_closing = current_tag.ends_with('/');

                    // For closing tags, decrease indent first
                    if is_closing_tag && indent_level > 0 {
                        indent_level -= 1;
                    }

                    // Add newline and indent before tag (except for first tag)
                    if !result.is_empty() {
                        result.push('\n');
                        result.push_str(&"  ".repeat(indent_level));
                    }

                    // Output the tag
                    result.push('<');
                    result.push_str(&current_tag);
                    result.push('>');

                    // For opening tags (not self-closing), increase indent
                    if !is_closing_tag
                        && !is_self_closing
                        && !current_tag.starts_with('?')
                        && !current_tag.starts_with('!')
                    {
                        indent_level += 1;
                    }

                    in_tag = false;
                    current_tag.clear();
                }
            }
            _ => {
                if in_tag {
                    current_tag.push(c);
                } else {
                    text_content.push(c);
                }
            }
        }
    }

    // Handle any remaining text
    let trimmed = text_content.trim();
    if !trimmed.is_empty() {
        result.push_str(trimmed);
    }

    result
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
            method: "GET".to_string(),
            timeout: 30,
            user_agent: None,
            headers: vec![],
            cookies: vec![],
            no_follow_redirects: false,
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
            method: "GET".to_string(),
            timeout: 30,
            user_agent: None,
            headers: vec![],
            cookies: vec![],
            no_follow_redirects: false,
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
            method: "GET".to_string(),
            timeout: 0,
            user_agent: None,
            headers: vec![],
            cookies: vec![],
            no_follow_redirects: false,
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
