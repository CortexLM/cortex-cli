//! LSP (Language Server Protocol) integration for Cortex
//!
//! This module provides a full LSP client implementation that can:
//! - Start/stop language servers
//! - Handle document synchronization (didOpen, didChange, didSave)
//! - Request completions, hover info, definitions, references
//! - Receive and process diagnostics

pub mod client;
pub mod commands;
pub mod types;

pub use client::LspClient;
pub use types::*;

// Re-export all Tauri commands from the commands module
pub use commands::{
    // State
    LspState,
    // Event setup
    setup_lsp_events,
    // Types from features
    Color, ColorInformation, ColorPresentation, DocumentHighlight, DocumentHighlightKind,
    DocumentLink, FoldingRange, FoldingRangeKind, InlayHint, InlayHintKind, InlayHintLabelPart,
    LinkedEditingRanges, SelectionRange,
    // Server lifecycle commands
    lsp_start_server, lsp_stop_server, lsp_stop_all_servers, lsp_list_servers,
    lsp_get_server_info, lsp_restart, lsp_get_logs, lsp_clear_logs, lsp_get_servers_for_language,
    // Document notification commands
    lsp_did_open, lsp_did_change, lsp_did_save, lsp_did_close,
    // Navigation commands
    lsp_hover, lsp_definition, lsp_references, lsp_type_definition, lsp_implementation,
    // Completion commands
    lsp_completion,
    // Code action commands
    lsp_signature_help, lsp_rename, lsp_code_action, lsp_execute_command,
    // Formatting commands
    lsp_format, lsp_format_range,
    // Document symbols command
    lsp_document_symbols,
    // Multi-provider commands
    lsp_multi_completion, lsp_multi_hover, lsp_multi_definition, lsp_multi_references,
    lsp_multi_type_definition, lsp_multi_implementation, lsp_multi_code_action,
    // CodeLens commands
    lsp_code_lens, lsp_multi_code_lens, lsp_code_lens_resolve,
    // Semantic tokens commands
    lsp_semantic_tokens, lsp_multi_semantic_tokens,
    // Feature commands
    lsp_document_highlights, lsp_multi_document_highlights,
    lsp_document_links, lsp_multi_document_links,
    lsp_selection_ranges,
    lsp_document_colors, lsp_color_presentations,
    lsp_folding_ranges, lsp_multi_folding_ranges,
    lsp_linked_editing_ranges,
    lsp_inlay_hints, lsp_multi_inlay_hints,
};
