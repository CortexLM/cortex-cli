//! Web Browser tool handler.
//!
//! A headless browser tool for web scraping and interaction using chromiumoxide.
//! Supports JavaScript rendering, screenshots, form interactions, and more.

use async_trait::async_trait;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use chromiumoxide::{Browser, BrowserConfig, Page};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use tokio::time::timeout;

use super::{ToolContext, ToolHandler, ToolResult};
use crate::error::Result;
use crate::tools::spec::ToolDefinition;

// ============================================================
// Configuration Constants
// ============================================================

/// Default timeout for browser operations (30 seconds)
const DEFAULT_TIMEOUT_MS: u64 = 30_000;

/// Maximum timeout allowed (5 minutes)
const MAX_TIMEOUT_MS: u64 = 300_000;

/// Default viewport width
const DEFAULT_VIEWPORT_WIDTH: u32 = 1920;

/// Default viewport height
const DEFAULT_VIEWPORT_HEIGHT: u32 = 1080;

/// Maximum content size to return (500 KB)
const MAX_CONTENT_SIZE: usize = 500_000;

/// Maximum number of links to extract
const MAX_LINKS: usize = 500;

/// Maximum JavaScript execution time (10 seconds)
const MAX_JS_EXECUTION_MS: u64 = 10_000;

// ============================================================
// Types
// ============================================================

/// Actions that can be performed by the browser tool.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BrowseAction {
    /// Extract all visible text content from the page
    GetText,
    /// Get the raw HTML of the page
    GetHtml,
    /// Take a screenshot of the page (returns base64 PNG)
    Screenshot {
        /// Whether to capture full page or just viewport
        #[serde(default)]
        full_page: bool,
    },
    /// Click an element matching the selector
    Click { selector: String },
    /// Type text into an element
    Type {
        selector: String,
        text: String,
        /// Whether to clear existing content first
        #[serde(default)]
        clear: bool,
    },
    /// Wait for an element to appear
    WaitFor {
        selector: String,
        /// Maximum time to wait in milliseconds
        #[serde(default)]
        timeout_ms: Option<u64>,
    },
    /// Execute JavaScript code and return the result
    Execute { script: String },
    /// Extract all links from the page
    ExtractLinks,
    /// Extract data using CSS selectors
    ExtractData {
        /// CSS selector to find elements
        selector: String,
        /// Optional attribute to extract (default: innerText)
        #[serde(default)]
        attribute: Option<String>,
    },
    /// Scroll the page
    Scroll {
        /// Direction: "up", "down", "top", "bottom"
        direction: String,
        /// Amount in pixels (for up/down)
        #[serde(default)]
        amount: Option<i32>,
    },
    /// Submit a form
    SubmitForm {
        /// Form selector
        selector: String,
    },
    /// Select an option from a dropdown
    Select { selector: String, value: String },
    /// Get page metadata (title, URL, meta tags)
    GetMetadata,
    /// Wait for page to be fully loaded
    WaitForLoad {
        /// Load state: "domcontentloaded", "load", "networkidle"
        #[serde(default)]
        state: Option<String>,
    },
}

/// Request parameters for the browser tool.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowseRequest {
    /// URL to navigate to
    pub url: String,
    /// Action to perform
    pub action: BrowseAction,
    /// Optional timeout in milliseconds
    #[serde(default)]
    pub timeout_ms: Option<u64>,
    /// Whether to wait for JavaScript to load
    #[serde(default = "default_true")]
    pub wait_for_js: bool,
    /// Custom user agent
    #[serde(default)]
    pub user_agent: Option<String>,
    /// Additional headers
    #[serde(default)]
    pub headers: Option<std::collections::HashMap<String, String>>,
}

fn default_true() -> bool {
    true
}

/// Result from browser operations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowseResult {
    /// Text content (for GetText, Execute, ExtractData)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Screenshot data as base64 (for Screenshot)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screenshot: Option<String>,
    /// Extracted links (for ExtractLinks)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub links: Option<Vec<String>>,
    /// Page title
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Current URL (may differ from requested due to redirects)
    pub url: String,
    /// Page metadata
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<PageMetadata>,
    /// Success status
    pub success: bool,
    /// Error message if failed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Page metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageMetadata {
    pub title: Option<String>,
    pub description: Option<String>,
    pub keywords: Option<String>,
    pub author: Option<String>,
    pub og_title: Option<String>,
    pub og_description: Option<String>,
    pub og_image: Option<String>,
    pub canonical_url: Option<String>,
}

/// Browser security configuration.
#[derive(Debug, Clone)]
pub struct BrowserSecurityConfig {
    /// Allowed URL schemes (default: http, https)
    pub allowed_schemes: HashSet<String>,
    /// Blocked domains
    pub blocked_domains: HashSet<String>,
    /// Allowed domains (if set, only these domains are allowed)
    pub allowed_domains: Option<HashSet<String>>,
    /// Block private/internal IPs
    pub block_private_ips: bool,
    /// Maximum redirects allowed
    pub max_redirects: u32,
    /// Block file:// URLs
    pub block_file_urls: bool,
}

impl Default for BrowserSecurityConfig {
    fn default() -> Self {
        let mut allowed_schemes = HashSet::new();
        allowed_schemes.insert("http".to_string());
        allowed_schemes.insert("https".to_string());

        let mut blocked_domains = HashSet::new();
        // Block localhost and local domains
        blocked_domains.insert("localhost".to_string());
        blocked_domains.insert("127.0.0.1".to_string());
        blocked_domains.insert("[::1]".to_string());
        blocked_domains.insert("0.0.0.0".to_string());
        // Block cloud metadata endpoints
        blocked_domains.insert("169.254.169.254".to_string());
        blocked_domains.insert("metadata.google.internal".to_string());

        Self {
            allowed_schemes,
            blocked_domains,
            allowed_domains: None,
            block_private_ips: true,
            max_redirects: 10,
            block_file_urls: true,
        }
    }
}

// ============================================================
// Browser Tool Handler
// ============================================================

/// Handler for the browser tool.
pub struct BrowserHandler {
    /// Shared browser instance (lazily initialized)
    browser: Arc<RwLock<Option<Arc<Browser>>>>,
    /// Security configuration
    security_config: BrowserSecurityConfig,
}

impl BrowserHandler {
    /// Create a new browser handler.
    pub fn new() -> Self {
        Self {
            browser: Arc::new(RwLock::new(None)),
            security_config: BrowserSecurityConfig::default(),
        }
    }

    /// Create a new browser handler with custom security config.
    pub fn with_security_config(security_config: BrowserSecurityConfig) -> Self {
        Self {
            browser: Arc::new(RwLock::new(None)),
            security_config,
        }
    }

    /// Get or create the browser instance.
    async fn get_browser(&self) -> Result<Arc<Browser>> {
        // Check if browser already exists
        {
            let guard = self.browser.read().await;
            if let Some(browser) = &*guard {
                // Verify browser is still alive by checking if we can create a page
                if browser.new_page("about:blank").await.is_ok() {
                    return Ok(Arc::clone(browser));
                }
            }
        }

        // Create new browser
        let mut guard = self.browser.write().await;

        // Double-check after acquiring write lock
        if let Some(browser) = &*guard {
            if browser.new_page("about:blank").await.is_ok() {
                return Ok(Arc::clone(browser));
            }
        }

        // Configure browser
        let config = BrowserConfig::builder()
            .no_sandbox()
            .arg("--disable-gpu")
            .window_size(DEFAULT_VIEWPORT_WIDTH, DEFAULT_VIEWPORT_HEIGHT)
            .arg("--disable-dev-shm-usage")
            .arg("--disable-extensions")
            .arg("--disable-background-networking")
            .arg("--disable-sync")
            .arg("--disable-translate")
            .arg("--hide-scrollbars")
            .arg("--mute-audio")
            .arg("--disable-notifications")
            .arg("--disable-popup-blocking")
            .arg("--ignore-certificate-errors")
            .build()
            .map_err(|e| {
                crate::error::CortexError::Internal(format!("Failed to build browser config: {e}"))
            })?;

        // Launch browser
        let (browser, mut handler) = Browser::launch(config).await.map_err(|e| {
            crate::error::CortexError::Internal(format!("Failed to launch browser: {e}"))
        })?;

        // Spawn handler task
        tokio::spawn(async move {
            while let Some(event) = handler.next().await {
                tracing::trace!("Browser event: {:?}", event);
            }
        });

        let browser = Arc::new(browser);
        *guard = Some(Arc::clone(&browser));
        Ok(browser)
    }

    /// Validate URL against security policy.
    fn validate_url(&self, url_str: &str) -> std::result::Result<url::Url, String> {
        let url = url::Url::parse(url_str).map_err(|e| format!("Invalid URL: {e}"))?;

        // Check scheme
        let scheme = url.scheme().to_lowercase();
        if !self.security_config.allowed_schemes.contains(&scheme) {
            return Err(format!(
                "URL scheme '{}' is not allowed. Allowed schemes: {:?}",
                scheme, self.security_config.allowed_schemes
            ));
        }

        // Block file:// URLs
        if self.security_config.block_file_urls && scheme == "file" {
            return Err("file:// URLs are blocked for security reasons".to_string());
        }

        // Get host
        let host = url
            .host_str()
            .ok_or_else(|| "URL must have a host".to_string())?
            .to_lowercase();

        // Check blocked domains
        if self.security_config.blocked_domains.contains(&host) {
            return Err(format!("Domain '{}' is blocked", host));
        }

        // Check if domain ends with blocked domain (subdomain check)
        for blocked in &self.security_config.blocked_domains {
            if host.ends_with(&format!(".{blocked}")) {
                return Err(format!("Domain '{}' is blocked", host));
            }
        }

        // Check allowed domains (if allowlist is set)
        if let Some(allowed) = &self.security_config.allowed_domains {
            let mut is_allowed = false;
            for domain in allowed {
                if host == *domain || host.ends_with(&format!(".{domain}")) {
                    is_allowed = true;
                    break;
                }
            }
            if !is_allowed {
                return Err(format!("Domain '{}' is not in the allowlist", host));
            }
        }

        // Check for private IPs
        if self.security_config.block_private_ips {
            if let Ok(ip) = host.parse::<std::net::IpAddr>() {
                if is_private_ip(&ip) {
                    return Err(format!("Private IP address '{}' is blocked", ip));
                }
            }
        }

        Ok(url)
    }

    /// Execute the browse action.
    async fn execute_action(
        &self,
        page: &Page,
        action: &BrowseAction,
        timeout_duration: Duration,
    ) -> std::result::Result<BrowseResult, String> {
        let current_url = page
            .url()
            .await
            .map_err(|e| format!("Failed to get URL: {e}"))?
            .unwrap_or_default();

        match action {
            BrowseAction::GetText => {
                let text = timeout(timeout_duration, async {
                    page.evaluate("document.body.innerText")
                        .await
                        .map_err(|e| format!("Failed to get text: {e}"))
                })
                .await
                .map_err(|_| "Timeout getting page text".to_string())??;

                let content: String = text
                    .into_value()
                    .map_err(|e| format!("Failed to parse text: {e}"))?;

                // Truncate if too long
                let content = if content.len() > MAX_CONTENT_SIZE {
                    format!(
                        "{}...\n[Truncated at {} chars, total: {} chars]",
                        &content[..MAX_CONTENT_SIZE],
                        MAX_CONTENT_SIZE,
                        content.len()
                    )
                } else {
                    content
                };

                let title = page.get_title().await.ok().flatten();

                Ok(BrowseResult {
                    content: Some(content),
                    screenshot: None,
                    links: None,
                    title,
                    url: current_url,
                    metadata: None,
                    success: true,
                    error: None,
                })
            }

            BrowseAction::GetHtml => {
                let html = timeout(timeout_duration, async {
                    page.evaluate("document.documentElement.outerHTML")
                        .await
                        .map_err(|e| format!("Failed to get HTML: {e}"))
                })
                .await
                .map_err(|_| "Timeout getting page HTML".to_string())??;

                let content: String = html
                    .into_value()
                    .map_err(|e| format!("Failed to parse HTML: {e}"))?;

                // Truncate if too long
                let content = if content.len() > MAX_CONTENT_SIZE {
                    format!(
                        "{}...\n[Truncated at {} chars, total: {} chars]",
                        &content[..MAX_CONTENT_SIZE],
                        MAX_CONTENT_SIZE,
                        content.len()
                    )
                } else {
                    content
                };

                let title = page.get_title().await.ok().flatten();

                Ok(BrowseResult {
                    content: Some(content),
                    screenshot: None,
                    links: None,
                    title,
                    url: current_url,
                    metadata: None,
                    success: true,
                    error: None,
                })
            }

            BrowseAction::Screenshot { full_page } => {
                let screenshot_data = if *full_page {
                    page.screenshot(
                        chromiumoxide::page::ScreenshotParams::builder()
                            .full_page(true)
                            .build(),
                    )
                    .await
                } else {
                    page.screenshot(chromiumoxide::page::ScreenshotParams::default())
                        .await
                }
                .map_err(|e| format!("Failed to take screenshot: {e}"))?;

                let base64_screenshot = BASE64.encode(&screenshot_data);
                let title = page.get_title().await.ok().flatten();

                Ok(BrowseResult {
                    content: None,
                    screenshot: Some(base64_screenshot),
                    links: None,
                    title,
                    url: current_url,
                    metadata: None,
                    success: true,
                    error: None,
                })
            }

            BrowseAction::Click { selector } => {
                let element = timeout(timeout_duration, async {
                    page.find_element(selector)
                        .await
                        .map_err(|e| format!("Element not found '{}': {}", selector, e))
                })
                .await
                .map_err(|_| format!("Timeout finding element '{}'", selector))??;

                element
                    .click()
                    .await
                    .map_err(|e| format!("Failed to click element: {e}"))?;

                // Wait a bit for any navigation/effects
                tokio::time::sleep(Duration::from_millis(500)).await;

                let new_url = page.url().await.ok().flatten().unwrap_or(current_url);

                Ok(BrowseResult {
                    content: Some(format!("Clicked element: {}", selector)),
                    screenshot: None,
                    links: None,
                    title: None,
                    url: new_url,
                    metadata: None,
                    success: true,
                    error: None,
                })
            }

            BrowseAction::Type {
                selector,
                text,
                clear,
            } => {
                let element = timeout(timeout_duration, async {
                    page.find_element(selector)
                        .await
                        .map_err(|e| format!("Element not found '{}': {}", selector, e))
                })
                .await
                .map_err(|_| format!("Timeout finding element '{}'", selector))??;

                if *clear {
                    // Clear existing content by triple-clicking and typing
                    element.click().await.ok();
                    page.evaluate("document.execCommand('selectAll', false, null)")
                        .await
                        .ok();
                }

                element
                    .type_str(text)
                    .await
                    .map_err(|e| format!("Failed to type text: {e}"))?;

                Ok(BrowseResult {
                    content: Some(format!("Typed text into element: {}", selector)),
                    screenshot: None,
                    links: None,
                    title: None,
                    url: current_url,
                    metadata: None,
                    success: true,
                    error: None,
                })
            }

            BrowseAction::WaitFor {
                selector,
                timeout_ms,
            } => {
                let wait_timeout = Duration::from_millis(
                    timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS).min(MAX_TIMEOUT_MS),
                );

                timeout(wait_timeout, async {
                    page.find_element(selector)
                        .await
                        .map_err(|e| format!("Element not found '{}': {}", selector, e))
                })
                .await
                .map_err(|_| format!("Timeout waiting for element '{}'", selector))??;

                Ok(BrowseResult {
                    content: Some(format!("Element found: {}", selector)),
                    screenshot: None,
                    links: None,
                    title: None,
                    url: current_url,
                    metadata: None,
                    success: true,
                    error: None,
                })
            }

            BrowseAction::Execute { script } => {
                // Safety check: limit script size
                if script.len() > 10000 {
                    return Err("Script too large (max 10000 characters)".to_string());
                }

                let result = timeout(Duration::from_millis(MAX_JS_EXECUTION_MS), async {
                    page.evaluate(script.as_str())
                        .await
                        .map_err(|e| format!("JavaScript error: {e}"))
                })
                .await
                .map_err(|_| "JavaScript execution timeout".to_string())??;

                let content = serde_json::to_string_pretty(&result.value())
                    .unwrap_or_else(|_| "undefined".to_string());

                Ok(BrowseResult {
                    content: Some(content),
                    screenshot: None,
                    links: None,
                    title: None,
                    url: current_url,
                    metadata: None,
                    success: true,
                    error: None,
                })
            }

            BrowseAction::ExtractLinks => {
                let result = page
                    .evaluate(
                        r#"
                        Array.from(document.querySelectorAll('a[href]'))
                            .map(a => a.href)
                            .filter(href => href && !href.startsWith('javascript:'))
                    "#,
                    )
                    .await
                    .map_err(|e| format!("Failed to extract links: {e}"))?;

                let links: Vec<String> = result
                    .into_value()
                    .map_err(|e| format!("Failed to parse links: {e}"))?;

                // Deduplicate and limit
                let links: Vec<String> = links
                    .into_iter()
                    .collect::<HashSet<_>>()
                    .into_iter()
                    .take(MAX_LINKS)
                    .collect();

                let title = page.get_title().await.ok().flatten();

                Ok(BrowseResult {
                    content: None,
                    screenshot: None,
                    links: Some(links),
                    title,
                    url: current_url,
                    metadata: None,
                    success: true,
                    error: None,
                })
            }

            BrowseAction::ExtractData {
                selector,
                attribute,
            } => {
                let attr = attribute.clone().unwrap_or_else(|| "innerText".to_string());
                let script = format!(
                    r#"
                    Array.from(document.querySelectorAll({selector}))
                        .map(el => el.{attr} || el.getAttribute({attr_quoted}) || '')
                        .filter(v => v)
                    "#,
                    selector = serde_json::to_string(selector).unwrap_or_default(),
                    attr = attr,
                    attr_quoted = serde_json::to_string(&attr).unwrap_or_default()
                );

                let result = page
                    .evaluate(script)
                    .await
                    .map_err(|e| format!("Failed to extract data: {e}"))?;

                let data: Vec<String> = result.into_value().unwrap_or_default();
                let content = data.join("\n");

                // Truncate if too long
                let content = if content.len() > MAX_CONTENT_SIZE {
                    format!("{}...\n[Truncated]", &content[..MAX_CONTENT_SIZE])
                } else {
                    content
                };

                let title = page.get_title().await.ok().flatten();

                Ok(BrowseResult {
                    content: Some(content),
                    screenshot: None,
                    links: None,
                    title,
                    url: current_url,
                    metadata: None,
                    success: true,
                    error: None,
                })
            }

            BrowseAction::Scroll { direction, amount } => {
                let script = match direction.as_str() {
                    "up" => format!("window.scrollBy(0, -{})", amount.unwrap_or(500)),
                    "down" => format!("window.scrollBy(0, {})", amount.unwrap_or(500)),
                    "top" => "window.scrollTo(0, 0)".to_string(),
                    "bottom" => "window.scrollTo(0, document.body.scrollHeight)".to_string(),
                    _ => return Err(format!("Invalid scroll direction: {}", direction)),
                };

                page.evaluate(script)
                    .await
                    .map_err(|e| format!("Failed to scroll: {e}"))?;

                Ok(BrowseResult {
                    content: Some(format!("Scrolled {}", direction)),
                    screenshot: None,
                    links: None,
                    title: None,
                    url: current_url,
                    metadata: None,
                    success: true,
                    error: None,
                })
            }

            BrowseAction::SubmitForm { selector } => {
                let script = format!(
                    "document.querySelector({}).submit()",
                    serde_json::to_string(selector).unwrap_or_default()
                );

                page.evaluate(script)
                    .await
                    .map_err(|e| format!("Failed to submit form: {e}"))?;

                // Wait for navigation
                tokio::time::sleep(Duration::from_millis(1000)).await;

                let new_url = page.url().await.ok().flatten().unwrap_or(current_url);

                Ok(BrowseResult {
                    content: Some("Form submitted".to_string()),
                    screenshot: None,
                    links: None,
                    title: None,
                    url: new_url,
                    metadata: None,
                    success: true,
                    error: None,
                })
            }

            BrowseAction::Select { selector, value } => {
                let script = format!(
                    r#"
                    const select = document.querySelector({selector});
                    if (select) {{
                        select.value = {value};
                        select.dispatchEvent(new Event('change', {{ bubbles: true }}));
                        true
                    }} else {{
                        false
                    }}
                    "#,
                    selector = serde_json::to_string(selector).unwrap_or_default(),
                    value = serde_json::to_string(value).unwrap_or_default()
                );

                let result = page
                    .evaluate(script)
                    .await
                    .map_err(|e| format!("Failed to select option: {e}"))?;

                let success: bool = result.into_value().unwrap_or(false);

                if success {
                    Ok(BrowseResult {
                        content: Some(format!("Selected '{}' in {}", value, selector)),
                        screenshot: None,
                        links: None,
                        title: None,
                        url: current_url,
                        metadata: None,
                        success: true,
                        error: None,
                    })
                } else {
                    Err(format!("Select element not found: {}", selector))
                }
            }

            BrowseAction::GetMetadata => {
                let script = r#"
                    ({
                        title: document.title || null,
                        description: document.querySelector('meta[name="description"]')?.content || null,
                        keywords: document.querySelector('meta[name="keywords"]')?.content || null,
                        author: document.querySelector('meta[name="author"]')?.content || null,
                        og_title: document.querySelector('meta[property="og:title"]')?.content || null,
                        og_description: document.querySelector('meta[property="og:description"]')?.content || null,
                        og_image: document.querySelector('meta[property="og:image"]')?.content || null,
                        canonical_url: document.querySelector('link[rel="canonical"]')?.href || null
                    })
                "#;

                let result = page
                    .evaluate(script)
                    .await
                    .map_err(|e| format!("Failed to get metadata: {e}"))?;

                let metadata: PageMetadata = result.into_value().unwrap_or(PageMetadata {
                    title: None,
                    description: None,
                    keywords: None,
                    author: None,
                    og_title: None,
                    og_description: None,
                    og_image: None,
                    canonical_url: None,
                });

                Ok(BrowseResult {
                    content: None,
                    screenshot: None,
                    links: None,
                    title: metadata.title.clone(),
                    url: current_url,
                    metadata: Some(metadata),
                    success: true,
                    error: None,
                })
            }

            BrowseAction::WaitForLoad { state } => {
                let load_state = state.clone().unwrap_or_else(|| "load".to_string());

                match load_state.as_str() {
                    "domcontentloaded" => {
                        page.evaluate("document.readyState")
                            .await
                            .map_err(|e| format!("Wait failed: {e}"))?;
                    }
                    "load" => {
                        page.evaluate(
                            r#"
                            new Promise(resolve => {
                                if (document.readyState === 'complete') {
                                    resolve();
                                } else {
                                    window.addEventListener('load', resolve);
                                }
                            })
                            "#,
                        )
                        .await
                        .map_err(|e| format!("Wait failed: {e}"))?;
                    }
                    "networkidle" => {
                        // Wait a bit and check for network activity
                        tokio::time::sleep(Duration::from_secs(2)).await;
                    }
                    _ => return Err(format!("Invalid load state: {}", load_state)),
                }

                let title = page.get_title().await.ok().flatten();

                Ok(BrowseResult {
                    content: Some(format!("Page loaded ({})", load_state)),
                    screenshot: None,
                    links: None,
                    title,
                    url: current_url,
                    metadata: None,
                    success: true,
                    error: None,
                })
            }
        }
    }

    /// Get the tool definition for this handler.
    pub fn definition() -> ToolDefinition {
        ToolDefinition::new(
            "Browser",
            "Browse web pages using a headless browser. Supports JavaScript rendering, screenshots, \
             form interactions, and data extraction. Use for pages that require JavaScript or \
             for interactive web tasks.",
            json!({
                "type": "object",
                "properties": {
                    "url": {
                        "type": "string",
                        "description": "The URL to navigate to"
                    },
                    "action": {
                        "type": "object",
                        "description": "The action to perform on the page",
                        "oneOf": [
                            {
                                "type": "object",
                                "properties": {
                                    "type": { "const": "get_text" }
                                },
                                "required": ["type"],
                                "description": "Extract all visible text content"
                            },
                            {
                                "type": "object",
                                "properties": {
                                    "type": { "const": "get_html" }
                                },
                                "required": ["type"],
                                "description": "Get raw HTML"
                            },
                            {
                                "type": "object",
                                "properties": {
                                    "type": { "const": "screenshot" },
                                    "full_page": {
                                        "type": "boolean",
                                        "description": "Capture full page or just viewport"
                                    }
                                },
                                "required": ["type"],
                                "description": "Take a screenshot (returns base64 PNG)"
                            },
                            {
                                "type": "object",
                                "properties": {
                                    "type": { "const": "click" },
                                    "selector": {
                                        "type": "string",
                                        "description": "CSS selector of element to click"
                                    }
                                },
                                "required": ["type", "selector"],
                                "description": "Click an element"
                            },
                            {
                                "type": "object",
                                "properties": {
                                    "type": { "const": "type" },
                                    "selector": {
                                        "type": "string",
                                        "description": "CSS selector of input element"
                                    },
                                    "text": {
                                        "type": "string",
                                        "description": "Text to type"
                                    },
                                    "clear": {
                                        "type": "boolean",
                                        "description": "Clear existing content first"
                                    }
                                },
                                "required": ["type", "selector", "text"],
                                "description": "Type text into an element"
                            },
                            {
                                "type": "object",
                                "properties": {
                                    "type": { "const": "wait_for" },
                                    "selector": {
                                        "type": "string",
                                        "description": "CSS selector to wait for"
                                    },
                                    "timeout_ms": {
                                        "type": "integer",
                                        "description": "Maximum wait time in milliseconds"
                                    }
                                },
                                "required": ["type", "selector"],
                                "description": "Wait for an element to appear"
                            },
                            {
                                "type": "object",
                                "properties": {
                                    "type": { "const": "execute" },
                                    "script": {
                                        "type": "string",
                                        "description": "JavaScript code to execute"
                                    }
                                },
                                "required": ["type", "script"],
                                "description": "Execute JavaScript and return result"
                            },
                            {
                                "type": "object",
                                "properties": {
                                    "type": { "const": "extract_links" }
                                },
                                "required": ["type"],
                                "description": "Extract all links from the page"
                            },
                            {
                                "type": "object",
                                "properties": {
                                    "type": { "const": "extract_data" },
                                    "selector": {
                                        "type": "string",
                                        "description": "CSS selector to find elements"
                                    },
                                    "attribute": {
                                        "type": "string",
                                        "description": "Attribute to extract (default: innerText)"
                                    }
                                },
                                "required": ["type", "selector"],
                                "description": "Extract data using CSS selectors"
                            },
                            {
                                "type": "object",
                                "properties": {
                                    "type": { "const": "scroll" },
                                    "direction": {
                                        "type": "string",
                                        "enum": ["up", "down", "top", "bottom"],
                                        "description": "Scroll direction"
                                    },
                                    "amount": {
                                        "type": "integer",
                                        "description": "Pixels to scroll (for up/down)"
                                    }
                                },
                                "required": ["type", "direction"],
                                "description": "Scroll the page"
                            },
                            {
                                "type": "object",
                                "properties": {
                                    "type": { "const": "submit_form" },
                                    "selector": {
                                        "type": "string",
                                        "description": "CSS selector of the form"
                                    }
                                },
                                "required": ["type", "selector"],
                                "description": "Submit a form"
                            },
                            {
                                "type": "object",
                                "properties": {
                                    "type": { "const": "select" },
                                    "selector": {
                                        "type": "string",
                                        "description": "CSS selector of the select element"
                                    },
                                    "value": {
                                        "type": "string",
                                        "description": "Value to select"
                                    }
                                },
                                "required": ["type", "selector", "value"],
                                "description": "Select an option from a dropdown"
                            },
                            {
                                "type": "object",
                                "properties": {
                                    "type": { "const": "get_metadata" }
                                },
                                "required": ["type"],
                                "description": "Get page metadata (title, description, OG tags)"
                            },
                            {
                                "type": "object",
                                "properties": {
                                    "type": { "const": "wait_for_load" },
                                    "state": {
                                        "type": "string",
                                        "enum": ["domcontentloaded", "load", "networkidle"],
                                        "description": "Load state to wait for"
                                    }
                                },
                                "required": ["type"],
                                "description": "Wait for page to be loaded"
                            }
                        ]
                    },
                    "timeout_ms": {
                        "type": "integer",
                        "description": "Timeout in milliseconds (default: 30000, max: 300000)"
                    },
                    "wait_for_js": {
                        "type": "boolean",
                        "description": "Wait for JavaScript to load (default: true)"
                    },
                    "user_agent": {
                        "type": "string",
                        "description": "Custom User-Agent string"
                    }
                },
                "required": ["url", "action"]
            }),
        )
    }
}

impl Default for BrowserHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ToolHandler for BrowserHandler {
    fn name(&self) -> &str {
        "Browser"
    }

    async fn execute(&self, arguments: Value, _context: &ToolContext) -> Result<ToolResult> {
        // Parse request
        let request: BrowseRequest = serde_json::from_value(arguments).map_err(|e| {
            crate::error::CortexError::InvalidInput(format!("Invalid browser request: {e}"))
        })?;

        // Validate URL
        let url = match self.validate_url(&request.url) {
            Ok(url) => url,
            Err(e) => return Ok(ToolResult::error(format!("URL validation failed: {e}"))),
        };

        // Get timeout
        let timeout_ms = request
            .timeout_ms
            .unwrap_or(DEFAULT_TIMEOUT_MS)
            .min(MAX_TIMEOUT_MS);
        let timeout_duration = Duration::from_millis(timeout_ms);

        // Get or create browser
        let browser = match self.get_browser().await {
            Ok(b) => b,
            Err(e) => {
                return Ok(ToolResult::error(format!(
                    "Failed to initialize browser: {}. Make sure Chrome/Chromium is installed.",
                    e
                )));
            }
        };

        // Create new page
        let page = match timeout(timeout_duration, browser.new_page(url.as_str())).await {
            Ok(Ok(page)) => page,
            Ok(Err(e)) => {
                return Ok(ToolResult::error(format!("Failed to create page: {e}")));
            }
            Err(_) => {
                return Ok(ToolResult::error("Timeout creating page"));
            }
        };

        // Set custom user agent if provided
        if let Some(user_agent) = &request.user_agent {
            if let Err(e) = page.set_user_agent(user_agent).await {
                tracing::warn!("Failed to set user agent: {}", e);
            }
        }

        // Wait for page load if requested
        if request.wait_for_js {
            // Wait for domcontentloaded
            if let Err(e) = timeout(timeout_duration, page.evaluate("document.readyState")).await {
                tracing::warn!("Page load timeout: {}", e);
            }

            // Give JS a moment to execute
            tokio::time::sleep(Duration::from_millis(500)).await;
        }

        // Execute the action
        match self
            .execute_action(&page, &request.action, timeout_duration)
            .await
        {
            Ok(result) => {
                // Format result as string
                let output = serde_json::to_string_pretty(&result)
                    .unwrap_or_else(|_| "Failed to serialize result".to_string());
                Ok(ToolResult::success(output))
            }
            Err(e) => Ok(ToolResult::error(e)),
        }
    }
}

// ============================================================
// Helper Functions
// ============================================================

/// Check if an IP address is private/internal.
fn is_private_ip(ip: &std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(ipv4) => {
            ipv4.is_loopback()
                || ipv4.is_private()
                || ipv4.is_link_local()
                || ipv4.is_broadcast()
                || ipv4.is_documentation()
                || ipv4.is_unspecified()
                // AWS metadata endpoint
                || ipv4.octets() == [169, 254, 169, 254]
                // Reserved ranges
                || ipv4.octets()[0] == 0
                || ipv4.octets()[0] == 100 && ipv4.octets()[1] >= 64 && ipv4.octets()[1] <= 127
                || ipv4.octets()[0] == 192 && ipv4.octets()[1] == 0 && ipv4.octets()[2] == 0
                || ipv4.octets()[0] == 192 && ipv4.octets()[1] == 0 && ipv4.octets()[2] == 2
                || ipv4.octets()[0] == 198 && ipv4.octets()[1] >= 18 && ipv4.octets()[1] <= 19
                || ipv4.octets()[0] >= 240
        }
        std::net::IpAddr::V6(ipv6) => {
            ipv6.is_loopback()
                || ipv6.is_unspecified()
                // Unique local addresses
                || (ipv6.segments()[0] & 0xfe00) == 0xfc00
                // Link-local addresses
                || (ipv6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_security_config_default() {
        let config = BrowserSecurityConfig::default();
        assert!(config.allowed_schemes.contains("http"));
        assert!(config.allowed_schemes.contains("https"));
        assert!(config.blocked_domains.contains("localhost"));
        assert!(config.blocked_domains.contains("127.0.0.1"));
        assert!(config.block_private_ips);
    }

    #[test]
    fn test_url_validation() {
        let handler = BrowserHandler::new();

        // Valid URLs
        assert!(handler.validate_url("https://example.com").is_ok());
        assert!(
            handler
                .validate_url("http://google.com/search?q=test")
                .is_ok()
        );

        // Invalid URLs
        assert!(handler.validate_url("http://localhost").is_err());
        assert!(handler.validate_url("http://127.0.0.1").is_err());
        assert!(handler.validate_url("http://192.168.1.1").is_err());
        assert!(handler.validate_url("http://10.0.0.1").is_err());
        assert!(handler.validate_url("file:///etc/passwd").is_err());
        assert!(handler.validate_url("ftp://example.com").is_err());
        assert!(handler.validate_url("http://169.254.169.254").is_err());
    }

    #[test]
    fn test_private_ip_detection() {
        use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

        // Private IPv4
        assert!(is_private_ip(&IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1))));
        assert!(is_private_ip(&IpAddr::V4(Ipv4Addr::new(172, 16, 0, 1))));
        assert!(is_private_ip(&IpAddr::V4(Ipv4Addr::new(192, 168, 1, 1))));
        assert!(is_private_ip(&IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1))));
        assert!(is_private_ip(&IpAddr::V4(Ipv4Addr::new(
            169, 254, 169, 254
        ))));

        // Public IPv4
        assert!(!is_private_ip(&IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))));
        assert!(!is_private_ip(&IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))));

        // Private IPv6
        assert!(is_private_ip(&IpAddr::V6(Ipv6Addr::LOCALHOST)));

        // Public IPv6
        assert!(!is_private_ip(&IpAddr::V6(Ipv6Addr::new(
            0x2607, 0xf8b0, 0x4004, 0x800, 0, 0, 0, 0x200e
        ))));
    }

    #[test]
    fn test_browse_action_serialization() {
        let action = BrowseAction::GetText;
        let json = serde_json::to_string(&action).unwrap();
        assert!(json.contains("get_text"));

        let action = BrowseAction::Click {
            selector: "#button".to_string(),
        };
        let json = serde_json::to_string(&action).unwrap();
        assert!(json.contains("click"));
        assert!(json.contains("#button"));

        let action = BrowseAction::Type {
            selector: "#input".to_string(),
            text: "hello".to_string(),
            clear: true,
        };
        let json = serde_json::to_string(&action).unwrap();
        assert!(json.contains("type"));
        assert!(json.contains("#input"));
        assert!(json.contains("hello"));
    }

    #[test]
    fn test_handler_name() {
        let handler = BrowserHandler::new();
        assert_eq!(handler.name(), "Browser");
    }

    #[test]
    fn test_tool_definition() {
        let def = BrowserHandler::definition();
        assert_eq!(def.name, "Browser");
        assert!(def.description.contains("headless browser"));
        assert!(def.parameters.get("properties").is_some());
    }
}
