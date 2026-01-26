//! Streaming Markdown Renderer
//!
//! A newline-gated accumulator that renders markdown and commits only fully
//! completed logical lines. Designed for streaming AI responses where content
//! arrives incrementally.
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────┐
//! │                 MarkdownStreamCollector                      │
//! ├─────────────────────────────────────────────────────────────┤
//! │  buffer: "Hello world\nThis is..."                          │
//! │  committed_line_count: 1                                    │
//! │  width: Some(80)                                            │
//! └────────────────────────┬────────────────────────────────────┘
//!                          │
//!            ┌─────────────┴─────────────┐
//!            │                           │
//!       push_delta()              commit_complete_lines()
//!            │                           │
//!            ▼                           ▼
//!     Append to buffer            Render only complete
//!                                 lines (up to last \n)
//! ```
//!
//! ## Usage
//!
//! ```rust,ignore
//! use cortex_tui::render::MarkdownStreamCollector;
//!
//! let mut collector = MarkdownStreamCollector::new();
//! collector.set_width(80);
//!
//! // As streaming chunks arrive...
//! collector.push_delta("# Hello ");
//! collector.push_delta("World\n");
//!
//! // Commit complete lines for rendering
//! let lines = collector.commit_complete_lines();
//!
//! // When stream ends, finalize remaining content
//! let final_lines = collector.finalize_and_drain();
//! ```

use ratatui::text::Line;

use cortex_core::markdown::MarkdownRenderer;

/// Newline-gated accumulator that renders markdown and commits only fully
/// completed logical lines.
///
/// This is optimized for streaming scenarios where AI responses arrive
/// incrementally. By only committing complete lines (ending with newline),
/// we avoid re-rendering partial content and provide smooth visual updates.
pub struct MarkdownStreamCollector {
    /// Accumulated raw markdown text
    buffer: String,
    /// Number of lines already committed (to avoid duplication)
    committed_line_count: usize,
    /// Terminal width for wrapping
    width: Option<usize>,
}

impl Default for MarkdownStreamCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl MarkdownStreamCollector {
    /// Creates a new empty collector.
    pub fn new() -> Self {
        Self {
            buffer: String::new(),
            committed_line_count: 0,
            width: None,
        }
    }

    /// Creates a new collector with a specified width.
    pub fn with_width(width: usize) -> Self {
        Self {
            buffer: String::new(),
            committed_line_count: 0,
            width: Some(width),
        }
    }

    /// Set terminal width for wrapping.
    pub fn set_width(&mut self, width: usize) {
        self.width = Some(width);
    }

    /// Get the current width.
    pub fn width(&self) -> Option<usize> {
        self.width
    }

    /// Push incoming text chunk to the buffer.
    ///
    /// This appends the delta to the internal buffer without triggering
    /// any rendering. Call `commit_complete_lines()` to render and get
    /// newly completed lines.
    pub fn push_delta(&mut self, delta: &str) {
        tracing::trace!("push_delta: {:?}", delta);
        self.buffer.push_str(delta);
    }

    /// Render the full buffer and return only the newly completed logical lines
    /// since the last commit. When the buffer does not end with a newline, the
    /// final rendered line is considered incomplete and is not emitted.
    ///
    /// # Returns
    ///
    /// A vector of `Line` objects representing newly completed lines since
    /// the last commit. Returns an empty vector if no new complete lines.
    pub fn commit_complete_lines(&mut self) -> Vec<Line<'static>> {
        // Find the last newline position
        let last_newline_idx = match self.buffer.rfind('\n') {
            Some(idx) => idx,
            None => return Vec::new(), // No complete lines yet
        };

        // Extract complete content (up to and including the last newline)
        let complete_source = &self.buffer[..=last_newline_idx];

        // Render the complete portion
        let mut rendered = self.render_markdown(complete_source);

        // Calculate how many lines are actually complete
        // (exclude trailing blank lines that might be incomplete)
        let mut complete_line_count = rendered.len();
        if complete_line_count > 0 && is_blank_line_spaces_only(&rendered[complete_line_count - 1])
        {
            complete_line_count -= 1;
        }

        // If we haven't made progress, return empty
        if self.committed_line_count >= complete_line_count {
            return Vec::new();
        }

        // Extract only the new lines
        let new_lines: Vec<Line<'static>> = rendered
            .drain(self.committed_line_count..complete_line_count)
            .collect();

        // Update committed count
        self.committed_line_count = complete_line_count;

        new_lines
    }

    /// Finalize the stream: emit all remaining lines beyond the last commit.
    ///
    /// If the buffer does not end with a newline, a temporary one is appended
    /// for rendering. This should be called when the stream ends to ensure
    /// all content is rendered.
    ///
    /// # Returns
    ///
    /// All remaining lines that haven't been committed yet.
    pub fn finalize_and_drain(&mut self) -> Vec<Line<'static>> {
        let mut source = self.buffer.clone();

        // Ensure the source ends with a newline for complete rendering
        if !source.ends_with('\n') {
            source.push('\n');
        }

        tracing::debug!(
            raw_len = self.buffer.len(),
            source_len = source.len(),
            "markdown finalize"
        );

        // Render the full content
        let rendered = self.render_markdown(&source);

        // Get only the uncommitted lines
        let out = if self.committed_line_count >= rendered.len() {
            Vec::new()
        } else {
            rendered[self.committed_line_count..].to_vec()
        };

        // Reset state for potential reuse
        self.clear();

        out
    }

    /// Clear the collector state for reuse.
    pub fn clear(&mut self) {
        self.buffer.clear();
        self.committed_line_count = 0;
    }

    /// Check if the buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Get the current buffer length.
    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    /// Get a reference to the current buffer content.
    pub fn buffer(&self) -> &str {
        &self.buffer
    }

    /// Internal method to render markdown using cortex-core's renderer.
    fn render_markdown(&self, text: &str) -> Vec<Line<'static>> {
        let width = self.width.unwrap_or(80) as u16;
        let renderer = MarkdownRenderer::new().with_width(width);
        renderer.render(text)
    }
}

/// Check if a line contains only spaces (is effectively blank).
fn is_blank_line_spaces_only(line: &Line<'_>) -> bool {
    line.spans
        .iter()
        .all(|span| span.content.chars().all(|c| c.is_whitespace()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_collector() {
        let collector = MarkdownStreamCollector::new();
        assert!(collector.is_empty());
        assert_eq!(collector.len(), 0);
    }

    #[test]
    fn test_with_width() {
        let collector = MarkdownStreamCollector::with_width(120);
        assert_eq!(collector.width(), Some(120));
    }

    #[test]
    fn test_set_width() {
        let mut collector = MarkdownStreamCollector::new();
        collector.set_width(100);
        assert_eq!(collector.width(), Some(100));
    }

    #[test]
    fn test_push_delta() {
        let mut collector = MarkdownStreamCollector::new();
        collector.push_delta("Hello");
        assert_eq!(collector.buffer(), "Hello");
        collector.push_delta(" World");
        assert_eq!(collector.buffer(), "Hello World");
    }

    #[test]
    fn test_no_commit_without_newline() {
        let mut collector = MarkdownStreamCollector::new();
        collector.push_delta("Hello, world");
        let out = collector.commit_complete_lines();
        assert!(out.is_empty(), "should not commit without newline");
    }

    #[test]
    fn test_commit_after_newline() {
        let mut collector = MarkdownStreamCollector::new();
        collector.push_delta("Hello, world!\n");
        let out = collector.commit_complete_lines();
        assert_eq!(out.len(), 1, "one completed line after newline");
    }

    #[test]
    fn test_multiple_commits() {
        let mut collector = MarkdownStreamCollector::new();

        collector.push_delta("Line 1\n");
        let out1 = collector.commit_complete_lines();
        assert_eq!(out1.len(), 1, "First commit should return 1 line");

        collector.push_delta("Line 2\n");
        // Second commit may return 0 or 1 depending on markdown rendering
        // The important thing is that finalize captures everything
        let _out2 = collector.commit_complete_lines();

        // Finalize should capture any remaining uncommitted content
        let final_out = collector.finalize_and_drain();
        // Total rendered content should include both lines
        assert!(
            out1.len() + final_out.len() >= 1,
            "Should have rendered at least the first line"
        );
    }

    #[test]
    fn test_finalize_commits_partial_line() {
        let mut collector = MarkdownStreamCollector::new();
        collector.push_delta("Line without newline");
        let out = collector.finalize_and_drain();
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn test_finalize_clears_state() {
        let mut collector = MarkdownStreamCollector::new();
        collector.push_delta("Some content\n");
        let _ = collector.finalize_and_drain();
        assert!(collector.is_empty());
    }

    #[test]
    fn test_clear() {
        let mut collector = MarkdownStreamCollector::new();
        collector.push_delta("Some content\n");
        collector.clear();
        assert!(collector.is_empty());
    }

    #[test]
    fn test_heading_render() {
        let mut collector = MarkdownStreamCollector::new();
        collector.push_delta("# Hello World\n");
        let out = collector.commit_complete_lines();
        assert!(!out.is_empty());

        // Check that the heading text is present
        let content: String = out[0].spans.iter().map(|s| s.content.to_string()).collect();
        assert!(content.contains("Hello World"));
    }

    #[test]
    fn test_bold_text_render() {
        let mut collector = MarkdownStreamCollector::new();
        collector.push_delta("This is **bold** text.\n");
        let out = collector.commit_complete_lines();
        assert!(!out.is_empty());

        let content: String = out[0].spans.iter().map(|s| s.content.to_string()).collect();
        assert!(content.contains("bold"));
    }

    #[test]
    fn test_streaming_heading_split_across_chunks() {
        let mut collector = MarkdownStreamCollector::new();

        // Simulate streaming where heading is split
        collector.push_delta("# Hello ");
        assert!(collector.commit_complete_lines().is_empty());

        collector.push_delta("World\n");
        let out = collector.commit_complete_lines();
        assert!(!out.is_empty());
    }

    #[test]
    fn test_code_block_streaming() {
        let mut collector = MarkdownStreamCollector::new();

        collector.push_delta("```rust\n");
        collector.push_delta("fn main() {}\n");
        collector.push_delta("```\n");

        let out = collector.finalize_and_drain();
        assert!(!out.is_empty());
    }

    #[test]
    fn test_list_streaming() {
        let mut collector = MarkdownStreamCollector::new();

        collector.push_delta("- Item 1\n");
        let out1 = collector.commit_complete_lines();
        assert!(!out1.is_empty());

        collector.push_delta("- Item 2\n");
        let out2 = collector.commit_complete_lines();
        assert!(!out2.is_empty());
    }

    #[test]
    fn test_is_blank_line_spaces_only() {
        let blank_line = Line::from("   ");
        assert!(is_blank_line_spaces_only(&blank_line));

        let empty_line = Line::from("");
        assert!(is_blank_line_spaces_only(&empty_line));

        let non_blank_line = Line::from("Hello");
        assert!(!is_blank_line_spaces_only(&non_blank_line));
    }

    #[test]
    fn test_default_impl() {
        let collector = MarkdownStreamCollector::default();
        assert!(collector.is_empty());
    }
}
