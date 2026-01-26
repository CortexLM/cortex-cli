//! String and path sanitization utilities

use std::path::{Path, PathBuf};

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
}
