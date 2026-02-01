//! Tauri commands for LSP management
//!
//! This module provides the Tauri command handlers for starting/stopping
//! language servers and making LSP requests from the frontend.
//!
//! Supports multi-provider LSP (like VS Code) where multiple language servers
//! can handle the same language, with results merged from all providers.

pub mod actions;
pub mod code_lens;
pub mod completion;
pub mod document;
pub mod events;
pub mod features;
pub mod formatting;
pub mod multi_provider;
pub mod navigation;
pub mod semantic_tokens;
pub mod server;
pub mod state;
pub mod symbols;

// Re-export the LspState for external use
pub use state::LspState;

// Re-export the event setup function
pub use events::setup_lsp_events;

// Re-export types from features module
pub use features::{
    Color, ColorInformation, ColorPresentation, DocumentHighlight, DocumentHighlightKind,
    DocumentLink, FoldingRange, FoldingRangeKind, InlayHint, InlayHintKind, InlayHintLabelPart,
    LinkedEditingRanges, SelectionRange,
};

// Re-export all Tauri commands for registration

// Server lifecycle commands
pub use server::{
    lsp_clear_logs, lsp_get_logs, lsp_get_server_info, lsp_get_servers_for_language,
    lsp_list_servers, lsp_restart, lsp_start_server, lsp_stop_all_servers, lsp_stop_server,
};

// Document notification commands
pub use document::{lsp_did_change, lsp_did_close, lsp_did_open, lsp_did_save};

// Navigation commands
pub use navigation::{
    lsp_definition, lsp_hover, lsp_implementation, lsp_references, lsp_type_definition,
};

// Completion commands
pub use completion::lsp_completion;

// Code action commands
pub use actions::{lsp_code_action, lsp_execute_command, lsp_rename, lsp_signature_help};

// Formatting commands
pub use formatting::{lsp_format, lsp_format_range};

// Multi-provider commands
pub use multi_provider::{
    lsp_multi_code_action, lsp_multi_completion, lsp_multi_definition, lsp_multi_hover,
    lsp_multi_implementation, lsp_multi_references, lsp_multi_type_definition,
};

// CodeLens commands
pub use code_lens::{lsp_code_lens, lsp_code_lens_resolve, lsp_multi_code_lens};

// Semantic tokens commands
pub use semantic_tokens::{lsp_multi_semantic_tokens, lsp_semantic_tokens};

// Document symbols command
pub use symbols::lsp_document_symbols;

// Feature commands (highlights, links, selection, colors, folding, linked editing, inlay hints)
pub use features::{
    lsp_color_presentations, lsp_document_colors, lsp_document_highlights, lsp_document_links,
    lsp_folding_ranges, lsp_inlay_hints, lsp_linked_editing_ranges,
    lsp_multi_document_highlights, lsp_multi_document_links, lsp_multi_folding_ranges,
    lsp_multi_inlay_hints, lsp_selection_ranges,
};
