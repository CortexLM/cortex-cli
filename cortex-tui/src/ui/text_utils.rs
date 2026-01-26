//! Text utilities for adaptive TUI rendering.
//!
//! Provides functions for truncating text and adapting hints
//! to fit within available terminal width. This module helps
//! ensure the TUI remains usable even on narrow terminal windows.

use unicode_width::UnicodeWidthStr;

// Re-export truncate_with_ellipsis from centralized location
pub use cortex_utils_string::truncate_with_ellipsis;

/// Minimum terminal width we support gracefully.
///
/// Below this width, the TUI may not render all elements properly,
/// but we still attempt to show something useful.
pub const MIN_TERMINAL_WIDTH: u16 = 40;

/// Abbreviated versions of common hint descriptions.
///
/// Maps full description to a shorter version for use when
/// terminal width is limited.
fn abbreviate_hint(description: &str) -> &str {
    match description {
        "navigate" => "nav",
        "select" => "sel",
        "cancel" => "esc",
        "close" => "cls",
        "confirm" => "ok",
        "interrupt" => "int",
        "force quit" => "quit",
        "approve" => "y",
        "reject" => "n",
        "filter" => "/",
        _ => description,
    }
}

/// Represents a key hint that can be displayed in abbreviated form.
///
/// Key hints are displayed at the bottom of TUI elements to show
/// available keyboard shortcuts. This struct allows hints to be
/// rendered at different verbosity levels based on available space.
#[derive(Debug, Clone)]
pub struct AdaptiveHint {
    /// The key or key combination (e.g., "Enter", "Ctrl+C")
    pub key: &'static str,
    /// Full description of the action (e.g., "select", "cancel")
    pub description: &'static str,
    /// Priority (lower = more important, shown first when space is limited)
    pub priority: u8,
}

impl AdaptiveHint {
    /// Create a new adaptive hint with default priority.
    ///
    /// # Arguments
    ///
    /// * `key` - The key or key combination
    /// * `description` - Full description of the action
    pub fn new(key: &'static str, description: &'static str) -> Self {
        Self {
            key,
            description,
            priority: 5,
        }
    }

    /// Set the priority for this hint.
    ///
    /// Lower priority values are more important and will be shown
    /// first when space is limited.
    ///
    /// # Arguments
    ///
    /// * `priority` - Priority value (0-255, lower = more important)
    pub fn with_priority(mut self, priority: u8) -> Self {
        self.priority = priority;
        self
    }

    /// Calculate width when fully displayed: "Key description".
    ///
    /// Returns the number of terminal columns needed to display
    /// this hint in full form with a space separator.
    pub fn full_width(&self) -> usize {
        UnicodeWidthStr::width(self.key) + 1 + UnicodeWidthStr::width(self.description)
    }

    /// Calculate width when abbreviated: "Key abbr".
    ///
    /// Returns the number of terminal columns needed to display
    /// this hint with an abbreviated description.
    pub fn abbreviated_width(&self) -> usize {
        UnicodeWidthStr::width(self.key)
            + 1
            + UnicodeWidthStr::width(abbreviate_hint(self.description))
    }

    /// Calculate width for key only.
    ///
    /// Returns the number of terminal columns needed to display
    /// just the key without any description.
    pub fn key_only_width(&self) -> usize {
        UnicodeWidthStr::width(self.key)
    }
}

/// Display mode for hints based on available width.
///
/// Determines how hints should be rendered based on the
/// terminal space available.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintDisplayMode {
    /// Full display: "Enter select · Esc close"
    Full,
    /// Abbreviated: "Enter sel · Esc cls"
    Abbreviated,
    /// Keys only: "Enter · Esc"
    KeysOnly,
    /// Too narrow, show nothing or "..."
    Minimal,
}

/// Calculate which display mode to use based on available width.
///
/// Evaluates hints from most verbose (Full) to least verbose (Minimal)
/// and returns the first mode that fits within the available width.
///
/// # Arguments
///
/// * `hints` - The hints to display
/// * `available_width` - Width in terminal columns
/// * `separator_width` - Width of separator between hints (typically 3 for " · ")
///
/// # Returns
///
/// The appropriate `HintDisplayMode` for the given constraints.
pub fn calculate_hint_display_mode(
    hints: &[AdaptiveHint],
    available_width: usize,
    separator_width: usize,
) -> HintDisplayMode {
    if hints.is_empty() || available_width < 5 {
        return HintDisplayMode::Minimal;
    }

    // Calculate total width needed for separators
    let separators_width = if hints.len() > 1 {
        (hints.len() - 1) * separator_width
    } else {
        0
    };

    // Check if full display fits
    let full_width: usize = hints.iter().map(|h| h.full_width()).sum::<usize>() + separators_width;
    if full_width <= available_width {
        return HintDisplayMode::Full;
    }

    // Check if abbreviated display fits
    let abbrev_width: usize =
        hints.iter().map(|h| h.abbreviated_width()).sum::<usize>() + separators_width;
    if abbrev_width <= available_width {
        return HintDisplayMode::Abbreviated;
    }

    // Check if keys-only display fits
    let keys_width: usize =
        hints.iter().map(|h| h.key_only_width()).sum::<usize>() + separators_width;
    if keys_width <= available_width {
        return HintDisplayMode::KeysOnly;
    }

    HintDisplayMode::Minimal
}

/// Format hints according to the display mode.
///
/// Renders the given hints as a string using the specified display mode.
///
/// # Arguments
///
/// * `hints` - The hints to format
/// * `mode` - The display mode to use
/// * `separator` - The separator string between hints (e.g., " · ")
///
/// # Returns
///
/// A formatted string ready to display.
pub fn format_hints(hints: &[AdaptiveHint], mode: HintDisplayMode, separator: &str) -> String {
    match mode {
        HintDisplayMode::Full => hints
            .iter()
            .map(|h| format!("{} {}", h.key, h.description))
            .collect::<Vec<_>>()
            .join(separator),
        HintDisplayMode::Abbreviated => hints
            .iter()
            .map(|h| format!("{} {}", h.key, abbreviate_hint(h.description)))
            .collect::<Vec<_>>()
            .join(separator),
        HintDisplayMode::KeysOnly => hints
            .iter()
            .map(|h| h.key.to_string())
            .collect::<Vec<_>>()
            .join(separator),
        HintDisplayMode::Minimal => {
            if hints.is_empty() {
                String::new()
            } else {
                "...".to_string()
            }
        }
    }
}

/// Convenience function: format hints adaptively for the given width.
///
/// Creates `AdaptiveHint` instances from tuples and automatically
/// selects the best display mode for the available width.
///
/// # Arguments
///
/// * `hints` - Slice of (key, description) tuples
/// * `available_width` - Width in terminal columns
///
/// # Returns
///
/// A formatted string with hints separated by " · ".
///
/// # Examples
///
/// ```
/// use cortex_tui::ui::text_utils::adaptive_hints;
///
/// // Wide terminal: shows full hints
/// let full = adaptive_hints(&[("Enter", "select"), ("Esc", "close")], 50);
/// assert_eq!(full, "Enter select · Esc close");
///
/// // Narrow terminal: shows abbreviated hints
/// // "Enter select · Esc close" = 25 chars, so width=20 forces abbreviation
/// let abbrev = adaptive_hints(&[("Enter", "select"), ("Esc", "close")], 20);
/// assert_eq!(abbrev, "Enter sel · Esc cls");
/// ```
pub fn adaptive_hints(hints: &[(&'static str, &'static str)], available_width: usize) -> String {
    let adaptive: Vec<AdaptiveHint> = hints.iter().map(|(k, d)| AdaptiveHint::new(k, d)).collect();

    let mode = calculate_hint_display_mode(&adaptive, available_width, 3);
    format_hints(&adaptive, mode, " · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    // ==================== abbreviate_hint tests ====================

    #[test]
    fn should_abbreviate_known_descriptions() {
        assert_eq!(abbreviate_hint("navigate"), "nav");
        assert_eq!(abbreviate_hint("select"), "sel");
        assert_eq!(abbreviate_hint("cancel"), "esc");
        assert_eq!(abbreviate_hint("close"), "cls");
        assert_eq!(abbreviate_hint("confirm"), "ok");
        assert_eq!(abbreviate_hint("interrupt"), "int");
        assert_eq!(abbreviate_hint("force quit"), "quit");
        assert_eq!(abbreviate_hint("approve"), "y");
        assert_eq!(abbreviate_hint("reject"), "n");
        assert_eq!(abbreviate_hint("filter"), "/");
    }

    #[test]
    fn should_return_original_for_unknown_descriptions() {
        assert_eq!(abbreviate_hint("custom"), "custom");
        assert_eq!(abbreviate_hint("unknown action"), "unknown action");
    }

    // ==================== AdaptiveHint tests ====================

    #[test]
    fn should_create_hint_with_default_priority() {
        let hint = AdaptiveHint::new("Enter", "select");
        assert_eq!(hint.key, "Enter");
        assert_eq!(hint.description, "select");
        assert_eq!(hint.priority, 5);
    }

    #[test]
    fn should_allow_setting_custom_priority() {
        let hint = AdaptiveHint::new("Enter", "select").with_priority(1);
        assert_eq!(hint.priority, 1);
    }

    #[test]
    fn should_calculate_full_width_correctly() {
        let hint = AdaptiveHint::new("Enter", "select");
        // "Enter" (5) + " " (1) + "select" (6) = 12
        assert_eq!(hint.full_width(), 12);
    }

    #[test]
    fn should_calculate_abbreviated_width_correctly() {
        let hint = AdaptiveHint::new("Enter", "select");
        // "Enter" (5) + " " (1) + "sel" (3) = 9
        assert_eq!(hint.abbreviated_width(), 9);
    }

    #[test]
    fn should_calculate_key_only_width_correctly() {
        let hint = AdaptiveHint::new("Ctrl+C", "interrupt");
        // "Ctrl+C" = 6
        assert_eq!(hint.key_only_width(), 6);
    }

    // ==================== calculate_hint_display_mode tests ====================

    #[test]
    fn should_return_minimal_for_empty_hints() {
        let hints: Vec<AdaptiveHint> = vec![];
        assert_eq!(
            calculate_hint_display_mode(&hints, 100, 3),
            HintDisplayMode::Minimal
        );
    }

    #[test]
    fn should_return_minimal_for_very_narrow_width() {
        let hints = vec![AdaptiveHint::new("Enter", "select")];
        assert_eq!(
            calculate_hint_display_mode(&hints, 4, 3),
            HintDisplayMode::Minimal
        );
    }

    #[test]
    fn should_return_full_when_space_available() {
        let hints = vec![
            AdaptiveHint::new("Enter", "select"),
            AdaptiveHint::new("Esc", "close"),
        ];
        // "Enter select" (12) + " · " (3) + "Esc close" (9) = 24
        assert_eq!(
            calculate_hint_display_mode(&hints, 30, 3),
            HintDisplayMode::Full
        );
    }

    #[test]
    fn should_return_abbreviated_when_full_does_not_fit() {
        let hints = vec![
            AdaptiveHint::new("Enter", "select"),
            AdaptiveHint::new("Esc", "close"),
        ];
        // Full: 24 cols, Abbreviated: "Enter sel" (9) + " · " (3) + "Esc cls" (7) = 19
        assert_eq!(
            calculate_hint_display_mode(&hints, 20, 3),
            HintDisplayMode::Abbreviated
        );
    }

    #[test]
    fn should_return_keys_only_when_abbreviated_does_not_fit() {
        let hints = vec![
            AdaptiveHint::new("Enter", "select"),
            AdaptiveHint::new("Esc", "close"),
        ];
        // Abbreviated: 19 cols, Keys only: "Enter" (5) + " · " (3) + "Esc" (3) = 11
        assert_eq!(
            calculate_hint_display_mode(&hints, 15, 3),
            HintDisplayMode::KeysOnly
        );
    }

    #[test]
    fn should_return_minimal_when_even_keys_do_not_fit() {
        let hints = vec![
            AdaptiveHint::new("Enter", "select"),
            AdaptiveHint::new("Esc", "close"),
        ];
        // Keys only: 11 cols
        assert_eq!(
            calculate_hint_display_mode(&hints, 8, 3),
            HintDisplayMode::Minimal
        );
    }

    // ==================== format_hints tests ====================

    #[test]
    fn should_format_hints_in_full_mode() {
        let hints = vec![
            AdaptiveHint::new("Enter", "select"),
            AdaptiveHint::new("Esc", "close"),
        ];
        assert_eq!(
            format_hints(&hints, HintDisplayMode::Full, " · "),
            "Enter select · Esc close"
        );
    }

    #[test]
    fn should_format_hints_in_abbreviated_mode() {
        let hints = vec![
            AdaptiveHint::new("Enter", "select"),
            AdaptiveHint::new("Esc", "close"),
        ];
        assert_eq!(
            format_hints(&hints, HintDisplayMode::Abbreviated, " · "),
            "Enter sel · Esc cls"
        );
    }

    #[test]
    fn should_format_hints_in_keys_only_mode() {
        let hints = vec![
            AdaptiveHint::new("Enter", "select"),
            AdaptiveHint::new("Esc", "close"),
        ];
        assert_eq!(
            format_hints(&hints, HintDisplayMode::KeysOnly, " · "),
            "Enter · Esc"
        );
    }

    #[test]
    fn should_format_hints_in_minimal_mode() {
        let hints = vec![AdaptiveHint::new("Enter", "select")];
        assert_eq!(format_hints(&hints, HintDisplayMode::Minimal, " · "), "...");
    }

    #[test]
    fn should_format_empty_hints_in_minimal_mode() {
        let hints: Vec<AdaptiveHint> = vec![];
        assert_eq!(format_hints(&hints, HintDisplayMode::Minimal, " · "), "");
    }

    #[test]
    fn should_use_custom_separator() {
        let hints = vec![
            AdaptiveHint::new("Enter", "select"),
            AdaptiveHint::new("Esc", "close"),
        ];
        assert_eq!(
            format_hints(&hints, HintDisplayMode::Full, " | "),
            "Enter select | Esc close"
        );
    }

    // ==================== adaptive_hints tests ====================

    #[test]
    fn should_adapt_hints_to_wide_terminal() {
        let result = adaptive_hints(&[("Enter", "select"), ("Esc", "close")], 50);
        assert_eq!(result, "Enter select · Esc close");
    }

    #[test]
    fn should_adapt_hints_to_medium_terminal() {
        let result = adaptive_hints(&[("Enter", "select"), ("Esc", "close")], 20);
        assert_eq!(result, "Enter sel · Esc cls");
    }

    #[test]
    fn should_adapt_hints_to_narrow_terminal() {
        let result = adaptive_hints(&[("Enter", "select"), ("Esc", "close")], 12);
        assert_eq!(result, "Enter · Esc");
    }

    #[test]
    fn should_adapt_hints_to_very_narrow_terminal() {
        let result = adaptive_hints(&[("Enter", "select"), ("Esc", "close")], 5);
        assert_eq!(result, "...");
    }

    #[test]
    fn should_handle_single_hint() {
        let result = adaptive_hints(&[("Enter", "confirm")], 20);
        assert_eq!(result, "Enter confirm");
    }

    #[test]
    fn should_handle_empty_hints_slice() {
        let result = adaptive_hints(&[], 50);
        assert_eq!(result, "");
    }
}
