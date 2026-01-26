//! String and path sanitization utilities

/// Check if a character is a BiDi (bidirectional) control character.
///
/// BiDi control characters can cause text to be displayed in a different order
/// than it logically appears, which can be exploited for terminal spoofing attacks.
///
/// This function detects:
/// - U+200E: Left-to-Right Mark (LRM)
/// - U+200F: Right-to-Left Mark (RLM)
/// - U+202A: Left-to-Right Embedding (LRE)
/// - U+202B: Right-to-Left Embedding (RLE)
/// - U+202C: Pop Directional Formatting (PDF)
/// - U+202D: Left-to-Right Override (LRO)
/// - U+202E: Right-to-Left Override (RLO)
/// - U+2066: Left-to-Right Isolate (LRI)
/// - U+2067: Right-to-Left Isolate (RLI)
/// - U+2068: First Strong Isolate (FSI)
/// - U+2069: Pop Directional Isolate (PDI)
/// - U+061C: Arabic Letter Mark (ALM)
#[inline]
pub fn is_bidi_control_char(c: char) -> bool {
    matches!(
        c,
        '\u{200E}'  // LRM
        | '\u{200F}' // RLM
        | '\u{202A}' // LRE
        | '\u{202B}' // RLE
        | '\u{202C}' // PDF
        | '\u{202D}' // LRO
        | '\u{202E}' // RLO
        | '\u{2066}' // LRI
        | '\u{2067}' // RLI
        | '\u{2068}' // FSI
        | '\u{2069}' // PDI
        | '\u{061C}' // ALM
    )
}

/// Sanitize a string by removing BiDi (bidirectional) control characters.
///
/// BiDi control characters can manipulate text display order in terminals,
/// potentially enabling spoofing attacks where displayed text differs from
/// the logical character sequence.
///
/// # Example
///
/// ```
/// use cortex_common::sanitize::sanitize_bidi;
///
/// let malicious = "Say: \u{202E}desrever\u{202C} text";
/// let sanitized = sanitize_bidi(malicious);
/// assert_eq!(sanitized, "Say: desrever text");
/// ```
pub fn sanitize_bidi(input: &str) -> String {
    input
        .chars()
        .filter(|c| !is_bidi_control_char(*c))
        .collect()
}

/// Sanitize a filename by removing/replacing unsafe characters
pub fn sanitize_filename(filename: &str) -> String {
    filename
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect()
}

/// Sanitize input for shell commands (escape special chars)
pub fn sanitize_for_shell(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "\\$")
        .replace('`', "\\`")
}

/// Sanitize a path component
pub fn sanitize_path_component(component: &str) -> String {
    sanitize_filename(component)
        .replace("..", "_")
        .trim_matches('.')
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_filename() {
        assert_eq!(sanitize_filename("normal.txt"), "normal.txt");
        assert_eq!(sanitize_filename("file/name"), "file_name");
        assert_eq!(sanitize_filename("file\\name"), "file_name");
        assert_eq!(sanitize_filename("file:name"), "file_name");
        assert_eq!(sanitize_filename("file*name"), "file_name");
        assert_eq!(sanitize_filename("file?name"), "file_name");
        assert_eq!(sanitize_filename("file\"name"), "file_name");
        assert_eq!(sanitize_filename("file<name"), "file_name");
        assert_eq!(sanitize_filename("file>name"), "file_name");
        assert_eq!(sanitize_filename("file|name"), "file_name");
    }

    #[test]
    fn test_sanitize_for_shell() {
        assert_eq!(sanitize_for_shell("normal"), "normal");
        assert_eq!(sanitize_for_shell("with\\slash"), "with\\\\slash");
        assert_eq!(sanitize_for_shell("with\"quote"), "with\\\"quote");
        assert_eq!(sanitize_for_shell("with$var"), "with\\$var");
        assert_eq!(sanitize_for_shell("with`cmd`"), "with\\`cmd\\`");
    }

    #[test]
    fn test_sanitize_path_component() {
        assert_eq!(sanitize_path_component("normal"), "normal");
        assert_eq!(sanitize_path_component("..hidden"), "_hidden");
        assert_eq!(sanitize_path_component(".dotfile"), "dotfile");
        assert_eq!(sanitize_path_component("file..ext"), "file_ext");
    }

    #[test]
    fn test_is_bidi_control_char() {
        // BiDi control characters should be detected
        assert!(is_bidi_control_char('\u{200E}')); // LRM
        assert!(is_bidi_control_char('\u{200F}')); // RLM
        assert!(is_bidi_control_char('\u{202A}')); // LRE
        assert!(is_bidi_control_char('\u{202B}')); // RLE
        assert!(is_bidi_control_char('\u{202C}')); // PDF
        assert!(is_bidi_control_char('\u{202D}')); // LRO
        assert!(is_bidi_control_char('\u{202E}')); // RLO
        assert!(is_bidi_control_char('\u{2066}')); // LRI
        assert!(is_bidi_control_char('\u{2067}')); // RLI
        assert!(is_bidi_control_char('\u{2068}')); // FSI
        assert!(is_bidi_control_char('\u{2069}')); // PDI
        assert!(is_bidi_control_char('\u{061C}')); // ALM

        // Regular characters should not be detected
        assert!(!is_bidi_control_char('a'));
        assert!(!is_bidi_control_char('Z'));
        assert!(!is_bidi_control_char(' '));
        assert!(!is_bidi_control_char('\n'));
        assert!(!is_bidi_control_char('中'));
    }

    #[test]
    fn test_sanitize_bidi() {
        // Clean text should pass through unchanged
        assert_eq!(sanitize_bidi("Hello, world!"), "Hello, world!");
        assert_eq!(sanitize_bidi(""), "");
        assert_eq!(sanitize_bidi("Line 1\nLine 2"), "Line 1\nLine 2");

        // RLO/PDF (Right-to-Left Override) attack should be sanitized
        assert_eq!(
            sanitize_bidi("Say: \u{202E}desrever\u{202C} text"),
            "Say: desrever text"
        );

        // LRO attack should be sanitized
        assert_eq!(
            sanitize_bidi("File: \u{202D}txt.exe\u{202C}"),
            "File: txt.exe"
        );

        // Multiple BiDi characters
        assert_eq!(
            sanitize_bidi("\u{200E}\u{200F}\u{202A}test\u{202B}\u{202C}"),
            "test"
        );

        // Isolate characters (newer BiDi controls)
        assert_eq!(
            sanitize_bidi("start\u{2066}isolated\u{2069}end"),
            "startisolatedend"
        );
    }
}
