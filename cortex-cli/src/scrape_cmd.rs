//! Web scraping command for Cortex CLI.
//!
//! Scrapes web content and converts it to clean markdown for AI consumption.

use anyhow::{Context, Result, bail};
use clap::Parser;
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

    /// Request timeout in seconds.
    #[arg(short, long, default_value = "30")]
    pub timeout: u64,

    /// Custom user agent string.
    ///
    /// Common examples:
    /// - Chrome (default): 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/120.0.0.0'
    /// - Googlebot: 'Googlebot/2.1 (+http://www.google.com/bot.html)'
    /// - curl: 'curl/8.0.0'
    #[arg(long, value_name = "USER_AGENT")]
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

    /// CSS selector to extract specific content.
    ///
    /// Examples:
    ///   - 'div.main' - Select divs with class "main"
    ///   - '#content' - Select element with id "content"
    ///   - 'article p' - Select all paragraphs inside articles
    ///   - 'h1, h2, h3' - Select all h1, h2, and h3 headings
    ///   - '.post-content' - Select elements with class "post-content"
    #[arg(long, value_name = "SELECTOR")]
    pub selector: Option<String>,

    /// Show verbose output (includes fetching info).
    #[arg(short, long)]
    pub verbose: bool,
}

impl ScrapeCommand {
    /// Run the scrape command.
    pub async fn run(self) -> Result<()> {
        // Parse output format
        let format: OutputFormat = self.format.parse()?;

        // Build HTTP client
        let mut client_builder = Client::builder()
            .timeout(Duration::from_secs(self.timeout))
            .redirect(reqwest::redirect::Policy::limited(10));

        // Set user agent
        let user_agent = self.user_agent.clone().unwrap_or_else(|| {
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36".to_string()
        });
        client_builder = client_builder.user_agent(&user_agent);

        let client = client_builder
            .build()
            .context("Failed to build HTTP client")?;

        // Build request
        let mut request = client.get(&self.url);

        // Add custom headers
        let parsed_headers = parse_headers(&self.headers)?;
        for (name, value) in &parsed_headers {
            request = request.header(name.as_str(), value.as_str());
        }

        if self.verbose {
            eprintln!("Fetching: {}", self.url);
        }

        // Fetch the page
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

        if self.verbose {
            eprintln!("Content-Type: {content_type}");
        }

        let html = response
            .text()
            .await
            .context("Failed to read response body")?;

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
            let selector = Selector::parse(selector_str).map_err(|_| {
                anyhow::anyhow!("Invalid CSS selector syntax in \"{selector_str}\"")
            })?;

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
        if let Ok(selector) = Selector::parse(selector_str)
            && let Some(element) = document.select(&selector).next()
        {
            return element.html();
        }
    }

    // Fallback: get body and clean it
    if let Ok(body_selector) = Selector::parse("body")
        && let Some(body) = document.select(&body_selector).next()
    {
        return body.html();
    }

    // Last resort: return the whole document
    document.html()
}

/// Convert HTML to clean markdown.
fn html_to_markdown(html: &str, no_images: bool, no_links: bool) -> String {
    let _document = Html::parse_fragment(html);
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
                    // Skip hidden elements
                    if is_element_hidden(elem) {
                        continue;
                    }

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
                            output.push('\n');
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
                    // Skip hidden elements
                    if is_element_hidden(elem) {
                        continue;
                    }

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
        let _result = String::new();
        for node in document.root_element().descendants() {
            if let Some(element) = node.value().as_element()
                && element.name.local.as_ref() != "img"
            {
                // Keep non-img elements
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

/// Check if an HTML element is hidden via various visibility attributes.
/// Returns true if the element should be skipped during content extraction.
fn is_element_hidden(elem: &scraper::node::Element) -> bool {
    // Check for hidden attribute
    if elem.attr("hidden").is_some() {
        return true;
    }

    // Check for aria-hidden="true"
    if elem.attr("aria-hidden") == Some("true") {
        return true;
    }

    // Check for style attribute containing visibility-hiding properties
    if let Some(style) = elem.attr("style") {
        let style_lower = style.to_lowercase();
        // Check for display:none (with or without spaces)
        if style_lower.contains("display:none") || style_lower.contains("display: none") {
            return true;
        }
        // Check for visibility:hidden (with or without spaces)
        if style_lower.contains("visibility:hidden") || style_lower.contains("visibility: hidden") {
            return true;
        }
    }

    false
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

    #[test]
    fn test_hidden_elements_excluded_from_markdown() {
        // Test hidden attribute
        let html = r#"<p>Visible</p><p hidden>Hidden by attribute</p>"#;
        let md = html_to_markdown(html, false, false);
        assert!(md.contains("Visible"));
        assert!(!md.contains("Hidden by attribute"));

        // Test style="display:none"
        let html = r#"<p>Visible</p><p style="display:none">Hidden by display none</p>"#;
        let md = html_to_markdown(html, false, false);
        assert!(md.contains("Visible"));
        assert!(!md.contains("Hidden by display none"));

        // Test style="display: none" (with space)
        let html =
            r#"<p>Visible</p><p style="display: none">Hidden by display none with space</p>"#;
        let md = html_to_markdown(html, false, false);
        assert!(md.contains("Visible"));
        assert!(!md.contains("Hidden by display none with space"));

        // Test style="visibility:hidden"
        let html = r#"<p>Visible</p><p style="visibility:hidden">Hidden by visibility</p>"#;
        let md = html_to_markdown(html, false, false);
        assert!(md.contains("Visible"));
        assert!(!md.contains("Hidden by visibility"));

        // Test aria-hidden="true"
        let html = r#"<p>Visible</p><p aria-hidden="true">Hidden by aria</p>"#;
        let md = html_to_markdown(html, false, false);
        assert!(md.contains("Visible"));
        assert!(!md.contains("Hidden by aria"));
    }

    #[test]
    fn test_hidden_elements_excluded_from_text() {
        // Test hidden attribute
        let html = r#"<p>Visible</p><p hidden>Hidden by attribute</p>"#;
        let text = html_to_text(html);
        assert!(text.contains("Visible"));
        assert!(!text.contains("Hidden by attribute"));

        // Test style="display:none"
        let html = r#"<p>Visible</p><p style="display:none">Hidden by display none</p>"#;
        let text = html_to_text(html);
        assert!(text.contains("Visible"));
        assert!(!text.contains("Hidden by display none"));

        // Test aria-hidden="true"
        let html = r#"<p>Visible</p><p aria-hidden="true">Hidden by aria</p>"#;
        let text = html_to_text(html);
        assert!(text.contains("Visible"));
        assert!(!text.contains("Hidden by aria"));
    }
}
