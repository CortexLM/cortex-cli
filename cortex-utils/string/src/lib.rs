//! String utilities for Cortex.

use unicode_width::UnicodeWidthStr;

/// Simple truncation with ellipsis (byte-based).
///
/// Truncates the string to `max_len` bytes, adding "..." if truncated.
/// For unicode-aware truncation, use `truncate_to_width`.
pub fn truncate_with_ellipsis(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else if max_len <= 3 {
        s.chars().take(max_len).collect()
    } else {
        format!("{}...", s.chars().take(max_len - 3).collect::<String>())
    }
}

/// Truncate at word boundary.
///
/// Truncates the string at the last space before `max_len`, adding "...".
pub fn truncate_words(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        return s.to_string();
    }
    let truncated: String = s.chars().take(max_len.saturating_sub(3)).collect();
    if let Some(last_space) = truncated.rfind(' ') {
        format!("{}...", &truncated[..last_space])
    } else {
        format!("{}...", truncated)
    }
}

/// Truncate a string to a maximum display width.
pub fn truncate_to_width(s: &str, max_width: usize) -> String {
    if s.width() <= max_width {
        return s.to_string();
    }

    let mut result = String::new();
    let mut width = 0;

    for c in s.chars() {
        let char_width = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if width + char_width + 1 > max_width {
            result.push('…');
            break;
        }
        result.push(c);
        width += char_width;
    }

    result
}

/// Count the display width of a string.
pub fn display_width(s: &str) -> usize {
    s.width()
}
