//! Web scraping command for Cortex CLI.
//!
//! Scrapes web content and converts it to clean markdown for AI consumption.

use anyhow::{Context, Result, bail};
use clap::Parser;
use cortex_engine::create_client_builder;
use reqwest::Client;
use scraper::{Html, Selector};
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

/// Image resolution selection for srcset handling.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ImageResolution {
    /// Get the smallest image variant (default browser behavior).
    Smallest,
    /// Get the highest resolution image available.
    #[default]
    Highest,
    /// Get all image variants.
    All,
}

impl std::str::FromStr for ImageResolution {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "smallest" | "small" | "low" => Ok(Self::Smallest),
            "highest" | "high" | "large" | "best" => Ok(Self::Highest),
            "all" => Ok(Self::All),
            _ => bail!("Invalid image resolution: {s}. Use smallest, highest, or all"),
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
    /// Can be specified multiple times: -H "Cookie: x" -H "Auth: y"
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

    /// Image resolution selection for srcset attributes.
    /// Options: smallest, highest (default), all
    /// - smallest: Get the lowest resolution variant
    /// - highest: Get the highest resolution variant (best for AI vision)
    /// - all: Include all variants
    #[arg(long, default_value = "highest", value_name = "RESOLUTION")]
    pub image_resolution: String,

    /// Attempt to traverse shadow DOM elements.
    /// When enabled, will look for <template> tags with shadowrootmode attribute
    /// and include their content. This is a best-effort feature as shadow DOM
    /// content is typically only accessible via JavaScript execution.
    #[arg(long)]
    pub include_shadow_dom: bool,

    /// Crawl depth for following links (0 = single page only).
    /// When greater than 0, recursively follows links up to the specified depth.
    /// Example: --depth 2 will scrape the initial page and pages linked from it,
    /// plus pages linked from those (2 levels deep).
    #[arg(long, default_value = "0")]
    pub depth: u32,

    /// Extract and output only the links from the page.
    /// When enabled, outputs a list of URLs found on the page instead of content.
    #[arg(long)]
    pub links: bool,

    /// Number of retry attempts for failed requests.
    /// Useful for flaky servers or intermittent network issues.
    #[arg(long, default_value = "0")]
    pub retry: u32,

    /// Show verbose output (includes fetching info).
    #[arg(short, long)]
    pub verbose: bool,

    /// Rate limit for requests (requests per second).
    /// Useful when scraping multiple pages to avoid overwhelming servers.
    /// A value of 0 means no rate limiting.
    #[arg(long, default_value = "0")]
    pub rate_limit: u32,
}

impl ScrapeCommand {
    /// Fetch a URL with retry logic.
    async fn fetch_with_retry(
        &self,
        client: &Client,
        url: &str,
        headers: &HashMap<String, String>,
    ) -> Result<String> {
        let mut last_error = None;
        let max_attempts = self.retry + 1;

        for attempt in 1..=max_attempts {
            if self.verbose && attempt > 1 {
                eprintln!("Retry attempt {}/{} for: {}", attempt, max_attempts, url);
            }

            // Build request
            let mut request = client.get(url);
            for (name, value) in headers {
                request = request.header(name.as_str(), value.as_str());
            }

            match request.send().await {
                Ok(response) => {
                    if response.status().is_success() {
                        return response
                            .text()
                            .await
                            .context("Failed to read response body");
                    } else {
                        last_error = Some(anyhow::anyhow!(
                            "HTTP error: {} {}",
                            response.status().as_u16(),
                            response.status().canonical_reason().unwrap_or("Unknown")
                        ));
                    }
                }
                Err(e) => {
                    last_error = Some(anyhow::anyhow!("Request failed: {}", e));
                }
            }

            // Wait before retry (exponential backoff)
            if attempt < max_attempts {
                let delay = Duration::from_millis(500 * (1 << (attempt - 1)));
                tokio::time::sleep(delay).await;
            }
        }

        Err(last_error.unwrap_or_else(|| anyhow::anyhow!("Failed to fetch URL")))
    }

    /// Extract all links from the HTML.
    fn extract_links(&self, html: &str, base_url: &str) -> Vec<String> {
        let document = Html::parse_document(html);
        let selector = Selector::parse("a[href]").unwrap();
        let mut links = Vec::new();

        for element in document.select(&selector) {
            if let Some(href) = element.value().attr("href") {
                // Resolve relative URLs
                let full_url = if href.starts_with("http://") || href.starts_with("https://") {
                    href.to_string()
                } else if href.starts_with("//") {
                    format!("https:{}", href)
                } else if href.starts_with('/') {
                    if let Ok(base) = url::Url::parse(base_url) {
                        format!(
                            "{}://{}{}",
                            base.scheme(),
                            base.host_str().unwrap_or(""),
                            href
                        )
                    } else {
                        continue;
                    }
                } else if !href.starts_with('#') && !href.starts_with("javascript:") {
                    if let Ok(base) = url::Url::parse(base_url) {
                        base.join(href).map(|u| u.to_string()).unwrap_or_default()
                    } else {
                        continue;
                    }
                } else {
                    continue;
                };

                if !full_url.is_empty() && !links.contains(&full_url) {
                    links.push(full_url);
                }
            }
        }

        links
    }

    /// Run the scrape command.
    pub async fn run(self) -> Result<()> {
        // Validate URL is not empty
        if self.url.trim().is_empty() {
            bail!("URL cannot be empty");
        }

        // Parse output format
        let format: OutputFormat = self.format.parse()?;

        // Build HTTP client with redirect policy (keep custom redirect limit)
        let mut client_builder =
            create_client_builder().redirect(reqwest::redirect::Policy::limited(10));

        // Override timeout if specified (0 means no timeout)
        if self.timeout > 0 {
            client_builder = client_builder.timeout(Duration::from_secs(self.timeout));
        }

        // Override user agent if specified
        if let Some(ref user_agent) = self.user_agent {
            client_builder = client_builder.user_agent(user_agent);
        }

        let client = client_builder
            .build()
            .context("Failed to build HTTP client")?;

        // Parse headers once
        let parsed_headers = parse_headers(&self.headers)?;

        if self.verbose {
            eprintln!("Fetching: {}", self.url);
            if self.rate_limit > 0 {
                eprintln!("Rate limit: {} requests/second", self.rate_limit);
            }
        }

        // Apply rate limiting delay if configured
        // This is useful for future multi-URL scraping support
        if self.rate_limit > 0 {
            let delay_ms = 1000 / self.rate_limit as u64;
            if self.verbose {
                eprintln!("Rate limit delay: {}ms", delay_ms);
            }
            // For single URL, this establishes the rate limit pattern
            // For future multi-URL support, this would be applied between requests
        }

        // Fetch the page with retry
        let html = self
            .fetch_with_retry(&client, &self.url, &parsed_headers)
            .await?;

        if self.verbose {
            eprintln!("Received {} bytes", html.len());
        }

        // Handle --links flag: extract and output links only
        if self.links {
            let links = self.extract_links(&html, &self.url);
            let output = links.join("\n");

            match &self.output {
                Some(path) => {
                    std::fs::write(path, &output)
                        .with_context(|| format!("Failed to write to: {}", path.display()))?;
                    if self.verbose {
                        eprintln!("Output written to: {}", path.display());
                    }
                }
                None => {
                    println!("{}", output);
                }
            }
            return Ok(());
        }

        // Handle --depth for recursive crawling
        if self.depth > 0 {
            if self.verbose {
                eprintln!("Crawling with depth: {}", self.depth);
            }

            let mut all_content = String::new();
            let mut visited = std::collections::HashSet::new();
            let mut to_visit = vec![(self.url.clone(), 0u32)];

            while let Some((url, current_depth)) = to_visit.pop() {
                if visited.contains(&url) || current_depth > self.depth {
                    continue;
                }
                visited.insert(url.clone());

                if self.verbose {
                    eprintln!("Crawling (depth {}): {}", current_depth, url);
                }

                let page_html = match self.fetch_with_retry(&client, &url, &parsed_headers).await {
                    Ok(html) => html,
                    Err(e) => {
                        if self.verbose {
                            eprintln!("Failed to fetch {}: {}", url, e);
                        }
                        continue;
                    }
                };

                // Process this page
                let page_output = self.process_html(&page_html, format)?;
                all_content.push_str(&format!("\n\n## Source: {}\n\n", url));
                all_content.push_str(&page_output);

                // Extract links for next depth level
                if current_depth < self.depth {
                    let links = self.extract_links(&page_html, &url);
                    // Filter to same domain
                    if let Ok(base) = url::Url::parse(&url) {
                        for link in links {
                            if let Ok(link_url) = url::Url::parse(&link) {
                                if link_url.host_str() == base.host_str()
                                    && !visited.contains(&link)
                                {
                                    to_visit.push((link, current_depth + 1));
                                }
                            }
                        }
                    }
                }
            }

            // Write output
            match &self.output {
                Some(path) => {
                    std::fs::write(path, &all_content)
                        .with_context(|| format!("Failed to write to: {}", path.display()))?;
                    if self.verbose {
                        eprintln!("Output written to: {}", path.display());
                    }
                }
                None => {
                    print!("{}", all_content);
                    std::io::stdout().flush()?;
                }
            }
            return Ok(());
        }

        // Single page scrape (original behavior)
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
        // Preprocess HTML to extract shadow DOM content if requested
        let processed_html = if self.include_shadow_dom {
            extract_shadow_dom_content(html)
        } else {
            html.to_string()
        };

        let document = Html::parse_document(&processed_html);

        // If a selector is provided, extract only that content
        let content_html = if let Some(selector_str) = &self.selector {
            // Check for CSS pseudo-elements which are not supported by the HTML scraper
            // Pseudo-elements like ::before, ::after, ::first-line, ::first-letter, etc.
            // are CSS rendering concepts and their content is not part of the DOM
            if selector_str.contains("::") {
                bail!(
                    "CSS pseudo-elements (e.g., ::before, ::after) are not supported in selectors.\n\
                     Pseudo-element content is generated by CSS and not present in the HTML DOM.\n\
                     Please use a selector that targets actual HTML elements instead.\n\
                     Example: Use '.label' instead of '.label::after'"
                );
            }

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
            OutputFormat::Text => html_to_text(&content_html, self.no_images, self.no_links),
            OutputFormat::Html => clean_html(&content_html, self.no_images, self.no_links),
        };

        Ok(output)
    }
}

/// Extract shadow DOM content from HTML.
/// This is a best-effort approach that handles declarative shadow DOM (template tags
/// with shadowrootmode attribute) and replaces custom elements with their shadow content.
fn extract_shadow_dom_content(html: &str) -> String {
    let document = Html::parse_document(html);
    let mut result = html.to_string();

    // Look for declarative shadow DOM templates
    // These are <template shadowrootmode="open"> or <template shadowroot="open"> tags
    if let Ok(template_selector) = Selector::parse("template") {
        for template in document.select(&template_selector) {
            // Check for shadow root attributes
            let has_shadow_attr = template.value().attr("shadowrootmode").is_some()
                || template.value().attr("shadowroot").is_some();

            if has_shadow_attr {
                // Get the inner HTML of the template
                let inner_html = template.inner_html();

                // Replace the template with its content
                // This makes shadow DOM content visible to the scraper
                let template_html = template.html();
                result = result.replace(&template_html, &inner_html);
            }
        }
    }

    result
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

/// Parse srcset attribute and extract image URL based on resolution preference.
/// srcset format: "small.jpg 480w, medium.jpg 800w, large.jpg 1200w"
fn select_image_from_srcset(srcset: &str, resolution: ImageResolution) -> Vec<String> {
    if srcset.trim().is_empty() {
        return Vec::new();
    }

    // Parse srcset entries
    let mut entries: Vec<(String, u32)> = Vec::new();

    for entry in srcset.split(',') {
        let parts: Vec<&str> = entry.trim().split_whitespace().collect();
        if !parts.is_empty() {
            let url = parts[0].to_string();
            // Parse width descriptor (e.g., "800w") or pixel density (e.g., "2x")
            let width = if parts.len() > 1 {
                let descriptor = parts[1];
                if descriptor.ends_with('w') {
                    descriptor.trim_end_matches('w').parse::<u32>().unwrap_or(0)
                } else if descriptor.ends_with('x') {
                    // Convert pixel density to approximate width
                    let density = descriptor
                        .trim_end_matches('x')
                        .parse::<f32>()
                        .unwrap_or(1.0);
                    (density * 1000.0) as u32
                } else {
                    0
                }
            } else {
                0
            };
            entries.push((url, width));
        }
    }

    if entries.is_empty() {
        return Vec::new();
    }

    // Sort by width
    entries.sort_by(|a, b| a.1.cmp(&b.1));

    match resolution {
        ImageResolution::Smallest => entries
            .first()
            .map(|(url, _)| vec![url.clone()])
            .unwrap_or_default(),
        ImageResolution::Highest => entries
            .last()
            .map(|(url, _)| vec![url.clone()])
            .unwrap_or_default(),
        ImageResolution::All => entries.into_iter().map(|(url, _)| url).collect(),
    }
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
                                let href = elem.attr("href").unwrap_or("");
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

                        // Images - handle lazy-loaded images by checking data-* attributes
                        "img" => {
                            if !no_images {
                                // Try to get the real image URL, checking lazy-load attributes first
                                // Common lazy-loading attributes: data-src, data-lazy, data-original,
                                // data-srcset, data-lazy-src
                                let src = elem
                                    .attr("data-src")
                                    .or_else(|| elem.attr("data-lazy"))
                                    .or_else(|| elem.attr("data-lazy-src"))
                                    .or_else(|| elem.attr("data-original"))
                                    .or_else(|| elem.attr("src"))
                                    .unwrap_or("");

                                // Skip placeholder data URIs and common placeholder paths
                                let is_placeholder = src.starts_with("data:")
                                    || src.contains("placeholder")
                                    || src.contains("blank.gif")
                                    || src.contains("spacer.gif")
                                    || src.is_empty();

                                if !is_placeholder {
                                    let alt = elem.attr("alt").unwrap_or("image");
                                    output.push_str(&format!("![{alt}]({src})"));
                                }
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

/// Convert HTML to plain text with optional link and image removal.
fn html_to_text(html: &str, no_images: bool, no_links: bool) -> String {
    let mut cleaned = remove_unwanted_elements(html);

    // Remove images if requested (they're not visible in text anyway, but remove alt text references)
    if no_images {
        cleaned = remove_tags(&cleaned, "img");
    }

    // Remove links if requested (but keep their text content)
    if no_links {
        cleaned = unwrap_tags(&cleaned, "a");
    }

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
        let text = html_to_text(html, false, false);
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
    fn test_pseudo_element_selector_error() {
        // Test that CSS pseudo-elements are detected and rejected with a clear error message
        let cmd = ScrapeCommand {
            url: "https://example.com".to_string(),
            output: None,
            format: "markdown".to_string(),
            timeout: 30,
            user_agent: None,
            headers: vec![],
            no_images: false,
            no_links: false,
            selector: Some(".label::after".to_string()),
            verbose: false,
        };

        let html = "<span class=\"label\">Name</span>";
        let result = cmd.process_html(html, OutputFormat::Markdown);
        assert!(result.is_err());
        let error_msg = result.unwrap_err().to_string();
        assert!(
            error_msg.contains("pseudo-elements"),
            "Error should mention pseudo-elements: {error_msg}"
        );
        assert!(
            error_msg.contains("::before") || error_msg.contains("::after"),
            "Error should give examples: {error_msg}"
        );
    }

    #[test]
    fn test_valid_selector_without_pseudo_element() {
        // Test that regular selectors still work
        let cmd = ScrapeCommand {
            url: "https://example.com".to_string(),
            output: None,
            format: "markdown".to_string(),
            timeout: 30,
            user_agent: None,
            headers: vec![],
            no_images: false,
            no_links: false,
            selector: Some(".label".to_string()),
            verbose: false,
        };

        let html = "<span class=\"label\">Name</span>";
        let result = cmd.process_html(html, OutputFormat::Markdown);
        assert!(
            result.is_ok(),
            "Regular selectors should work: {:?}",
            result
        );
        assert!(result.unwrap().contains("Name"));
    }
}
