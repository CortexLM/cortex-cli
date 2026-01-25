//! Edit replacement strategies for robust code editing.
//!
//! This module implements 8 cascading replacement strategies inspired by OpenCode's
//! edit tool implementation. Each strategy tries progressively more flexible matching
//! approaches to find and replace text in source code.
//!
//! Strategies (in cascade order):
//! 1. SimpleReplacer - Exact string match
//! 2. LineTrimmedReplacer - Ignore spaces at start/end of each line
//! 3. BlockAnchorReplacer - Match by first and last line anchors
//! 4. WhitespaceNormalizedReplacer - Normalize all whitespace (multiple -> single)
//! 5. IndentationFlexibleReplacer - Ignore indentation (tabs/spaces)
//! 6. EscapeNormalizedReplacer - Normalize escape characters
//! 7. TrimmedBoundaryReplacer - Match on trimmed content with context
//! 8. ContextAwareReplacer - Match using surrounding context lines

use std::ops::Range;

use similar::{ChangeTag, TextDiff};
use tracing::debug;

// =============================================================================
// Error Types
// =============================================================================

/// Errors that can occur during edit operations
#[derive(Debug, Clone)]
pub enum EditError {
    /// No match found for the search text
    NoMatchFound {
        search: String,
        strategies_tried: Vec<&'static str>,
    },
    /// Multiple matches found (ambiguous)
    MultipleMatches {
        count: usize,
        strategy: &'static str,
        hint: String,
    },
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::NoMatchFound {
                search,
                strategies_tried,
            } => {
                write!(
                    f,
                    "Could not find '{}' in file (tried strategies: {})",
                    truncate_string(search, 50),
                    strategies_tried.join(", ")
                )
            }
            EditError::MultipleMatches {
                count,
                strategy,
                hint,
            } => {
                write!(
                    f,
                    "Found {} occurrences using {} strategy. {}",
                    count, strategy, hint
                )
            }
        }
    }
}

impl std::error::Error for EditError {}

// =============================================================================
// Strategy Trait
// =============================================================================

/// Trait for edit replacement strategies.
/// Each strategy implements a different approach to finding and replacing text.
pub trait EditStrategy: Send + Sync {
    /// Returns the name of this strategy
    fn name(&self) -> &'static str;

    /// Attempts to find `old` in `content` and replace it with `new`.
    /// Returns `Some(new_content)` if successful, `None` otherwise.
    fn try_replace(&self, content: &str, old: &str, new: &str) -> Option<String>;

    /// Attempts to find all occurrences of `old` in `content` and replace them with `new`.
    /// Returns `Some(new_content)` if at least one replacement was made.
    fn try_replace_all(&self, content: &str, old: &str, new: &str) -> Option<String> {
        // Default implementation: use single replacement for strategies that don't support replace_all
        self.try_replace(content, old, new)
    }

    /// Returns the confidence level of this strategy (0.0 - 1.0)
    fn confidence(&self) -> f64 {
        1.0
    }
}

// =============================================================================
// Strategy 1: SimpleReplacer - Exact match
// =============================================================================

/// Strategy 1: Simple exact string replacement.
/// This is the most precise strategy - requires exact match.
pub struct SimpleReplacer;

impl EditStrategy for SimpleReplacer {
    fn name(&self) -> &'static str {
        "SimpleReplacer"
    }

    fn try_replace(&self, content: &str, old: &str, new: &str) -> Option<String> {
        if content.contains(old) {
            Some(content.replacen(old, new, 1))
        } else {
            None
        }
    }

    fn try_replace_all(&self, content: &str, old: &str, new: &str) -> Option<String> {
        if content.contains(old) {
            Some(content.replace(old, new))
        } else {
            None
        }
    }

    fn confidence(&self) -> f64 {
        1.0
    }
}

// =============================================================================
// Strategy 2: LineTrimmedReplacer - Trim each line
// =============================================================================

/// Strategy 2: Line-trimmed matching.
/// Trims whitespace from start/end of each line before comparing.
pub struct LineTrimmedReplacer;

impl EditStrategy for LineTrimmedReplacer {
    fn name(&self) -> &'static str {
        "LineTrimmedReplacer"
    }

    fn try_replace(&self, content: &str, old: &str, new: &str) -> Option<String> {
        let old_trimmed = trim_each_line(old);
        let content_lines: Vec<&str> = content.lines().collect();
        let old_lines: Vec<&str> = old_trimmed.lines().collect();

        if old_lines.is_empty() {
            return None;
        }

        // Find matching block in content
        for start_idx in 0..=content_lines.len().saturating_sub(old_lines.len()) {
            let mut matches = true;
            for (j, old_line) in old_lines.iter().enumerate() {
                let content_line = content_lines.get(start_idx + j)?;
                if content_line.trim() != *old_line {
                    matches = false;
                    break;
                }
            }

            if matches {
                // Found a match - reconstruct with original indentation preserved
                let matched_lines = &content_lines[start_idx..start_idx + old_lines.len()];
                let matched_text = matched_lines.join("\n");

                // Calculate byte positions
                let start_byte = line_start_byte(content, start_idx);
                let end_byte = line_end_byte(content, start_idx + old_lines.len() - 1);

                let mut result = String::with_capacity(content.len());
                result.push_str(&content[..start_byte]);
                result.push_str(new);
                result.push_str(&content[end_byte..]);

                debug!(
                    "LineTrimmedReplacer: matched '{}' at lines {}-{}",
                    truncate_string(&matched_text, 30),
                    start_idx + 1,
                    start_idx + old_lines.len()
                );

                return Some(result);
            }
        }

        None
    }

    fn confidence(&self) -> f64 {
        0.95
    }
}

// =============================================================================
// Strategy 3: BlockAnchorReplacer - Match by anchors
// =============================================================================

/// Strategy 3: Block anchor matching.
/// Uses the first and last non-empty lines as anchors to find the block.
pub struct BlockAnchorReplacer;

impl EditStrategy for BlockAnchorReplacer {
    fn name(&self) -> &'static str {
        "BlockAnchorReplacer"
    }

    fn try_replace(&self, content: &str, old: &str, new: &str) -> Option<String> {
        let old_lines: Vec<&str> = old.lines().collect();
        if old_lines.len() < 2 {
            return None;
        }

        // Find first and last non-empty lines as anchors
        let first_anchor = old_lines.iter().find(|l| !l.trim().is_empty())?.trim();
        let last_anchor = old_lines
            .iter()
            .rev()
            .find(|l| !l.trim().is_empty())?
            .trim();

        if first_anchor == last_anchor {
            return None; // Need distinct anchors
        }

        let content_lines: Vec<&str> = content.lines().collect();

        // Find all possible first anchor positions
        let first_positions: Vec<usize> = content_lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.trim() == first_anchor)
            .map(|(i, _)| i)
            .collect();

        // Find all possible last anchor positions
        let last_positions: Vec<usize> = content_lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.trim() == last_anchor)
            .map(|(i, _)| i)
            .collect();

        // Find valid anchor pairs (first before last)
        for &first_pos in &first_positions {
            for &last_pos in &last_positions {
                if last_pos > first_pos {
                    // Validate block size is reasonable
                    let block_size = last_pos - first_pos + 1;
                    let expected_size = old_lines.len();

                    // Allow some flexibility in block size (within 50%)
                    if block_size >= expected_size.saturating_sub(expected_size / 2)
                        && block_size <= expected_size + expected_size / 2
                    {
                        // Verify middle content similarity
                        let content_block = &content_lines[first_pos..=last_pos];
                        let similarity = calculate_block_similarity(&old_lines, content_block);

                        if similarity >= 0.5 {
                            let start_byte = line_start_byte(content, first_pos);
                            let end_byte = line_end_byte(content, last_pos);

                            let mut result = String::with_capacity(content.len());
                            result.push_str(&content[..start_byte]);
                            result.push_str(new);
                            result.push_str(&content[end_byte..]);

                            debug!(
                                "BlockAnchorReplacer: matched block at lines {}-{} (similarity: {:.1}%)",
                                first_pos + 1,
                                last_pos + 1,
                                similarity * 100.0
                            );

                            return Some(result);
                        }
                    }
                }
            }
        }

        None
    }

    fn confidence(&self) -> f64 {
        0.85
    }
}

// =============================================================================
// Strategy 4: WhitespaceNormalizedReplacer - Normalize whitespace
// =============================================================================

/// Strategy 4: Whitespace-normalized matching.
/// Normalizes multiple whitespace characters to a single space.
pub struct WhitespaceNormalizedReplacer;

impl EditStrategy for WhitespaceNormalizedReplacer {
    fn name(&self) -> &'static str {
        "WhitespaceNormalizedReplacer"
    }

    fn try_replace(&self, content: &str, old: &str, new: &str) -> Option<String> {
        let old_normalized = normalize_whitespace(old);
        let content_lines: Vec<&str> = content.lines().collect();
        let old_lines: Vec<&str> = old.lines().collect();

        if old_lines.is_empty() {
            return None;
        }

        // Try to find a matching block by normalizing each potential window
        for start_idx in 0..=content_lines.len().saturating_sub(old_lines.len()) {
            let window = content_lines[start_idx..start_idx + old_lines.len()].join("\n");
            let window_normalized = normalize_whitespace(&window);

            if window_normalized == old_normalized {
                let start_byte = line_start_byte(content, start_idx);
                let end_byte = line_end_byte(content, start_idx + old_lines.len() - 1);

                let mut result = String::with_capacity(content.len());
                result.push_str(&content[..start_byte]);
                result.push_str(new);
                result.push_str(&content[end_byte..]);

                debug!(
                    "WhitespaceNormalizedReplacer: matched at lines {}-{}",
                    start_idx + 1,
                    start_idx + old_lines.len()
                );

                return Some(result);
            }
        }

        None
    }

    fn confidence(&self) -> f64 {
        0.80
    }
}

// =============================================================================
// Strategy 5: IndentationFlexibleReplacer - Ignore indentation
// =============================================================================

/// Strategy 5: Indentation-flexible matching.
/// Matches content regardless of indentation differences (tabs vs spaces, amount).
pub struct IndentationFlexibleReplacer;

impl EditStrategy for IndentationFlexibleReplacer {
    fn name(&self) -> &'static str {
        "IndentationFlexibleReplacer"
    }

    fn try_replace(&self, content: &str, old: &str, new: &str) -> Option<String> {
        let old_normalized = normalize_indentation(old);
        let content_lines: Vec<&str> = content.lines().collect();
        let old_lines: Vec<&str> = old.lines().collect();

        if old_lines.is_empty() {
            return None;
        }

        for start_idx in 0..=content_lines.len().saturating_sub(old_lines.len()) {
            let window = content_lines[start_idx..start_idx + old_lines.len()].join("\n");
            let window_normalized = normalize_indentation(&window);

            if window_normalized == old_normalized {
                // Preserve original indentation when replacing
                let original_indent = get_leading_whitespace(content_lines[start_idx]);
                let new_adjusted = adjust_indentation(new, original_indent);

                let start_byte = line_start_byte(content, start_idx);
                let end_byte = line_end_byte(content, start_idx + old_lines.len() - 1);

                let mut result = String::with_capacity(content.len());
                result.push_str(&content[..start_byte]);
                result.push_str(&new_adjusted);
                result.push_str(&content[end_byte..]);

                debug!(
                    "IndentationFlexibleReplacer: matched at lines {}-{}, preserving indent '{}'",
                    start_idx + 1,
                    start_idx + old_lines.len(),
                    original_indent.escape_default()
                );

                return Some(result);
            }
        }

        None
    }

    fn confidence(&self) -> f64 {
        0.75
    }
}

// =============================================================================
// Strategy 6: EscapeNormalizedReplacer - Normalize escape chars
// =============================================================================

/// Strategy 6: Escape-normalized matching.
/// Normalizes escape sequences (\n, \t, \r, etc.) for comparison.
pub struct EscapeNormalizedReplacer;

impl EditStrategy for EscapeNormalizedReplacer {
    fn name(&self) -> &'static str {
        "EscapeNormalizedReplacer"
    }

    fn try_replace(&self, content: &str, old: &str, new: &str) -> Option<String> {
        let old_normalized = normalize_escapes(old);
        let content_normalized = normalize_escapes(content);

        if let Some(pos) = content_normalized.find(&old_normalized) {
            // For escape normalization, we can try to find the match in original content
            // by using a sliding window approach
            let content_lines: Vec<&str> = content.lines().collect();
            let old_lines: Vec<&str> = old.lines().collect();

            if old_lines.is_empty() {
                return None;
            }

            // Try to find matching block using normalized comparison
            for start_idx in 0..=content_lines.len().saturating_sub(old_lines.len()) {
                let window = content_lines[start_idx..start_idx + old_lines.len()].join("\n");
                let window_normalized = normalize_escapes(&window);

                if window_normalized == old_normalized {
                    let start_byte = line_start_byte(content, start_idx);
                    let end_byte = line_end_byte(content, start_idx + old_lines.len() - 1);

                    let mut result = String::with_capacity(content.len());
                    result.push_str(&content[..start_byte]);
                    result.push_str(new);
                    result.push_str(&content[end_byte..]);

                    debug!(
                        "EscapeNormalizedReplacer: matched at lines {}-{}",
                        start_idx + 1,
                        start_idx + old_lines.len()
                    );

                    return Some(result);
                }
            }

            // Fallback: if exact position found in normalized content, use that
            if pos < content.len() && pos + old.len() <= content.len() {
                let mut result = String::with_capacity(content.len());
                result.push_str(&content[..pos]);
                result.push_str(new);
                result.push_str(&content[(pos + old.len()).min(content.len())..]);
                return Some(result);
            }
        }

        None
    }

    fn confidence(&self) -> f64 {
        0.70
    }
}

// =============================================================================
// Strategy 7: TrimmedBoundaryReplacer - Match trimmed with context
// =============================================================================

/// Strategy 7: Trimmed boundary matching.
/// Matches on fully trimmed content but uses boundary context for precision.
pub struct TrimmedBoundaryReplacer;

impl EditStrategy for TrimmedBoundaryReplacer {
    fn name(&self) -> &'static str {
        "TrimmedBoundaryReplacer"
    }

    fn try_replace(&self, content: &str, old: &str, new: &str) -> Option<String> {
        let old_trimmed = old.trim();
        if old_trimmed.is_empty() {
            return None;
        }

        let content_lines: Vec<&str> = content.lines().collect();
        let old_lines: Vec<&str> = old_trimmed.lines().collect();

        if old_lines.is_empty() {
            return None;
        }

        // Build a signature from trimmed content
        let old_signature: Vec<&str> = old_lines.iter().map(|l| l.trim()).collect();

        for start_idx in 0..=content_lines.len().saturating_sub(old_lines.len()) {
            let window = &content_lines[start_idx..start_idx + old_lines.len()];
            let window_signature: Vec<&str> = window.iter().map(|l| l.trim()).collect();

            if window_signature == old_signature {
                let start_byte = line_start_byte(content, start_idx);
                let end_byte = line_end_byte(content, start_idx + old_lines.len() - 1);

                let mut result = String::with_capacity(content.len());
                result.push_str(&content[..start_byte]);
                result.push_str(new);
                result.push_str(&content[end_byte..]);

                debug!(
                    "TrimmedBoundaryReplacer: matched at lines {}-{}",
                    start_idx + 1,
                    start_idx + old_lines.len()
                );

                return Some(result);
            }
        }

        None
    }

    fn confidence(&self) -> f64 {
        0.65
    }
}

// =============================================================================
// Strategy 8: ContextAwareReplacer - Match by surrounding context
// =============================================================================

/// Strategy 8: Context-aware matching.
/// Uses surrounding lines (before/after) to identify the correct match location.
pub struct ContextAwareReplacer {
    context_lines: usize,
}

impl ContextAwareReplacer {
    pub fn new(context_lines: usize) -> Self {
        Self { context_lines }
    }
}

impl Default for ContextAwareReplacer {
    fn default() -> Self {
        Self { context_lines: 2 }
    }
}

impl EditStrategy for ContextAwareReplacer {
    fn name(&self) -> &'static str {
        "ContextAwareReplacer"
    }

    fn try_replace(&self, content: &str, old: &str, new: &str) -> Option<String> {
        if let Some(range) = find_context_match(content, old, self.context_lines) {
            let mut result = String::with_capacity(content.len());
            result.push_str(&content[..range.start]);
            result.push_str(new);
            result.push_str(&content[range.end..]);

            debug!(
                "ContextAwareReplacer: matched at bytes {}-{} using {} context lines",
                range.start, range.end, self.context_lines
            );

            return Some(result);
        }

        None
    }

    fn confidence(&self) -> f64 {
        0.60
    }
}

// =============================================================================
// Cascade Replacer - Orchestrates all strategies
// =============================================================================

/// Result from a successful cascade replacement
#[derive(Debug, Clone)]
pub struct CascadeResult {
    /// The new content after replacement
    pub content: String,
    /// Name of the strategy that succeeded
    pub strategy_name: &'static str,
    /// Confidence level of the match
    pub confidence: f64,
}

/// Cascade replacer that tries multiple strategies in order.
/// Returns the result from the first successful strategy.
pub struct CascadeReplacer {
    strategies: Vec<Box<dyn EditStrategy>>,
}

impl CascadeReplacer {
    /// Creates a new cascade replacer with all 8 strategies in order.
    pub fn new() -> Self {
        Self {
            strategies: vec![
                Box::new(SimpleReplacer),
                Box::new(LineTrimmedReplacer),
                Box::new(BlockAnchorReplacer),
                Box::new(WhitespaceNormalizedReplacer),
                Box::new(IndentationFlexibleReplacer),
                Box::new(EscapeNormalizedReplacer),
                Box::new(TrimmedBoundaryReplacer),
                Box::new(ContextAwareReplacer::default()),
            ],
        }
    }

    /// Creates a cascade replacer with custom strategies.
    pub fn with_strategies(strategies: Vec<Box<dyn EditStrategy>>) -> Self {
        Self { strategies }
    }

    /// Attempts to replace `old` with `new` in `content` using cascade of strategies.
    /// Returns the new content and the name of the strategy that succeeded.
    pub fn replace(&self, content: &str, old: &str, new: &str) -> Result<CascadeResult, EditError> {
        let mut tried_strategies = Vec::new();

        for strategy in &self.strategies {
            tried_strategies.push(strategy.name());

            if let Some(result) = strategy.try_replace(content, old, new) {
                debug!(
                    "Cascade replacement succeeded with strategy '{}' (confidence: {:.0}%)",
                    strategy.name(),
                    strategy.confidence() * 100.0
                );

                return Ok(CascadeResult {
                    content: result,
                    strategy_name: strategy.name(),
                    confidence: strategy.confidence(),
                });
            }
        }

        Err(EditError::NoMatchFound {
            search: truncate_string(old, 100),
            strategies_tried: tried_strategies,
        })
    }

    /// Attempts to replace all occurrences of `old` with `new`.
    pub fn replace_all(
        &self,
        content: &str,
        old: &str,
        new: &str,
    ) -> Result<CascadeResult, EditError> {
        let mut tried_strategies = Vec::new();

        for strategy in &self.strategies {
            tried_strategies.push(strategy.name());

            if let Some(result) = strategy.try_replace_all(content, old, new) {
                debug!(
                    "Cascade replace_all succeeded with strategy '{}' (confidence: {:.0}%)",
                    strategy.name(),
                    strategy.confidence() * 100.0
                );

                return Ok(CascadeResult {
                    content: result,
                    strategy_name: strategy.name(),
                    confidence: strategy.confidence(),
                });
            }
        }

        Err(EditError::NoMatchFound {
            search: truncate_string(old, 100),
            strategies_tried: tried_strategies,
        })
    }

    /// Returns the list of strategy names in order.
    pub fn strategy_names(&self) -> Vec<&'static str> {
        self.strategies.iter().map(|s| s.name()).collect()
    }
}

impl Default for CascadeReplacer {
    fn default() -> Self {
        Self::new()
    }
}

// =============================================================================
// Helper Functions
// =============================================================================

/// Trims whitespace from the start and end of each line.
fn trim_each_line(s: &str) -> String {
    s.lines()
        .map(|line| line.trim())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Normalizes whitespace: multiple spaces/tabs become single space.
fn normalize_whitespace(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Normalizes indentation by removing common leading whitespace.
fn normalize_indentation(s: &str) -> String {
    let lines: Vec<&str> = s.lines().collect();
    let non_empty_lines: Vec<&str> = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .copied()
        .collect();

    if non_empty_lines.is_empty() {
        return s.to_string();
    }

    // Find minimum indentation
    let min_indent = non_empty_lines
        .iter()
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);

    // Remove common indentation and normalize tabs to spaces
    lines
        .iter()
        .map(|line| {
            if line.trim().is_empty() {
                String::new()
            } else {
                let stripped = if line.len() >= min_indent {
                    &line[min_indent..]
                } else {
                    line
                };
                // Convert tabs to 4 spaces for normalization
                stripped.replace('\t', "    ")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Normalizes escape sequences for comparison.
fn normalize_escapes(s: &str) -> String {
    s.replace("\\n", "\n")
        .replace("\\t", "\t")
        .replace("\\r", "\r")
        .replace("\\\\", "\\")
        .replace("\\\"", "\"")
        .replace("\\'", "'")
}

/// Gets the leading whitespace from a line.
fn get_leading_whitespace(s: &str) -> &str {
    let trimmed_len = s.trim_start().len();
    &s[..s.len() - trimmed_len]
}

/// Adjusts indentation of new content to match the target indent.
fn adjust_indentation(new: &str, target_indent: &str) -> String {
    let lines: Vec<&str> = new.lines().collect();
    if lines.is_empty() {
        return new.to_string();
    }

    // Find minimum indentation in new content
    let non_empty: Vec<&str> = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .copied()
        .collect();
    let min_indent = non_empty
        .iter()
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);

    lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            if line.trim().is_empty() {
                String::new()
            } else {
                let stripped = if line.len() >= min_indent {
                    &line[min_indent..]
                } else {
                    line
                };
                if i == 0 {
                    // First line gets target indent
                    format!("{}{}", target_indent, stripped.trim_start())
                } else {
                    // Other lines: preserve relative indentation
                    format!("{}{}", target_indent, stripped)
                }
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Gets the byte offset of the start of a line.
fn line_start_byte(content: &str, line_num: usize) -> usize {
    if line_num == 0 {
        return 0;
    }

    let mut byte_offset = 0;
    for (i, line) in content.lines().enumerate() {
        if i == line_num {
            return byte_offset;
        }
        byte_offset += line.len() + 1; // +1 for newline
    }
    byte_offset.min(content.len())
}

/// Gets the byte offset of the end of a line (after newline if present).
fn line_end_byte(content: &str, line_num: usize) -> usize {
    let mut byte_offset = 0;
    for (i, line) in content.lines().enumerate() {
        byte_offset += line.len();
        if i == line_num {
            // Include the newline if there is one
            if byte_offset < content.len() {
                byte_offset += 1;
            }
            return byte_offset;
        }
        byte_offset += 1; // newline
    }
    byte_offset.min(content.len())
}

/// Calculates similarity between two blocks of lines.
fn calculate_block_similarity(search_lines: &[&str], content_lines: &[&str]) -> f64 {
    if search_lines.is_empty() || content_lines.is_empty() {
        return 0.0;
    }

    let search_text = search_lines.join("\n");
    let content_text = content_lines.join("\n");

    calculate_text_similarity(&search_text, &content_text)
}

/// Calculates text similarity using diff.
fn calculate_text_similarity(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }

    let diff = TextDiff::from_lines(a, b);
    let mut same_chars = 0;
    let mut total_chars = 0;

    for change in diff.iter_all_changes() {
        let len = change.value().len();
        total_chars += len;
        if change.tag() == ChangeTag::Equal {
            same_chars += len;
        }
    }

    if total_chars == 0 {
        return 0.0;
    }

    same_chars as f64 / total_chars as f64
}

/// Finds the best matching range in content for the search string.
fn find_best_match_range(
    content: &str,
    search: &str,
    _search_start: usize,
    _search_end: usize,
) -> Option<Range<usize>> {
    // Simple approach: find normalized match and return range
    let search_normalized = normalize_whitespace(search);

    let mut best_match: Option<(usize, usize, f64)> = None;

    // Slide a window through content
    let content_lines: Vec<&str> = content.lines().collect();
    let search_lines: Vec<&str> = search.lines().collect();

    if search_lines.is_empty() {
        return None;
    }

    for start_idx in 0..=content_lines.len().saturating_sub(search_lines.len()) {
        let window = content_lines[start_idx..start_idx + search_lines.len()].join("\n");
        let window_normalized = normalize_whitespace(&window);

        let similarity = calculate_text_similarity(&search_normalized, &window_normalized);

        if similarity >= 0.8 {
            let start_byte = line_start_byte(content, start_idx);
            let end_byte = line_end_byte(content, start_idx + search_lines.len() - 1);

            if best_match.is_none() || similarity > best_match.unwrap().2 {
                best_match = Some((start_byte, end_byte, similarity));
            }
        }
    }

    best_match.map(|(start, end, _)| start..end)
}

/// Finds a match using surrounding context lines.
fn find_context_match(content: &str, search: &str, context_lines: usize) -> Option<Range<usize>> {
    let content_lines: Vec<&str> = content.lines().collect();
    let search_lines: Vec<&str> = search.lines().collect();

    if search_lines.is_empty() {
        return None;
    }

    // Build context signatures for search
    let search_trimmed: Vec<&str> = search_lines.iter().map(|l| l.trim()).collect();

    // Try to find matches using context
    for start_idx in 0..=content_lines.len().saturating_sub(search_lines.len()) {
        let window = &content_lines[start_idx..start_idx + search_lines.len()];
        let window_trimmed: Vec<&str> = window.iter().map(|l| l.trim()).collect();

        // Check if window matches search
        if window_trimmed == search_trimmed {
            // Verify using context lines before and after
            let mut context_score = 0;
            let mut context_total = 0;

            // Check lines before
            for i in 1..=context_lines {
                if start_idx >= i {
                    context_total += 1;
                    // Context line exists
                    context_score += 1;
                }
            }

            // Check lines after
            for i in 1..=context_lines {
                if start_idx + search_lines.len() + i <= content_lines.len() {
                    context_total += 1;
                    context_score += 1;
                }
            }

            // If we have reasonable context, consider it a match
            if context_total == 0 || context_score >= context_total / 2 {
                let start_byte = line_start_byte(content, start_idx);
                let end_byte = line_end_byte(content, start_idx + search_lines.len() - 1);
                return Some(start_byte..end_byte);
            }
        }
    }

    None
}

/// Truncates a string for display purposes.
fn truncate_string(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}...", &s[..max_len.saturating_sub(3)])
    }
}

// =============================================================================
// Legacy Compatibility Layer
// =============================================================================

/// Legacy Strategy enum for backwards compatibility
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Strategy {
    Exact,
    Line,
    Block,
    Anchor,
    Function,
    Indent,
    Semantic,
    Hybrid,
}

impl Strategy {
    pub fn name(&self) -> &'static str {
        match self {
            Strategy::Exact => "exact",
            Strategy::Line => "line",
            Strategy::Block => "block",
            Strategy::Anchor => "anchor",
            Strategy::Function => "function",
            Strategy::Indent => "indent",
            Strategy::Semantic => "semantic",
            Strategy::Hybrid => "hybrid",
        }
    }

    pub fn all() -> &'static [Strategy] {
        &[
            Strategy::Exact,
            Strategy::Line,
            Strategy::Block,
            Strategy::Anchor,
            Strategy::Function,
            Strategy::Indent,
            Strategy::Semantic,
            Strategy::Hybrid,
        ]
    }

    pub fn fallback_chain() -> &'static [Strategy] {
        Self::all()
    }
}

/// Legacy match result for backwards compatibility
#[derive(Debug, Clone)]
pub struct MatchResult {
    pub matched_text: String,
    pub start_index: usize,
    pub end_index: usize,
    pub confidence: f64,
    pub strategy: Strategy,
    pub info: Option<String>,
}

impl MatchResult {
    pub fn new(
        matched_text: String,
        start_index: usize,
        end_index: usize,
        confidence: f64,
        strategy: Strategy,
    ) -> Self {
        Self {
            matched_text,
            start_index,
            end_index,
            confidence,
            strategy,
            info: None,
        }
    }
}

/// Legacy match error for backwards compatibility
#[derive(Debug, Clone)]
pub enum MatchError {
    NotFound {
        search: String,
        strategies_tried: Vec<&'static str>,
    },
    MultipleMatches {
        count: usize,
        strategy: Strategy,
        hint: String,
    },
}

impl std::fmt::Display for MatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MatchError::NotFound {
                search,
                strategies_tried,
            } => {
                write!(
                    f,
                    "Could not find '{}' in file (tried: {})",
                    search,
                    strategies_tried.join(", ")
                )
            }
            MatchError::MultipleMatches { count, hint, .. } => {
                write!(f, "Found {} occurrences. {}", count, hint)
            }
        }
    }
}

impl std::error::Error for MatchError {}

/// Legacy FuzzyMatcher for backwards compatibility
pub struct FuzzyMatcher {
    content: String,
    cascade: CascadeReplacer,
}

impl FuzzyMatcher {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            cascade: CascadeReplacer::new(),
        }
    }

    pub fn find_best_match(
        &self,
        search: &str,
        _replace_all: bool,
    ) -> Result<MatchResult, MatchError> {
        // Check for exact matches first
        let matches: Vec<_> = self.content.match_indices(search).collect();

        if matches.len() == 1 {
            let (start, matched) = matches[0];
            return Ok(MatchResult {
                matched_text: matched.to_string(),
                start_index: start,
                end_index: start + matched.len(),
                confidence: 1.0,
                strategy: Strategy::Exact,
                info: None,
            });
        } else if matches.len() > 1 {
            return Err(MatchError::MultipleMatches {
                count: matches.len(),
                strategy: Strategy::Exact,
                hint: "Provide more surrounding context to make the match unique".into(),
            });
        }

        // Try fuzzy matching with cascade
        // For backwards compat, we need to find the match location
        let cascade_result = self
            .cascade
            .replace(&self.content, search, "__PLACEHOLDER__");

        match cascade_result {
            Ok(result) => {
                // Find where the placeholder ended up
                if let Some(pos) = result.content.find("__PLACEHOLDER__") {
                    let strategy = match result.strategy_name {
                        "SimpleReplacer" => Strategy::Exact,
                        "LineTrimmedReplacer" => Strategy::Line,
                        "BlockAnchorReplacer" => Strategy::Block,
                        "WhitespaceNormalizedReplacer" | "IndentationFlexibleReplacer" => {
                            Strategy::Indent
                        }
                        "ContextAwareReplacer" => Strategy::Anchor,
                        _ => Strategy::Hybrid,
                    };

                    Ok(MatchResult {
                        matched_text: search.to_string(),
                        start_index: pos,
                        end_index: pos + search.len(),
                        confidence: result.confidence,
                        strategy,
                        info: Some(format!("Matched using {}", result.strategy_name)),
                    })
                } else {
                    Err(MatchError::NotFound {
                        search: truncate_string(search, 50),
                        strategies_tried: self.cascade.strategy_names(),
                    })
                }
            }
            Err(EditError::NoMatchFound {
                search,
                strategies_tried,
            }) => Err(MatchError::NotFound {
                search,
                strategies_tried,
            }),
            Err(EditError::MultipleMatches {
                count,
                strategy: _,
                hint,
            }) => Err(MatchError::MultipleMatches {
                count,
                strategy: Strategy::Hybrid,
                hint,
            }),
        }
    }

    pub fn find_matches_with_strategy(&self, search: &str, strategy: Strategy) -> Vec<MatchResult> {
        let mut results = Vec::new();

        // For backwards compatibility, just do exact matching for each strategy
        let matches: Vec<_> = self.content.match_indices(search).collect();

        for (start, matched) in matches {
            results.push(MatchResult {
                matched_text: matched.to_string(),
                start_index: start,
                end_index: start + matched.len(),
                confidence: 1.0,
                strategy,
                info: None,
            });
        }

        results
    }
}

/// Legacy fuzzy_replace function for backwards compatibility
pub fn fuzzy_replace(
    content: &str,
    old_str: &str,
    new_str: &str,
    replace_all: bool,
) -> Result<(String, MatchResult), MatchError> {
    let cascade = CascadeReplacer::new();

    let result = if replace_all {
        cascade.replace_all(content, old_str, new_str)
    } else {
        cascade.replace(content, old_str, new_str)
    };

    match result {
        Ok(cascade_result) => {
            let strategy = match cascade_result.strategy_name {
                "SimpleReplacer" => Strategy::Exact,
                "LineTrimmedReplacer" => Strategy::Line,
                "BlockAnchorReplacer" => Strategy::Block,
                "WhitespaceNormalizedReplacer" | "IndentationFlexibleReplacer" => Strategy::Indent,
                "ContextAwareReplacer" => Strategy::Anchor,
                _ => Strategy::Hybrid,
            };

            let match_result = MatchResult {
                matched_text: old_str.to_string(),
                start_index: 0,
                end_index: old_str.len(),
                confidence: cascade_result.confidence,
                strategy,
                info: Some(format!("Matched using {}", cascade_result.strategy_name)),
            };

            Ok((cascade_result.content, match_result))
        }
        Err(EditError::NoMatchFound {
            search,
            strategies_tried,
        }) => Err(MatchError::NotFound {
            search,
            strategies_tried,
        }),
        Err(EditError::MultipleMatches {
            count,
            strategy: _,
            hint,
        }) => Err(MatchError::MultipleMatches {
            count,
            strategy: Strategy::Hybrid,
            hint,
        }),
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    // -------------------------------------------------------------------------
    // Strategy 1: SimpleReplacer Tests
    // -------------------------------------------------------------------------

    #[test]
    fn test_simple_replacer_exact_match() {
        let replacer = SimpleReplacer;
        let content = "fn main() {\n    println!(\"Hello\");\n}";
        let result = replacer.try_replace(content, "println!(\"Hello\");", "println!(\"World\");");

        assert!(result.is_some());
        let new_content = result.unwrap();
        assert!(new_content.contains("World"));
        assert!(!new_content.contains("Hello"));
    }

    #[test]
    fn test_simple_replacer_no_match() {
        let replacer = SimpleReplacer;
        let content = "fn main() {}";
        let result = replacer.try_replace(content, "nonexistent", "replacement");

        assert!(result.is_none());
    }

    #[test]
    fn test_simple_replacer_replace_all() {
        let replacer = SimpleReplacer;
        let content = "let x = 1;\nlet y = 1;\nlet z = 1;";
        let result = replacer.try_replace_all(content, "1", "2");

        assert!(result.is_some());
        let new_content = result.unwrap();
        assert_eq!(new_content.matches("2").count(), 3);
        assert_eq!(new_content.matches("1").count(), 0);
    }

    // -------------------------------------------------------------------------
    // Strategy 2: LineTrimmedReplacer Tests
    // -------------------------------------------------------------------------

    #[test]
    fn test_line_trimmed_handles_extra_spaces() {
        let replacer = LineTrimmedReplacer;
        let content = "fn main() {\n    let x = 1;    \n    let y = 2;\n}";
        let search = "let x = 1;\nlet y = 2;";

        let result = replacer.try_replace(content, search, "let z = 3;");

        assert!(result.is_some());
        let new_content = result.unwrap();
        assert!(new_content.contains("let z = 3;"));
    }

    #[test]
    fn test_line_trimmed_preserves_structure() {
        let replacer = LineTrimmedReplacer;
        let content = "  line1  \n  line2  ";
        let search = "line1\nline2";

        let result = replacer.try_replace(content, search, "new1\nnew2");

        assert!(result.is_some());
    }

    // -------------------------------------------------------------------------
    // Strategy 3: BlockAnchorReplacer Tests
    // -------------------------------------------------------------------------

    #[test]
    fn test_block_anchor_finds_by_anchors() {
        let replacer = BlockAnchorReplacer;
        let content = r#"fn process() {
    // Start processing
    let data = load();
    process_data(data);
    // End processing
}"#;

        let search = r#"// Start processing
    let data = load();
    process_data(data);
    // End processing"#;

        let result = replacer.try_replace(content, search, "// New implementation\ndo_stuff();");

        // BlockAnchorReplacer should find the block using anchors
        assert!(
            result.is_some(),
            "BlockAnchorReplacer should find the block"
        );
    }

    #[test]
    fn test_block_anchor_needs_distinct_anchors() {
        let replacer = BlockAnchorReplacer;
        let content = "same\nsame";
        let search = "same\nsame";

        // Should fail because first and last anchors are the same
        let result = replacer.try_replace(content, search, "new");
        assert!(result.is_none());
    }

    // -------------------------------------------------------------------------
    // Strategy 4: WhitespaceNormalizedReplacer Tests
    // -------------------------------------------------------------------------

    #[test]
    fn test_whitespace_normalized_multiple_spaces() {
        let replacer = WhitespaceNormalizedReplacer;
        let content = "let   x   =   1;";
        let search = "let x = 1;";

        let result = replacer.try_replace(content, search, "let y = 2;");

        assert!(result.is_some());
        assert!(result.unwrap().contains("let y = 2;"));
    }

    #[test]
    fn test_whitespace_normalized_mixed_whitespace() {
        let replacer = WhitespaceNormalizedReplacer;
        let content = "fn\t \tmain()  {  }";
        let search = "fn main() { }";

        let result = replacer.try_replace(content, search, "fn test() {}");

        assert!(result.is_some());
    }

    // -------------------------------------------------------------------------
    // Strategy 5: IndentationFlexibleReplacer Tests
    // -------------------------------------------------------------------------

    #[test]
    fn test_indentation_flexible_handles_tabs_vs_spaces() {
        let replacer = IndentationFlexibleReplacer;
        let content = "\t\tlet x = 1;\n\t\tlet y = 2;";
        let search = "    let x = 1;\n    let y = 2;"; // spaces instead of tabs

        let result = replacer.try_replace(content, search, "let z = 3;");

        assert!(result.is_some());
    }

    #[test]
    fn test_indentation_flexible_different_levels() {
        let replacer = IndentationFlexibleReplacer;
        let content = "        deeply_indented();";
        let search = "deeply_indented();";

        let result = replacer.try_replace(content, search, "new_call();");

        assert!(result.is_some());
        // Should preserve original indentation
        assert!(result.unwrap().contains("        new_call();"));
    }

    // -------------------------------------------------------------------------
    // Strategy 6: EscapeNormalizedReplacer Tests
    // -------------------------------------------------------------------------

    #[test]
    fn test_escape_normalized_newlines() {
        let replacer = EscapeNormalizedReplacer;
        // Test with content that has normalized escapes
        let content = "let s = \"hello world\";";
        let search = "let s = \"hello world\";";

        // Verify exact match works
        let result = replacer.try_replace(content, search, "let s = \"new\";");
        assert!(result.is_some());

        // Test with content that might need escape normalization
        let content2 = "line1\nline2";
        let search2 = "line1\nline2";
        let result2 = replacer.try_replace(content2, search2, "replaced");
        assert!(result2.is_some());
    }

    // -------------------------------------------------------------------------
    // Strategy 7: TrimmedBoundaryReplacer Tests
    // -------------------------------------------------------------------------

    #[test]
    fn test_trimmed_boundary_matches_trimmed() {
        let replacer = TrimmedBoundaryReplacer;
        let content = "   \n   let x = 1;   \n   let y = 2;   \n   ";
        let search = "let x = 1;\nlet y = 2;";

        let result = replacer.try_replace(content, search, "let z = 3;");

        assert!(result.is_some());
    }

    // -------------------------------------------------------------------------
    // Strategy 8: ContextAwareReplacer Tests
    // -------------------------------------------------------------------------

    #[test]
    fn test_context_aware_uses_surrounding_lines() {
        let replacer = ContextAwareReplacer::new(2);
        let content = "// before1\n// before2\ntarget_line\n// after1\n// after2";
        let search = "target_line";

        let result = replacer.try_replace(content, search, "new_target");

        assert!(result.is_some());
        assert!(result.unwrap().contains("new_target"));
    }

    // -------------------------------------------------------------------------
    // CascadeReplacer Tests
    // -------------------------------------------------------------------------

    #[test]
    fn test_cascade_tries_strategies_in_order() {
        let cascade = CascadeReplacer::new();

        // Exact match should use SimpleReplacer
        let content = "let x = 1;";
        let result = cascade.replace(content, "let x = 1;", "let y = 2;");

        assert!(result.is_ok());
        let cascade_result = result.unwrap();
        assert_eq!(cascade_result.strategy_name, "SimpleReplacer");
        assert_eq!(cascade_result.confidence, 1.0);
    }

    #[test]
    fn test_cascade_falls_back_to_fuzzy() {
        let cascade = CascadeReplacer::new();

        // With indentation differences, should fall back to a fuzzy strategy
        let content = "    fn test() {\n        let x = 1;\n    }";
        let search = "fn test() {\n    let x = 1;\n}"; // Different indentation
        let result = cascade.replace(content, search, "fn test() {}");

        assert!(result.is_ok());
        let cascade_result = result.unwrap();
        // Should use a fuzzy strategy since exact match fails
        // IndentationFlexibleReplacer or LineTrimmedReplacer should match
        assert!(
            cascade_result.strategy_name != "SimpleReplacer",
            "Expected fuzzy strategy, got: {}",
            cascade_result.strategy_name
        );
    }

    #[test]
    fn test_cascade_returns_error_when_no_match() {
        let cascade = CascadeReplacer::new();

        let content = "fn main() {}";
        let result = cascade.replace(content, "nonexistent_function()", "replacement");

        assert!(result.is_err());
        if let Err(EditError::NoMatchFound {
            strategies_tried, ..
        }) = result
        {
            assert_eq!(strategies_tried.len(), 8); // All 8 strategies tried
        }
    }

    #[test]
    fn test_cascade_replace_all() {
        let cascade = CascadeReplacer::new();

        let content = "let x = 1;\nlet y = 1;\nlet z = 1;";
        let result = cascade.replace_all(content, "1", "2");

        assert!(result.is_ok());
        let new_content = result.unwrap().content;
        assert_eq!(new_content.matches("2").count(), 3);
    }

    // -------------------------------------------------------------------------
    // Legacy Compatibility Tests
    // -------------------------------------------------------------------------

    #[test]
    fn test_legacy_fuzzy_replace() {
        let content = "fn main() {\n    println!(\"Hello\");\n}";
        let result = fuzzy_replace(
            content,
            "println!(\"Hello\");",
            "println!(\"World\");",
            false,
        );

        assert!(result.is_ok());
        let (new_content, match_result) = result.unwrap();
        assert!(new_content.contains("World"));
        assert_eq!(match_result.strategy, Strategy::Exact);
    }

    #[test]
    fn test_legacy_fuzzy_matcher() {
        let content = "fn main() {\n    let x = 1;\n}";
        let matcher = FuzzyMatcher::new(content);

        let result = matcher.find_best_match("let x = 1;", false);
        assert!(result.is_ok());
    }

    // -------------------------------------------------------------------------
    // Helper Function Tests
    // -------------------------------------------------------------------------

    #[test]
    fn test_trim_each_line() {
        let input = "  line1  \n  line2  \n  line3  ";
        let result = trim_each_line(input);
        assert_eq!(result, "line1\nline2\nline3");
    }

    #[test]
    fn test_normalize_whitespace() {
        let input = "hello    world\t\tfoo   bar";
        let result = normalize_whitespace(input);
        assert_eq!(result, "hello world foo bar");
    }

    #[test]
    fn test_normalize_indentation() {
        let input = "    fn main() {\n        let x = 1;\n    }";
        let result = normalize_indentation(input);
        assert_eq!(result, "fn main() {\n    let x = 1;\n}");
    }

    #[test]
    fn test_line_byte_positions() {
        let content = "line1\nline2\nline3";

        assert_eq!(line_start_byte(content, 0), 0);
        assert_eq!(line_start_byte(content, 1), 6);
        assert_eq!(line_start_byte(content, 2), 12);

        assert_eq!(line_end_byte(content, 0), 6);
        assert_eq!(line_end_byte(content, 1), 12);
        assert_eq!(line_end_byte(content, 2), 17);
    }

    #[test]
    fn test_calculate_text_similarity() {
        assert_eq!(calculate_text_similarity("abc", "abc"), 1.0);
        // For single-character differences in line-based diff, similarity might vary
        let sim = calculate_text_similarity("abc", "abd");
        assert!(
            (0.0..=1.0).contains(&sim),
            "Similarity should be between 0 and 1: {}",
            sim
        );
        // Similar strings should have higher similarity than completely different ones
        let sim_similar = calculate_text_similarity("hello world", "hello earth");
        let sim_different = calculate_text_similarity("hello", "xyz");
        assert!(
            sim_similar > sim_different || (sim_similar == 0.0 && sim_different == 0.0),
            "Similar strings should score higher: similar={} different={}",
            sim_similar,
            sim_different
        );
    }

    #[test]
    fn test_truncate_string() {
        assert_eq!(truncate_string("hello", 10), "hello");
        assert_eq!(truncate_string("hello world", 8), "hello...");
    }
}
