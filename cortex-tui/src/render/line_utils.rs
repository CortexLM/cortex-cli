//! Line utilities for text manipulation in the TUI.
//!
//! Provides helper functions for working with ratatui `Line` objects.

use ratatui::text::Line;

/// Check if a line contains only whitespace characters.
///
/// A line is considered blank if all of its spans contain only whitespace
/// characters (spaces, tabs, etc.), or if it has no spans at all.
///
/// # Arguments
///
/// * `line` - The line to check
///
/// # Returns
///
/// `true` if the line is blank (contains only whitespace), `false` otherwise.
///
/// # Example
///
/// ```rust,ignore
/// use ratatui::text::Line;
/// use cortex_tui::render::is_blank_line_spaces_only;
///
/// let blank = Line::from("   ");
/// assert!(is_blank_line_spaces_only(&blank));
///
/// let content = Line::from("Hello");
/// assert!(!is_blank_line_spaces_only(&content));
/// ```
pub fn is_blank_line_spaces_only(line: &Line<'_>) -> bool {
    line.spans
        .iter()
        .all(|span| span.content.chars().all(|c| c.is_whitespace()))
}

/// Get the plain text content of a line by concatenating all spans.
///
/// # Arguments
///
/// * `line` - The line to extract text from
///
/// # Returns
///
/// A `String` containing all the text content from the line's spans.
pub fn line_to_plain_string(line: &Line<'_>) -> String {
    line.spans.iter().map(|s| s.content.as_ref()).collect()
}

/// Check if a line is empty (no spans or all spans are empty).
///
/// # Arguments
///
/// * `line` - The line to check
///
/// # Returns
///
/// `true` if the line has no content, `false` otherwise.
pub fn is_line_empty(line: &Line<'_>) -> bool {
    line.spans.is_empty() || line.spans.iter().all(|span| span.content.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::text::Span;

    #[test]
    fn test_is_blank_line_spaces_only() {
        // Empty line
        let empty = Line::from("");
        assert!(is_blank_line_spaces_only(&empty));

        // Spaces only
        let spaces = Line::from("   ");
        assert!(is_blank_line_spaces_only(&spaces));

        // Tabs only
        let tabs = Line::from("\t\t");
        assert!(is_blank_line_spaces_only(&tabs));

        // Mixed whitespace
        let mixed = Line::from("  \t  \t  ");
        assert!(is_blank_line_spaces_only(&mixed));

        // Has content
        let content = Line::from("Hello");
        assert!(!is_blank_line_spaces_only(&content));

        // Content with spaces
        let content_spaces = Line::from("  Hello  ");
        assert!(!is_blank_line_spaces_only(&content_spaces));
    }

    #[test]
    fn test_is_blank_line_multiple_spans() {
        // Multiple blank spans
        let blank_spans = Line::from(vec![Span::raw("  "), Span::raw("\t"), Span::raw("  ")]);
        assert!(is_blank_line_spaces_only(&blank_spans));

        // One span with content
        let has_content =
            Line::from(vec![Span::raw("  "), Span::raw("Hello"), Span::raw("  ")]);
        assert!(!is_blank_line_spaces_only(&has_content));
    }

    #[test]
    fn test_line_to_plain_string() {
        let line = Line::from("Hello World");
        assert_eq!(line_to_plain_string(&line), "Hello World");

        let multi_span = Line::from(vec![Span::raw("Hello"), Span::raw(" "), Span::raw("World")]);
        assert_eq!(line_to_plain_string(&multi_span), "Hello World");

        let empty = Line::from("");
        assert_eq!(line_to_plain_string(&empty), "");
    }

    #[test]
    fn test_is_line_empty() {
        let empty = Line::from("");
        assert!(is_line_empty(&empty));

        let no_spans = Line::default();
        assert!(is_line_empty(&no_spans));

        let has_content = Line::from("Hello");
        assert!(!is_line_empty(&has_content));

        // Even spaces make it non-empty for this function
        let spaces = Line::from("   ");
        assert!(!is_line_empty(&spaces));
    }
}
