//! Markdown Renderer - Main entry point for markdown rendering.
//!
//! This module provides the main `MarkdownRenderer` and `IncrementalMarkdownRenderer`
//! for converting markdown text to styled ratatui `Line`s.
//!
//! # Architecture
//!
//! The renderer uses pulldown-cmark for parsing and delegates to specialized
//! renderers for different block types:
//! - `CodeBlockRenderer` for fenced code blocks with syntax highlighting
//! - `TableBuilder` for tables with ASCII borders
//! - `ListContext` for ordered, unordered, and task lists
//!
//! # Example
//!
//! ```rust,ignore
//! use cortex_engine::markdown::{MarkdownRenderer, IncrementalMarkdownRenderer};
//!
//! // One-shot rendering
//! let renderer = MarkdownRenderer::new().with_width(80);
//! let lines = renderer.render("# Hello **World**");
//!
//! // Streaming/incremental rendering
//! let mut incremental = IncrementalMarkdownRenderer::new(renderer);
//! incremental.append("Some ");
//! incremental.append("content...");
//! let lines = incremental.get_lines();
//! ```

use std::sync::Arc;

use ahash::AHasher;
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use std::hash::{Hash, Hasher};
use unicode_width::UnicodeWidthStr;

use crate::markdown::code_block::CodeBlockRenderer;
use crate::markdown::inline::{render_blockquote_prefix, render_hr};
use crate::markdown::list::ListContext;
use crate::markdown::table::{TableBuilder, render_table_simple};
use crate::markdown::theme::MarkdownTheme;

// ============================================================
// Main MarkdownRenderer
// ============================================================

/// Main markdown renderer.
///
/// Converts markdown text to styled ratatui `Line`s using pulldown-cmark
/// for parsing and specialized renderers for different block types.
#[derive(Clone)]
pub struct MarkdownRenderer {
    /// Theme for styling markdown elements.
    theme: Arc<MarkdownTheme>,
    /// Optional code block renderer with syntax highlighting.
    code_renderer: Option<Arc<CodeBlockRenderer>>,
    /// Maximum width for rendering (used for word wrapping).
    width: u16,
}

impl std::fmt::Debug for MarkdownRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MarkdownRenderer")
            .field("theme", &"<MarkdownTheme>")
            .field("code_renderer", &self.code_renderer.is_some())
            .field("width", &self.width)
            .finish()
    }
}

impl MarkdownRenderer {
    /// Creates a new markdown renderer with default theme.
    pub fn new() -> Self {
        Self {
            theme: Arc::new(MarkdownTheme::default()),
            code_renderer: None,
            width: 80,
        }
    }

    /// Creates a renderer with a custom theme.
    pub fn with_theme(theme: MarkdownTheme) -> Self {
        Self {
            theme: Arc::new(theme),
            code_renderer: None,
            width: 80,
        }
    }

    /// Sets a code block renderer for syntax highlighting.
    #[must_use]
    pub fn with_code_renderer(mut self, renderer: Arc<CodeBlockRenderer>) -> Self {
        self.code_renderer = Some(renderer);
        self
    }

    /// Sets the rendering width.
    #[must_use]
    pub fn with_width(mut self, width: u16) -> Self {
        self.width = width;
        self
    }

    /// Renders markdown to lines.
    ///
    /// This is the main entry point for rendering markdown content.
    ///
    /// # Arguments
    /// * `markdown` - The markdown source text
    ///
    /// # Returns
    /// A vector of styled `Line`s ready for display.
    pub fn render(&self, markdown: &str) -> Vec<Line<'static>> {
        let mut state = RenderState::new(self);
        let parser = Parser::new_ext(markdown, Self::options());

        for event in parser {
            state.handle_event(event);
        }

        state.finish()
    }

    /// Get pulldown-cmark options for parsing.
    fn options() -> Options {
        Options::ENABLE_TABLES
            | Options::ENABLE_STRIKETHROUGH
            | Options::ENABLE_TASKLISTS
            | Options::ENABLE_FOOTNOTES
            | Options::ENABLE_HEADING_ATTRIBUTES
    }

    /// Returns the theme.
    pub fn theme(&self) -> &MarkdownTheme {
        &self.theme
    }

    /// Returns the width.
    pub fn width(&self) -> u16 {
        self.width
    }
}

impl Default for MarkdownRenderer {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================
// RenderState - Internal state for event-driven parsing
// ============================================================

/// Simple style stack for tracking nested inline styles.
#[derive(Debug, Clone, Default)]
struct StyleStack {
    styles: Vec<Style>,
}

impl StyleStack {
    fn new() -> Self {
        Self { styles: Vec::new() }
    }

    fn push(&mut self, style: Style) {
        self.styles.push(style);
    }

    fn pop(&mut self) -> Option<Style> {
        self.styles.pop()
    }

    /// Get the current combined style from all stacked styles.
    fn current(&self) -> Style {
        self.styles
            .iter()
            .fold(Style::default(), |acc, s| acc.patch(*s))
    }
}

/// Internal state for the rendering process.
///
/// Tracks the current position in the document, accumulated spans,
/// and block-level context (lists, tables, code blocks, etc.).
struct RenderState<'a> {
    /// Reference to the renderer (for theme and code renderer).
    renderer: &'a MarkdownRenderer,
    /// Accumulated output lines.
    lines: Vec<Line<'static>>,
    /// Current line's spans (accumulated until line is flushed).
    current_spans: Vec<Span<'static>>,

    // Style tracking
    /// Stack of inline styles (bold, italic, etc.).
    style_stack: StyleStack,

    // Block tracking
    /// Stack of list contexts for nested lists.
    list_stack: Vec<ListContext>,
    /// Current blockquote nesting depth.
    blockquote_depth: usize,

    // Code block state
    /// Whether we're inside a code block.
    in_code_block: bool,
    /// Language of the current code block (if any).
    code_language: Option<String>,
    /// Buffer for code block content.
    code_buffer: String,

    // Table state
    /// Table builder for current table (if any).
    table_builder: Option<TableBuilder>,
    /// Whether we're in the table header.
    in_table_header: bool,
    /// Current cell content buffer.
    current_cell: String,

    // Paragraph state
    /// Whether we're inside a paragraph.
    in_paragraph: bool,
    /// Whether we need a blank line before the next block.
    needs_newline: bool,

    // Heading state
    /// Current heading level (if in a heading).
    current_heading_level: Option<HeadingLevel>,

    // Link state
    /// Current link URL (if in a link).
    current_link_url: Option<String>,

    // List item state
    /// Current list item content.
    current_list_item: Vec<Span<'static>>,
    /// Task marker for current item.
    current_task_marker: Option<bool>,
}

impl<'a> RenderState<'a> {
    /// Creates a new render state.
    fn new(renderer: &'a MarkdownRenderer) -> Self {
        Self {
            renderer,
            lines: Vec::new(),
            current_spans: Vec::new(),
            style_stack: StyleStack::new(),
            list_stack: Vec::new(),
            blockquote_depth: 0,
            in_code_block: false,
            code_language: None,
            code_buffer: String::new(),
            table_builder: None,
            in_table_header: false,
            current_cell: String::new(),
            in_paragraph: false,
            needs_newline: false,
            current_heading_level: None,
            current_link_url: None,
            current_list_item: Vec::new(),
            current_task_marker: None,
        }
    }

    /// Handle a markdown event.
    fn handle_event(&mut self, event: Event<'_>) {
        match event {
            // Start tags
            Event::Start(tag) => self.handle_start_tag(tag),
            // End tags
            Event::End(tag) => self.handle_end_tag(tag),
            // Content events
            Event::Text(text) => self.handle_text(&text),
            Event::Code(code) => self.handle_code(&code),
            Event::SoftBreak => self.handle_soft_break(),
            Event::HardBreak => self.handle_hard_break(),
            Event::Rule => self.handle_rule(),
            Event::TaskListMarker(checked) => self.handle_task_list_marker(checked),
            // Handle math events (treat as inline code)
            Event::InlineMath(math) => self.handle_code(&math),
            Event::DisplayMath(math) => self.handle_code(&math),
            // Ignore HTML and footnotes for now
            Event::Html(_) => {}
            Event::InlineHtml(_) => {}
            Event::FootnoteReference(_) => {}
        }
    }

    /// Handle a start tag.
    fn handle_start_tag(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => self.start_paragraph(),
            Tag::Heading { level, .. } => self.start_heading(level),
            Tag::CodeBlock(kind) => self.start_code_block(kind),
            Tag::List(start) => self.start_list(start),
            Tag::Item => self.start_item(),
            Tag::BlockQuote(_) => self.start_blockquote(),
            Tag::Emphasis => self.start_emphasis(),
            Tag::Strong => self.start_strong(),
            Tag::Strikethrough => self.start_strikethrough(),
            Tag::Link { dest_url, .. } => self.start_link(&dest_url),
            Tag::Table(_alignments) => self.start_table(),
            Tag::TableHead => self.start_table_head(),
            Tag::TableRow => self.start_table_row(),
            Tag::TableCell => self.start_table_cell(),
            Tag::Image { .. } => {} // Images not supported in TUI
            Tag::FootnoteDefinition(_) => {}
            Tag::HtmlBlock => {}
            Tag::MetadataBlock(_) => {}
            // New pulldown-cmark 0.13+ variants - ignore for now
            _ => {}
        }
    }

    /// Handle an end tag.
    fn handle_end_tag(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => self.end_paragraph(),
            TagEnd::Heading(_) => self.end_heading(),
            TagEnd::CodeBlock => self.end_code_block(),
            TagEnd::List(_) => self.end_list(),
            TagEnd::Item => self.end_item(),
            TagEnd::BlockQuote(_) => self.end_blockquote(),
            TagEnd::Emphasis => self.end_emphasis(),
            TagEnd::Strong => self.end_strong(),
            TagEnd::Strikethrough => self.end_strikethrough(),
            TagEnd::Link => self.end_link(),
            TagEnd::Table => self.end_table(),
            TagEnd::TableHead => self.end_table_head(),
            TagEnd::TableRow => self.end_table_row(),
            TagEnd::TableCell => self.end_table_cell(),
            TagEnd::Image => {}
            TagEnd::FootnoteDefinition => {}
            TagEnd::HtmlBlock => {}
            TagEnd::MetadataBlock(_) => {}
            // New pulldown-cmark 0.13+ variants - ignore for now
            _ => {}
        }
    }

    // ============================================================
    // Start tag handlers
    // ============================================================

    fn start_paragraph(&mut self) {
        self.add_blank_line_if_needed();
        self.in_paragraph = true;
    }

    fn start_heading(&mut self, level: HeadingLevel) {
        self.add_blank_line_if_needed();
        self.current_heading_level = Some(level);
    }

    fn start_code_block(&mut self, kind: CodeBlockKind<'_>) {
        self.add_blank_line_if_needed();
        self.in_code_block = true;
        self.code_buffer.clear();
        self.code_language = match kind {
            CodeBlockKind::Fenced(lang) => {
                let lang = lang.to_string();
                if lang.is_empty() { None } else { Some(lang) }
            }
            CodeBlockKind::Indented => None,
        };
    }

    fn start_list(&mut self, start: Option<u64>) {
        // Add blank line before top-level lists
        if self.list_stack.is_empty() {
            self.add_blank_line_if_needed();
        }

        let ctx = match start {
            Some(n) => ListContext::new_ordered(n),
            None => ListContext::new_unordered(),
        };
        self.list_stack.push(ctx);
    }

    fn start_item(&mut self) {
        self.current_list_item.clear();
        self.current_task_marker = None;
    }

    fn start_blockquote(&mut self) {
        if self.blockquote_depth == 0 {
            self.add_blank_line_if_needed();
        }
        self.blockquote_depth += 1;
    }

    fn start_emphasis(&mut self) {
        self.style_stack.push(self.renderer.theme.italic);
    }

    fn start_strong(&mut self) {
        self.style_stack.push(self.renderer.theme.bold);
    }

    fn start_strikethrough(&mut self) {
        self.style_stack.push(self.renderer.theme.strikethrough);
    }

    fn start_link(&mut self, url: &str) {
        self.current_link_url = Some(url.to_string());
        self.style_stack.push(self.renderer.theme.link_text);
    }

    fn start_table(&mut self) {
        self.add_blank_line_if_needed();
        self.table_builder = Some(TableBuilder::new());
    }

    fn start_table_head(&mut self) {
        if let Some(ref mut builder) = self.table_builder {
            builder.start_header();
        }
        self.in_table_header = true;
    }

    fn start_table_row(&mut self) {
        if let Some(ref mut builder) = self.table_builder {
            if !self.in_table_header {
                builder.start_row();
            }
        }
    }

    fn start_table_cell(&mut self) {
        self.current_cell.clear();
    }

    // ============================================================
    // End tag handlers
    // ============================================================

    fn end_paragraph(&mut self) {
        self.flush_line();
        self.in_paragraph = false;
        self.needs_newline = true;
    }

    fn end_heading(&mut self) {
        if let Some(level) = self.current_heading_level.take() {
            let style = self.renderer.theme.header_style(heading_level_to_u8(level));

            // Apply heading style to all spans
            let spans: Vec<Span<'static>> = self
                .current_spans
                .drain(..)
                .map(|mut s| {
                    s.style = style.patch(s.style);
                    s
                })
                .collect();

            // Add blockquote prefix if in blockquote
            let mut final_spans = self.get_blockquote_prefix();
            final_spans.extend(spans);

            self.lines.push(Line::from(final_spans));
            self.needs_newline = true;
        }
    }

    fn end_code_block(&mut self) {
        self.in_code_block = false;

        // Render the code block
        let code_lines = if let Some(ref code_renderer) = self.renderer.code_renderer {
            code_renderer.render(
                &self.code_buffer,
                self.code_language.as_deref(),
                self.renderer.width,
            )
        } else {
            // Simple rendering without syntax highlighting
            self.render_simple_code_block()
        };

        // Add blockquote prefix to each line if needed
        if self.blockquote_depth > 0 {
            for line in code_lines {
                let mut prefixed_spans = self.get_blockquote_prefix();
                prefixed_spans.extend(line.spans);
                self.lines.push(Line::from(prefixed_spans));
            }
        } else {
            self.lines.extend(code_lines);
        }

        self.code_buffer.clear();
        self.code_language = None;
        self.needs_newline = true;
    }

    fn end_list(&mut self) {
        self.list_stack.pop();
        if self.list_stack.is_empty() {
            self.needs_newline = true;
        }
    }

    fn end_item(&mut self) {
        if let Some(ctx) = self.list_stack.last_mut() {
            let theme = &self.renderer.theme;

            // Build the marker
            let (marker, marker_style) = if let Some(checked) = self.current_task_marker {
                let marker = if checked { "[x] " } else { "[ ] " };
                let style = if checked {
                    theme.task_checked
                } else {
                    theme.task_unchecked
                };
                (marker.to_string(), style)
            } else if ctx.ordered {
                let num = ctx.next_number();
                (format!("{}. ", num), theme.list_number)
            } else {
                let bullet = get_bullet(ctx.depth);
                (format!("{} ", bullet), theme.list_bullet)
            };

            // Build the line
            let mut spans = Vec::new();

            // Add blockquote prefix if in blockquote
            if self.blockquote_depth > 0 {
                spans.extend(render_blockquote_prefix(
                    self.blockquote_depth,
                    self.renderer.theme.blockquote_border,
                ));
            }

            // Add list indent
            let indent = ctx.indent();
            if !indent.is_empty() {
                spans.push(Span::raw(indent));
            }

            // Add marker
            spans.push(Span::styled(marker, marker_style));

            // Add content
            spans.extend(self.current_list_item.drain(..));

            self.lines.push(Line::from(spans));
        }
        self.current_task_marker = None;
    }

    fn end_blockquote(&mut self) {
        self.blockquote_depth = self.blockquote_depth.saturating_sub(1);
        if self.blockquote_depth == 0 {
            self.needs_newline = true;
        }
    }

    fn end_emphasis(&mut self) {
        self.style_stack.pop();
    }

    fn end_strong(&mut self) {
        self.style_stack.pop();
    }

    fn end_strikethrough(&mut self) {
        self.style_stack.pop();
    }

    fn end_link(&mut self) {
        self.style_stack.pop();

        // Optionally show URL after link text
        if let Some(url) = self.current_link_url.take() {
            // Only show URL if it's different from the link text
            let link_text: String = self.current_spans.iter().map(|s| &*s.content).collect();
            if url != link_text && !url.is_empty() {
                self.push_span(Span::styled(
                    format!(" ({})", url),
                    self.renderer.theme.link_url,
                ));
            }
        }
    }

    fn end_table(&mut self) {
        if let Some(builder) = self.table_builder.take() {
            let mut table = builder.build();
            table.calculate_column_widths(self.renderer.width);

            // Use simple ASCII table format without outer borders
            // Headers use table_header_text style for colored/bold headers
            let table_lines = render_table_simple(
                &table,
                self.renderer.theme.table_header_text,
                self.renderer.theme.table_cell_text,
                self.renderer.width,
            );

            // Add blockquote prefix if needed
            if self.blockquote_depth > 0 {
                for line in table_lines {
                    let mut prefixed_spans = self.get_blockquote_prefix();
                    prefixed_spans.extend(line.spans);
                    self.lines.push(Line::from(prefixed_spans));
                }
            } else {
                self.lines.extend(table_lines);
            }

            self.needs_newline = true;
        }
    }

    fn end_table_head(&mut self) {
        if let Some(ref mut builder) = self.table_builder {
            builder.end_header();
        }
        self.in_table_header = false;
    }

    fn end_table_row(&mut self) {
        if let Some(ref mut builder) = self.table_builder {
            if !self.in_table_header {
                builder.end_row();
            }
        }
    }

    fn end_table_cell(&mut self) {
        if let Some(ref mut builder) = self.table_builder {
            builder.add_cell(std::mem::take(&mut self.current_cell));
        }
    }

    // ============================================================
    // Content handlers
    // ============================================================

    fn handle_text(&mut self, text: &str) {
        if self.in_code_block {
            self.code_buffer.push_str(text);
            return;
        }

        if self.table_builder.is_some() {
            self.current_cell.push_str(text);
            return;
        }

        // In a list item?
        if !self.list_stack.is_empty() {
            let style = self.current_style();
            self.current_list_item
                .push(Span::styled(text.to_string(), style));
            return;
        }

        // Regular text
        let style = self.current_style();
        self.push_span(Span::styled(text.to_string(), style));
    }

    fn handle_code(&mut self, code: &str) {
        if self.table_builder.is_some() {
            self.current_cell.push_str(code);
            return;
        }

        if !self.list_stack.is_empty() {
            self.current_list_item.push(Span::styled(
                code.to_string(),
                self.renderer.theme.code_inline,
            ));
            return;
        }

        self.push_span(Span::styled(
            code.to_string(),
            self.renderer.theme.code_inline,
        ));
    }

    fn handle_soft_break(&mut self) {
        if self.in_code_block {
            self.code_buffer.push('\n');
            return;
        }

        if !self.list_stack.is_empty() {
            self.current_list_item.push(Span::raw(" "));
            return;
        }

        // Treat soft break as space
        self.push_span(Span::raw(" "));
    }

    fn handle_hard_break(&mut self) {
        if self.in_code_block {
            self.code_buffer.push('\n');
            return;
        }

        self.flush_line();
    }

    fn handle_rule(&mut self) {
        self.add_blank_line_if_needed();

        let hr_line = render_hr(self.renderer.width, self.renderer.theme.hr);

        // Add blockquote prefix if needed
        if self.blockquote_depth > 0 {
            let mut prefixed_spans = self.get_blockquote_prefix();
            prefixed_spans.extend(hr_line.spans);
            self.lines.push(Line::from(prefixed_spans));
        } else {
            self.lines.push(hr_line);
        }

        self.needs_newline = true;
    }

    fn handle_task_list_marker(&mut self, checked: bool) {
        self.current_task_marker = Some(checked);
    }

    // ============================================================
    // Helper methods
    // ============================================================

    /// Flush the current spans as a line.
    fn flush_line(&mut self) {
        if self.current_spans.is_empty() {
            return;
        }

        let mut spans = self.get_blockquote_prefix();
        spans.extend(self.current_spans.drain(..));
        self.lines.push(Line::from(spans));
    }

    /// Push a span to the current line.
    fn push_span(&mut self, span: Span<'static>) {
        self.current_spans.push(span);
    }

    /// Get the current combined style from the style stack.
    fn current_style(&self) -> Style {
        let base = if self.blockquote_depth > 0 {
            self.renderer.theme.blockquote_text
        } else {
            self.renderer.theme.text
        };
        base.patch(self.style_stack.current())
    }

    /// Add a blank line if needed for spacing.
    fn add_blank_line_if_needed(&mut self) {
        if self.needs_newline && !self.lines.is_empty() {
            // Add blockquote prefix to blank line if in blockquote
            if self.blockquote_depth > 0 {
                let prefix = self.get_blockquote_prefix();
                self.lines.push(Line::from(prefix));
            } else {
                self.lines.push(Line::default());
            }
        }
        self.needs_newline = false;
    }

    /// Get blockquote prefix spans.
    fn get_blockquote_prefix(&self) -> Vec<Span<'static>> {
        if self.blockquote_depth > 0 {
            render_blockquote_prefix(self.blockquote_depth, self.renderer.theme.blockquote_border)
        } else {
            Vec::new()
        }
    }

    /// Render a simple code block without syntax highlighting.
    fn render_simple_code_block(&self) -> Vec<Line<'static>> {
        let style = self.renderer.theme.code_block_text;
        let border_style = Style::default().fg(self.renderer.theme.code_block_border);

        let mut lines = Vec::new();

        // Top border with optional language tag
        let top_border = if let Some(ref lang) = self.code_language {
            format!(
                "{} {} {}",
                "```",
                lang,
                "─".repeat(self.renderer.width.saturating_sub(lang.width() as u16 + 5) as usize)
            )
        } else {
            format!(
                "```{}",
                "─".repeat(self.renderer.width.saturating_sub(3) as usize)
            )
        };
        lines.push(Line::from(Span::styled(top_border, border_style)));

        // Code content
        for code_line in self.code_buffer.lines() {
            lines.push(Line::from(Span::styled(code_line.to_string(), style)));
        }

        // Handle trailing newline
        if self.code_buffer.ends_with('\n') || self.code_buffer.is_empty() {
            // lines.push(Line::from(Span::styled("", style)));
        }

        // Bottom border
        lines.push(Line::from(Span::styled(
            "─".repeat(self.renderer.width as usize),
            border_style,
        )));

        lines
    }

    /// Finish rendering and return the accumulated lines.
    fn finish(mut self) -> Vec<Line<'static>> {
        // Handle unclosed code blocks gracefully (auto-close them)
        if self.in_code_block {
            // Auto-close the code block to prevent rendering issues
            self.in_code_block = false;

            // Render the code block even if unclosed
            let code_lines = if let Some(ref code_renderer) = self.renderer.code_renderer {
                code_renderer.render(
                    &self.code_buffer,
                    self.code_language.as_deref(),
                    self.renderer.width,
                )
            } else {
                self.render_simple_code_block()
            };

            // Add blockquote prefix to each line if needed
            if self.blockquote_depth > 0 {
                for line in code_lines {
                    let mut prefixed_spans = self.get_blockquote_prefix();
                    prefixed_spans.extend(line.spans);
                    self.lines.push(Line::from(prefixed_spans));
                }
            } else {
                self.lines.extend(code_lines);
            }

            self.code_buffer.clear();
            self.code_language = None;
        }

        // Close any unclosed tables
        if let Some(builder) = self.table_builder.take() {
            let mut table = builder.build();
            table.calculate_column_widths(self.renderer.width);

            // Use simple ASCII table format without outer borders
            // Headers use table_header_text style for colored/bold headers
            let table_lines = render_table_simple(
                &table,
                self.renderer.theme.table_header_text,
                self.renderer.theme.table_cell_text,
                self.renderer.width,
            );

            self.lines.extend(table_lines);
        }

        // Flush any remaining content
        self.flush_line();
        self.lines
    }
}

// ============================================================
// Helper functions
// ============================================================

/// Convert HeadingLevel to u8.
fn heading_level_to_u8(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// Bullet characters by depth level.
const BULLETS: [&str; 4] = ["•", "◦", "▪", "▸"];

/// Get bullet character for a depth level.
fn get_bullet(depth: usize) -> &'static str {
    BULLETS[depth.min(BULLETS.len() - 1)]
}

// ============================================================
// IncrementalMarkdownRenderer
// ============================================================

/// Incremental markdown renderer with intelligent caching.
///
/// This renderer caches the output and only re-renders when the source
/// content changes. Optimized for streaming scenarios where content is
/// appended frequently.
///
/// # Example
///
/// ```rust,ignore
/// use cortex_engine::markdown::{MarkdownRenderer, IncrementalMarkdownRenderer};
///
/// let renderer = MarkdownRenderer::new();
/// let mut incremental = IncrementalMarkdownRenderer::new(renderer);
///
/// // Append content incrementally
/// incremental.append("# Hello ");
/// incremental.append("World\n\n");
/// incremental.append("Some **bold** text.");
///
/// // Get rendered lines (caches result)
/// let lines = incremental.get_lines();
///
/// // Subsequent calls return cached result if source unchanged
/// let lines2 = incremental.get_lines();
/// ```
#[derive(Debug)]
pub struct IncrementalMarkdownRenderer {
    /// The underlying renderer.
    renderer: MarkdownRenderer,
    /// The source markdown content.
    source: String,
    /// Hash of the source for quick change detection.
    source_hash: u64,
    /// Cached rendered result.
    cached_result: Option<Vec<Line<'static>>>,
    /// Whether the cache is dirty (needs re-render).
    dirty: bool,
    /// Last rendered width (to detect width changes).
    last_width: u16,
}

impl IncrementalMarkdownRenderer {
    /// Creates a new incremental renderer.
    pub fn new(renderer: MarkdownRenderer) -> Self {
        let last_width = renderer.width;
        Self {
            renderer,
            source: String::new(),
            source_hash: 0,
            cached_result: None,
            dirty: true,
            last_width,
        }
    }

    /// Set width for rendering.
    ///
    /// If width changes, marks the cache as dirty.
    pub fn set_width(&mut self, width: u16) {
        if self.last_width != width {
            self.renderer.width = width;
            self.last_width = width;
            self.dirty = true;
        }
    }

    /// Set source (marks dirty if changed).
    ///
    /// Uses hash comparison for efficient change detection.
    pub fn set_source(&mut self, source: &str) {
        let new_hash = hash_string(source);
        if new_hash != self.source_hash || self.source != source {
            self.source.clear();
            self.source.push_str(source);
            self.source_hash = new_hash;
            self.dirty = true;
        }
    }

    /// Append to source (marks dirty).
    pub fn append(&mut self, content: &str) {
        self.source.push_str(content);
        self.source_hash = hash_string(&self.source);
        self.dirty = true;
    }

    /// Get rendered lines (re-renders if dirty).
    ///
    /// This method caches the result, so subsequent calls with unchanged
    /// content will return the cached lines.
    pub fn get_lines(&mut self) -> Vec<Line<'static>> {
        if self.dirty || self.cached_result.is_none() {
            let lines = self.renderer.render(&self.source);
            self.cached_result = Some(lines);
            self.dirty = false;
        }
        self.cached_result.clone().unwrap_or_default()
    }

    /// Check if needs re-render.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Force re-render on next get_lines.
    pub fn invalidate(&mut self) {
        self.dirty = true;
        self.cached_result = None;
    }

    /// Clear all content.
    pub fn clear(&mut self) {
        self.source.clear();
        self.source_hash = 0;
        self.cached_result = None;
        self.dirty = true;
    }

    /// Get current source.
    pub fn source(&self) -> &str {
        &self.source
    }
}

/// Hash a string quickly using ahash.
fn hash_string(s: &str) -> u64 {
    let mut hasher = AHasher::default();
    s.hash(&mut hasher);
    hasher.finish()
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    // ============================================================
    // MarkdownRenderer Tests
    // ============================================================

    #[test]
    fn test_markdown_renderer_new() {
        let renderer = MarkdownRenderer::new();
        assert_eq!(renderer.width(), 80);
    }

    #[test]
    fn test_markdown_renderer_with_width() {
        let renderer = MarkdownRenderer::new().with_width(100);
        assert_eq!(renderer.width(), 100);
    }

    #[test]
    fn test_markdown_renderer_with_theme() {
        let theme = MarkdownTheme::default();
        let renderer = MarkdownRenderer::with_theme(theme);
        assert!(renderer.theme().h1.fg.is_some());
    }

    #[test]
    fn test_markdown_renderer_default() {
        let renderer = MarkdownRenderer::default();
        assert_eq!(renderer.width(), 80);
    }

    // ============================================================
    // Simple Paragraph Tests
    // ============================================================

    #[test]
    fn test_simple_paragraph() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("Hello, world!");
        assert!(!lines.is_empty());
        let content: String = lines[0].spans.iter().map(|s| &*s.content).collect();
        assert!(content.contains("Hello, world!"));
    }

    #[test]
    fn test_multiple_paragraphs() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("First paragraph.\n\nSecond paragraph.");
        // Should have at least 3 lines (first, blank, second)
        assert!(lines.len() >= 2);
    }

    // ============================================================
    // Header Tests
    // ============================================================

    #[test]
    fn test_header_h1() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("# Header 1");
        assert!(!lines.is_empty());
        let content: String = lines[0].spans.iter().map(|s| &*s.content).collect();
        assert!(content.contains("Header 1"));
    }

    #[test]
    fn test_header_h2() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("## Header 2");
        assert!(!lines.is_empty());
        let content: String = lines[0].spans.iter().map(|s| &*s.content).collect();
        assert!(content.contains("Header 2"));
    }

    #[test]
    fn test_header_h3() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("### Header 3");
        assert!(!lines.is_empty());
    }

    #[test]
    fn test_header_h4() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("#### Header 4");
        assert!(!lines.is_empty());
    }

    #[test]
    fn test_header_h5() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("##### Header 5");
        assert!(!lines.is_empty());
    }

    #[test]
    fn test_header_h6() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("###### Header 6");
        assert!(!lines.is_empty());
    }

    #[test]
    fn test_all_header_levels() {
        let renderer = MarkdownRenderer::new();
        let md = "# H1\n## H2\n### H3\n#### H4\n##### H5\n###### H6";
        let lines = renderer.render(md);
        // Each header plus blank lines between
        assert!(lines.len() >= 6);
    }

    // ============================================================
    // Text Formatting Tests
    // ============================================================

    #[test]
    fn test_bold() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("This is **bold** text.");
        assert!(!lines.is_empty());
        let content: String = lines[0].spans.iter().map(|s| &*s.content).collect();
        assert!(content.contains("bold"));
    }

    #[test]
    fn test_italic() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("This is *italic* text.");
        assert!(!lines.is_empty());
        let content: String = lines[0].spans.iter().map(|s| &*s.content).collect();
        assert!(content.contains("italic"));
    }

    #[test]
    fn test_strikethrough() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("This is ~~strikethrough~~ text.");
        assert!(!lines.is_empty());
        let content: String = lines[0].spans.iter().map(|s| &*s.content).collect();
        assert!(content.contains("strikethrough"));
    }

    #[test]
    fn test_bold_italic() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("This is ***bold italic*** text.");
        assert!(!lines.is_empty());
        let content: String = lines[0].spans.iter().map(|s| &*s.content).collect();
        assert!(content.contains("bold italic"));
    }

    // ============================================================
    // Inline Code Tests
    // ============================================================

    #[test]
    fn test_inline_code() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("This is `inline code` in text.");
        assert!(!lines.is_empty());
        let content: String = lines[0].spans.iter().map(|s| &*s.content).collect();
        assert!(content.contains("inline code"));
    }

    #[test]
    fn test_multiple_inline_code() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("Use `foo` and `bar` functions.");
        assert!(!lines.is_empty());
        let content: String = lines[0].spans.iter().map(|s| &*s.content).collect();
        assert!(content.contains("foo"));
        assert!(content.contains("bar"));
    }

    // ============================================================
    // Code Block Tests
    // ============================================================

    #[test]
    fn test_code_block_without_language() {
        let renderer = MarkdownRenderer::new();
        let md = "```\nfn main() {}\n```";
        let lines = renderer.render(md);
        assert!(!lines.is_empty());
    }

    #[test]
    fn test_code_block_with_language() {
        let renderer = MarkdownRenderer::new();
        let md = "```rust\nfn main() {\n    println!(\"Hello\");\n}\n```";
        let lines = renderer.render(md);
        assert!(!lines.is_empty());
    }

    #[test]
    fn test_code_block_multiple_languages() {
        let renderer = MarkdownRenderer::new();

        let rust_md = "```rust\nlet x = 1;\n```";
        let rust_lines = renderer.render(rust_md);
        assert!(!rust_lines.is_empty());

        let python_md = "```python\nx = 1\n```";
        let python_lines = renderer.render(python_md);
        assert!(!python_lines.is_empty());

        let js_md = "```javascript\nconst x = 1;\n```";
        let js_lines = renderer.render(js_md);
        assert!(!js_lines.is_empty());
    }

    // ============================================================
    // List Tests
    // ============================================================

    #[test]
    fn test_unordered_list() {
        let renderer = MarkdownRenderer::new();
        let md = "- Item 1\n- Item 2\n- Item 3";
        let lines = renderer.render(md);
        assert!(lines.len() >= 3);

        let content: String = lines
            .iter()
            .flat_map(|l| l.spans.iter().map(|s| s.content.to_string()))
            .collect();
        assert!(content.contains("Item 1"));
        assert!(content.contains("Item 2"));
        assert!(content.contains("Item 3"));
    }

    #[test]
    fn test_ordered_list() {
        let renderer = MarkdownRenderer::new();
        let md = "1. First\n2. Second\n3. Third";
        let lines = renderer.render(md);
        assert!(lines.len() >= 3);

        let content: String = lines
            .iter()
            .flat_map(|l| l.spans.iter().map(|s| s.content.to_string()))
            .collect();
        assert!(content.contains("First"));
        assert!(content.contains("Second"));
        assert!(content.contains("Third"));
    }

    #[test]
    fn test_nested_list() {
        let renderer = MarkdownRenderer::new();
        let md = "- Parent\n  - Child 1\n  - Child 2";
        let lines = renderer.render(md);
        assert!(lines.len() >= 3);
    }

    #[test]
    fn test_deeply_nested_list() {
        let renderer = MarkdownRenderer::new();
        let md = "- Level 1\n  - Level 2\n    - Level 3\n      - Level 4";
        let lines = renderer.render(md);
        assert!(lines.len() >= 4);
    }

    // ============================================================
    // Task List Tests
    // ============================================================

    #[test]
    fn test_task_list() {
        let renderer = MarkdownRenderer::new();
        let md = "- [x] Completed task\n- [ ] Pending task";
        let lines = renderer.render(md);
        assert!(lines.len() >= 2);

        let content: String = lines
            .iter()
            .flat_map(|l| l.spans.iter().map(|s| s.content.to_string()))
            .collect();
        assert!(content.contains("[x]") || content.contains("Completed"));
        assert!(content.contains("[ ]") || content.contains("Pending"));
    }

    #[test]
    fn test_mixed_task_list() {
        let renderer = MarkdownRenderer::new();
        let md = "- [x] Done\n- Regular item\n- [ ] Todo";
        let lines = renderer.render(md);
        assert!(lines.len() >= 3);
    }

    // ============================================================
    // Table Tests
    // ============================================================

    #[test]
    fn test_simple_table() {
        let renderer = MarkdownRenderer::new();
        let md = "| A | B |\n|---|---|\n| 1 | 2 |";
        let lines = renderer.render(md);
        assert!(!lines.is_empty());
    }

    #[test]
    fn test_table_with_alignment() {
        let renderer = MarkdownRenderer::new();
        let md = "| Left | Center | Right |\n|:-----|:------:|------:|\n| L | C | R |";
        let lines = renderer.render(md);
        assert!(!lines.is_empty());
    }

    #[test]
    fn test_table_multiple_rows() {
        let renderer = MarkdownRenderer::new();
        let md = "| H1 | H2 |\n|---|---|\n| A | B |\n| C | D |\n| E | F |";
        let lines = renderer.render(md);
        // Table should have multiple lines
        assert!(lines.len() >= 5);
    }

    // ============================================================
    // Blockquote Tests
    // ============================================================

    #[test]
    fn test_blockquote() {
        let renderer = MarkdownRenderer::new();
        let md = "> This is a quote";
        let lines = renderer.render(md);
        assert!(!lines.is_empty());
        let content: String = lines[0].spans.iter().map(|s| &*s.content).collect();
        assert!(content.contains("This is a quote") || content.contains("│"));
    }

    #[test]
    fn test_nested_blockquote() {
        let renderer = MarkdownRenderer::new();
        let md = "> Level 1\n>> Level 2";
        let lines = renderer.render(md);
        assert!(!lines.is_empty());
    }

    #[test]
    fn test_blockquote_with_formatting() {
        let renderer = MarkdownRenderer::new();
        let md = "> This is **bold** in a quote";
        let lines = renderer.render(md);
        assert!(!lines.is_empty());
    }

    // ============================================================
    // Link Tests
    // ============================================================

    #[test]
    fn test_link() {
        let renderer = MarkdownRenderer::new();
        let md = "[Link text](https://example.com)";
        let lines = renderer.render(md);
        assert!(!lines.is_empty());
        let content: String = lines[0].spans.iter().map(|s| &*s.content).collect();
        assert!(content.contains("Link text"));
    }

    #[test]
    fn test_link_with_same_text_and_url() {
        let renderer = MarkdownRenderer::new();
        let md = "[https://example.com](https://example.com)";
        let lines = renderer.render(md);
        assert!(!lines.is_empty());
    }

    // ============================================================
    // Horizontal Rule Tests
    // ============================================================

    #[test]
    fn test_horizontal_rule() {
        let renderer = MarkdownRenderer::new();
        let md = "---";
        let lines = renderer.render(md);
        assert!(!lines.is_empty());
    }

    #[test]
    fn test_horizontal_rule_variants() {
        let renderer = MarkdownRenderer::new();

        let lines1 = renderer.render("---");
        assert!(!lines1.is_empty());

        let lines2 = renderer.render("***");
        assert!(!lines2.is_empty());

        let lines3 = renderer.render("___");
        assert!(!lines3.is_empty());
    }

    // ============================================================
    // IncrementalMarkdownRenderer Tests
    // ============================================================

    #[test]
    fn test_incremental_new() {
        let renderer = MarkdownRenderer::new();
        let incremental = IncrementalMarkdownRenderer::new(renderer);
        assert!(incremental.is_dirty());
        assert!(incremental.source().is_empty());
    }

    #[test]
    fn test_incremental_set_source() {
        let renderer = MarkdownRenderer::new();
        let mut incremental = IncrementalMarkdownRenderer::new(renderer);

        incremental.set_source("# Hello");
        assert!(incremental.is_dirty());
        assert_eq!(incremental.source(), "# Hello");

        let _ = incremental.get_lines();
        assert!(!incremental.is_dirty());

        // Setting same source shouldn't mark dirty
        incremental.set_source("# Hello");
        assert!(!incremental.is_dirty());

        // Setting different source should mark dirty
        incremental.set_source("# World");
        assert!(incremental.is_dirty());
    }

    #[test]
    fn test_incremental_append() {
        let renderer = MarkdownRenderer::new();
        let mut incremental = IncrementalMarkdownRenderer::new(renderer);

        incremental.append("Hello ");
        assert_eq!(incremental.source(), "Hello ");

        incremental.append("World");
        assert_eq!(incremental.source(), "Hello World");
    }

    #[test]
    fn test_incremental_get_lines() {
        let renderer = MarkdownRenderer::new();
        let mut incremental = IncrementalMarkdownRenderer::new(renderer);

        incremental.set_source("# Hello World");
        let lines = incremental.get_lines();
        assert!(!lines.is_empty());

        // Should not be dirty after get_lines
        assert!(!incremental.is_dirty());
    }

    #[test]
    fn test_incremental_caching() {
        let renderer = MarkdownRenderer::new();
        let mut incremental = IncrementalMarkdownRenderer::new(renderer);

        incremental.set_source("Test content");
        let lines1 = incremental.get_lines();
        let lines2 = incremental.get_lines();

        // Both calls should return same result
        assert_eq!(lines1.len(), lines2.len());
    }

    #[test]
    fn test_incremental_invalidate() {
        let renderer = MarkdownRenderer::new();
        let mut incremental = IncrementalMarkdownRenderer::new(renderer);

        incremental.set_source("Test");
        let _ = incremental.get_lines();
        assert!(!incremental.is_dirty());

        incremental.invalidate();
        assert!(incremental.is_dirty());
    }

    #[test]
    fn test_incremental_clear() {
        let renderer = MarkdownRenderer::new();
        let mut incremental = IncrementalMarkdownRenderer::new(renderer);

        incremental.set_source("Some content");
        let _ = incremental.get_lines();

        incremental.clear();
        assert!(incremental.source().is_empty());
        assert!(incremental.is_dirty());
    }

    #[test]
    fn test_incremental_set_width() {
        let renderer = MarkdownRenderer::new().with_width(80);
        let mut incremental = IncrementalMarkdownRenderer::new(renderer);

        incremental.set_source("Test");
        let _ = incremental.get_lines();
        assert!(!incremental.is_dirty());

        incremental.set_width(100);
        assert!(incremental.is_dirty());
    }

    #[test]
    fn test_incremental_width_no_change() {
        let renderer = MarkdownRenderer::new().with_width(80);
        let mut incremental = IncrementalMarkdownRenderer::new(renderer);

        incremental.set_source("Test");
        let _ = incremental.get_lines();

        // Same width shouldn't mark dirty
        incremental.set_width(80);
        assert!(!incremental.is_dirty());
    }

    // ============================================================
    // Edge Cases
    // ============================================================

    #[test]
    fn test_empty_input() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("");
        assert!(lines.is_empty());
    }

    #[test]
    fn test_whitespace_only() {
        let renderer = MarkdownRenderer::new();
        let lines = renderer.render("   \n\n   ");
        // May or may not have lines depending on how whitespace is handled
        assert!(lines.is_empty() || lines.iter().all(|l| l.spans.is_empty()));
    }

    #[test]
    fn test_unicode_content() {
        let renderer = MarkdownRenderer::new();
        let md = "# 你好世界\n\nこんにちは **太字**";
        let lines = renderer.render(md);
        assert!(!lines.is_empty());
    }

    #[test]
    fn test_emoji() {
        let renderer = MarkdownRenderer::new();
        let md = "Hello 👋 World 🌍";
        let lines = renderer.render(md);
        assert!(!lines.is_empty());
    }

    #[test]
    fn test_mixed_content() {
        let renderer = MarkdownRenderer::new();
        let md = r#"# Header

Some **bold** and *italic* text with `code`.

- List item 1
- List item 2

> A quote

```rust
fn main() {}
```

| A | B |
|---|---|
| 1 | 2 |

---

End."#;
        let lines = renderer.render(md);
        assert!(lines.len() > 10);
    }

    // ============================================================
    // Hash Function Test
    // ============================================================

    #[test]
    fn test_hash_string() {
        let h1 = hash_string("hello");
        let h2 = hash_string("hello");
        let h3 = hash_string("world");

        assert_eq!(h1, h2);
        assert_ne!(h1, h3);
    }

    // ============================================================
    // Bullet Function Test
    // ============================================================

    #[test]
    fn test_get_bullet() {
        assert_eq!(get_bullet(0), "•");
        assert_eq!(get_bullet(1), "◦");
        assert_eq!(get_bullet(2), "▪");
        assert_eq!(get_bullet(3), "▸");
        assert_eq!(get_bullet(100), "▸"); // Should cap at last
    }

    // ============================================================
    // HeadingLevel Conversion Test
    // ============================================================

    #[test]
    fn test_heading_level_to_u8() {
        assert_eq!(heading_level_to_u8(HeadingLevel::H1), 1);
        assert_eq!(heading_level_to_u8(HeadingLevel::H2), 2);
        assert_eq!(heading_level_to_u8(HeadingLevel::H3), 3);
        assert_eq!(heading_level_to_u8(HeadingLevel::H4), 4);
        assert_eq!(heading_level_to_u8(HeadingLevel::H5), 5);
        assert_eq!(heading_level_to_u8(HeadingLevel::H6), 6);
    }
}
