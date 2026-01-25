//! Cortex GUI - Tauri Application Library
//!
//! This module provides the core application setup and command handlers
//! for the Cortex GUI desktop application. It integrates with the cortex
//! engine to provide AI-powered development assistance.

pub mod bridge;
pub mod commands;
pub mod error;
pub mod state;

use state::AppState;
use tauri::Manager;
use tracing::info;

/// Builds and configures the Tauri application.
///
/// # Setup
///
/// The application is configured with:
/// - File system plugin for file operations
/// - Shell plugin for command execution
/// - Custom command handlers for session management
/// - Event streaming from cortex engine to frontend
///
/// # Errors
///
/// Returns an error if the application fails to build or configure plugins.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    tauri::Builder::default()
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::session::create_session,
            commands::session::list_sessions,
            commands::session::get_session,
            commands::session::delete_session,
            commands::session::fork_session,
            commands::session::resume_session,
            commands::session::get_session_timeline,
            commands::message::submit_message,
            commands::message::interrupt_session,
            commands::tools::approve_tool,
            commands::tools::approve_tool_extended,
            commands::tools::approve_patch,
            commands::submit::submit,
            commands::context::undo_turn,
            commands::context::redo_turn,
            commands::context::compact_context,
            commands::config::update_session_context,
            commands::config::switch_agent,
            commands::config::list_available_models,
            commands::config::list_available_agents,
            commands::git::get_git_status,
            commands::git::list_checkpoints,
            commands::git::restore_checkpoint,
            commands::git::create_checkpoint,
            commands::git::push_changes,
            commands::git::stage_files,
            commands::git::unstage_files,
            commands::git::create_commit,
            commands::mcp::list_mcp_servers,
            commands::mcp::reload_mcp_servers,
            commands::mcp::enable_mcp_server,
            commands::mcp::disable_mcp_server,
            commands::share::share_session,
            commands::share::unshare_session,
            commands::share::export_session,
            commands::share::import_session,
            commands::plan::toggle_plan_mode,
            commands::plan::get_plan_state,
            commands::plan::answer_plan_question,
            commands::plan::execute_plan,
            commands::files::list_project_files,
            commands::files::fuzzy_search_files,
            commands::github::list_github_repos,
            commands::github::list_github_prs,
            commands::github::list_github_issues,
            commands::github::create_github_pr,
            commands::github::get_pr_checks,
            commands::github::merge_github_pr,
            commands::github::update_github_pr,
            // DISABLED: cortex_engine::linear not available in cortex-cli
            // commands::linear::linear_auth_url,
            // commands::linear::linear_exchange_token,
            // commands::linear::linear_check_auth,
            // commands::linear::linear_logout,
            // commands::linear::linear_get_teams,
            // commands::linear::linear_get_issues,
            // commands::linear::linear_get_issue_details,
            // commands::linear::linear_create_session_from_issue,
            commands::terminal::execute_command,
            commands::terminal::execute_command_streaming,
            commands::terminal::get_default_shell,
            // DISABLED: cortex_engine::workspace_scripts not available in cortex-cli
            // commands::workspace_scripts::run_setup_script,
            // commands::workspace_scripts::run_dev_script,
            // commands::workspace_scripts::run_archive_script,
            // commands::workspace_scripts::check_scripts_exist,
        ])
        .setup(|app| {
            let app_state = app.state::<AppState>();

            info!(
                app_name = %app.package_info().name,
                version = %app.package_info().version,
                fabric_home = %app_state.fabric_home.display(),
                "Cortex GUI initialized"
            );

            if let Some(window) = app.get_webview_window("main") {
                app_state.set_initialized();

                info!(
                    window_label = %window.label(),
                    "Main window ready"
                );
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_create_app_state_uninitialized() {
        let state = AppState::new();
        assert!(!state.is_initialized());
    }

    #[test]
    fn should_mark_app_state_as_initialized() {
        let state = AppState::new();
        state.set_initialized();
        assert!(state.is_initialized());
    }

    #[test]
    fn should_track_zero_sessions_initially() {
        let state = AppState::new();
        assert_eq!(state.session_count(), 0);
    }
}
