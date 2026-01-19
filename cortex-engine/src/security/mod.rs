//! Security module - SSRF protection, URL validation, and path safety.
//!
//! Provides comprehensive protection against:
//! - Server-Side Request Forgery (SSRF) attacks via URL validation
//! - Path traversal attacks via path validation utilities

pub mod path_safety;
pub mod ssrf;

pub use ssrf::{
    SsrfConfig, SsrfError, SsrfProtection, SsrfResult, is_safe_url, validate_url_for_fetch,
};

pub use path_safety::{
    PathValidationError, PathValidationOptions, PathValidationResult, contains_traversal,
    normalize_path, resolve_and_validate_path, sanitize_filename, validate_path_within_any_root,
    validate_path_within_any_root_with_options, validate_path_within_root,
    validate_path_within_root_with_options, validate_zip_entry_path,
};
