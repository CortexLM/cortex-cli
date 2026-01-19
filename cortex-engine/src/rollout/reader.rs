//! Rollout file reader.

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use cortex_protocol::EventMsg;
use serde::Deserialize;

use crate::error::Result;

/// Entry from a rollout file.
#[derive(Debug, Clone, Deserialize)]
pub struct RolloutEntry {
    pub timestamp: String,
    #[serde(flatten)]
    pub item: RolloutItem,
}

/// Rollout item types.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum RolloutItem {
    SessionMeta(SessionMetaEntry),
    EventMsg(EventMsg),
    ResponseItem(serde_json::Value),
    Compacted(serde_json::Value),
    TurnContext(serde_json::Value),
}

/// Session metadata from rollout.
#[derive(Debug, Clone, Deserialize)]
pub struct SessionMetaEntry {
    pub id: String,
    pub parent_id: Option<String>,
    pub fork_point: Option<String>,
    pub timestamp: String,
    pub cwd: String,
    pub model: Option<String>,
    pub cli_version: Option<String>,
    pub instructions: Option<String>,
}

/// Read a rollout file.
pub fn read_rollout(path: &Path) -> Result<Vec<RolloutEntry>> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let mut entries = Vec::new();

    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }

        match serde_json::from_str::<RolloutEntry>(&line) {
            Ok(entry) => entries.push(entry),
            Err(e) => {
                tracing::warn!("Failed to parse rollout entry: {}", e);
                continue;
            }
        }
    }

    Ok(entries)
}

/// Get event messages from rollout entries.
pub fn get_events(entries: &[RolloutEntry]) -> Vec<EventMsg> {
    entries
        .iter()
        .filter_map(|e| match &e.item {
            RolloutItem::EventMsg(msg) => Some(msg.clone()),
            _ => None,
        })
        .collect()
}

/// Get session metadata from rollout entries.
pub fn get_session_meta(entries: &[RolloutEntry]) -> Option<&SessionMetaEntry> {
    entries.iter().find_map(|e| match &e.item {
        RolloutItem::SessionMeta(meta) => Some(meta),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_read_rollout() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            r#"{{"timestamp":"2024-01-01T00:00:00Z","type":"session_meta","payload":{{"id":"test","timestamp":"2024-01-01T00:00:00Z","cwd":"/tmp"}}}}"#
        )
        .unwrap();
        writeln!(
            file,
            r#"{{"timestamp":"2024-01-01T00:00:01Z","type":"event_msg","payload":{{"type":"task_started","model_context_window":128000}}}}"#
        )
        .unwrap();

        let entries = read_rollout(file.path()).unwrap();
        assert_eq!(entries.len(), 2);
    }
}
