//! File watcher for monitoring /workspace changes and notifying clients.

use notify::{Config, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::Path;
use std::time::Duration;
use tokio::sync::broadcast;
use tracing::{debug, error, info};

/// File change event sent to clients.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FileChangeEvent {
    /// Type of change: "create", "modify", "delete", "rename"
    #[serde(rename = "type")]
    pub change_type: String,
    /// Path that changed
    pub path: String,
    /// Timestamp of the change
    pub timestamp: String,
}

/// File watcher that monitors /workspace and broadcasts changes.
pub struct FileWatcher {
    /// Broadcast sender for file change events
    sender: broadcast::Sender<FileChangeEvent>,
    /// Watch handle (kept alive)
    _watcher: Option<RecommendedWatcher>,
}

impl FileWatcher {
    /// Create a new file watcher for the given path.
    pub fn new(watch_path: &str) -> Self {
        let (sender, _) = broadcast::channel(100);

        let tx = sender.clone();
        let path = watch_path.to_string();

        // Create debounced watcher
        let watcher = match Self::create_watcher(tx, &path) {
            Ok(w) => Some(w),
            Err(e) => {
                error!("Failed to create file watcher: {}", e);
                None
            }
        };

        Self {
            sender,
            _watcher: watcher,
        }
    }

    fn create_watcher(
        tx: broadcast::Sender<FileChangeEvent>,
        watch_path: &str,
    ) -> Result<RecommendedWatcher, notify::Error> {
        let path = watch_path.to_string();

        let mut watcher = RecommendedWatcher::new(
            move |res: Result<notify::Event, notify::Error>| {
                match res {
                    Ok(event) => {
                        let change_type = match event.kind {
                            notify::EventKind::Create(_) => "create",
                            notify::EventKind::Modify(_) => "modify",
                            notify::EventKind::Remove(_) => "delete",
                            notify::EventKind::Any => return,
                            notify::EventKind::Access(_) => return,
                            notify::EventKind::Other => return,
                        };

                        for path in event.paths {
                            let path_str = path.to_string_lossy().to_string();

                            // Skip hidden files and common noise
                            if path_str.contains("/.")
                                || path_str.contains("/node_modules/")
                                || path_str.contains("/__pycache__/")
                                || path_str.ends_with(".swp")
                                || path_str.ends_with("~")
                            {
                                continue;
                            }

                            debug!("File change detected: {} - {}", change_type, path_str);

                            let event = FileChangeEvent {
                                change_type: change_type.to_string(),
                                path: path_str,
                                timestamp: chrono::Utc::now().to_rfc3339(),
                            };

                            let _ = tx.send(event);
                        }
                    }
                    Err(e) => {
                        error!("File watch error: {}", e);
                    }
                }
            },
            Config::default().with_poll_interval(Duration::from_secs(1)),
        )?;

        // Start watching
        let watch_path = Path::new(&path);
        if watch_path.exists() {
            watcher.watch(watch_path, RecursiveMode::Recursive)?;
            info!("File watcher started for: {}", path);
        } else {
            info!("Watch path does not exist yet: {}", path);
        }

        Ok(watcher)
    }

    /// Subscribe to file change events.
    pub fn subscribe(&self) -> broadcast::Receiver<FileChangeEvent> {
        self.sender.subscribe()
    }

    /// Get a clone of the sender for sharing.
    pub fn sender(&self) -> broadcast::Sender<FileChangeEvent> {
        self.sender.clone()
    }
}

impl Default for FileWatcher {
    fn default() -> Self {
        Self::new("/workspace")
    }
}
