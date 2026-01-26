//! Terminal output streaming to WebSocket clients.

use std::sync::Arc;
use tokio::sync::broadcast;
use tracing::{debug, error, info};

use crate::websocket::WsMessage;
use cortex_engine::tools::handlers::get_terminal_manager;

/// Start terminal output streaming.
/// Returns a task handle that should be awaited or aborted on shutdown.
pub fn start_terminal_streaming(
    broadcast_tx: broadcast::Sender<WsMessage>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        info!("Starting terminal output streaming");

        // Get the terminal manager and take its output receiver
        let manager = get_terminal_manager();
        let mut rx = {
            let manager = manager.read().await;
            match manager.take_output_receiver().await {
                Some(rx) => rx,
                None => {
                    error!("Terminal output receiver already taken");
                    return;
                }
            }
        };

        // Forward terminal output to WebSocket broadcast
        while let Some(output) = rx.recv().await {
            debug!(
                terminal_id = %output.terminal_id,
                stream = %output.stream,
                "Terminal output received"
            );

            let msg = WsMessage::TerminalOutput {
                terminal_id: output.terminal_id,
                timestamp: output.timestamp,
                content: output.content,
                stream: output.stream,
            };

            if broadcast_tx.send(msg).is_err() {
                // No receivers, but that's okay - clients may connect later
            }
        }

        info!("Terminal output streaming ended");
    })
}

/// Broadcast a terminal created event.
pub fn broadcast_terminal_created(
    broadcast_tx: &broadcast::Sender<WsMessage>,
    terminal_id: String,
    name: String,
    cwd: String,
) {
    let msg = WsMessage::TerminalCreated {
        terminal_id,
        name,
        cwd,
    };
    let _ = broadcast_tx.send(msg);
}

/// Broadcast a terminal status change event.
pub fn broadcast_terminal_status(
    broadcast_tx: &broadcast::Sender<WsMessage>,
    terminal_id: String,
    status: String,
    exit_code: Option<i32>,
) {
    let msg = WsMessage::TerminalStatus {
        terminal_id,
        status,
        exit_code,
    };
    let _ = broadcast_tx.send(msg);
}

/// Broadcast terminal list.
pub fn broadcast_terminal_list(
    broadcast_tx: &broadcast::Sender<WsMessage>,
    terminals: Vec<serde_json::Value>,
) {
    let msg = WsMessage::TerminalList { terminals };
    let _ = broadcast_tx.send(msg);
}
