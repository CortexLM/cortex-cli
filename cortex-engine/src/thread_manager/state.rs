//! Thread manager state and event handling.

use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::{RwLock, broadcast};

use crate::client::Message;
use crate::config::Config;
use crate::error::{CortexError, Result};

use super::thread::{CortexThread, ThreadId};

/// Events emitted by the thread manager.
#[derive(Debug, Clone)]
pub enum ThreadEvent {
    /// A new thread was created.
    Created {
        /// The ID of the newly created thread.
        id: ThreadId,
    },
    /// The active thread was switched.
    Switched {
        /// The previous active thread (if any).
        from: Option<ThreadId>,
        /// The new active thread.
        to: ThreadId,
    },
    /// A thread was forked from another.
    Forked {
        /// The parent thread ID.
        parent: ThreadId,
        /// The new child thread ID.
        child: ThreadId,
    },
    /// A thread was closed.
    Closed {
        /// The ID of the closed thread.
        id: ThreadId,
    },
    /// A message was added to a thread.
    Message {
        /// The thread that received the message.
        thread_id: ThreadId,
        /// The message that was added.
        message: Message,
    },
}

/// Internal state for the thread manager.
pub struct ThreadManagerState {
    /// All managed threads, indexed by ID.
    threads: HashMap<ThreadId, CortexThread>,
    /// The currently active thread.
    active_thread: Option<ThreadId>,
}

impl ThreadManagerState {
    /// Create a new empty state.
    pub fn new() -> Self {
        Self {
            threads: HashMap::new(),
            active_thread: None,
        }
    }

    /// Get the active thread ID.
    pub fn active_thread(&self) -> Option<ThreadId> {
        self.active_thread
    }

    /// Set the active thread.
    pub fn set_active(&mut self, id: Option<ThreadId>) {
        self.active_thread = id;
    }

    /// Insert a thread into the state.
    pub fn insert(&mut self, thread: CortexThread) {
        self.threads.insert(thread.id, thread);
    }

    /// Remove a thread from the state.
    pub fn remove(&mut self, id: &ThreadId) -> Option<CortexThread> {
        if self.active_thread == Some(*id) {
            self.active_thread = None;
        }
        self.threads.remove(id)
    }

    /// Get a thread by ID.
    pub fn get(&self, id: &ThreadId) -> Option<&CortexThread> {
        self.threads.get(id)
    }

    /// Get a mutable reference to a thread by ID.
    pub fn get_mut(&mut self, id: &ThreadId) -> Option<&mut CortexThread> {
        self.threads.get_mut(id)
    }

    /// List all thread IDs.
    pub fn list_ids(&self) -> Vec<ThreadId> {
        self.threads.keys().copied().collect()
    }

    /// Get the number of threads.
    pub fn len(&self) -> usize {
        self.threads.len()
    }

    /// Check if there are no threads.
    pub fn is_empty(&self) -> bool {
        self.threads.is_empty()
    }
}

impl Default for ThreadManagerState {
    fn default() -> Self {
        Self::new()
    }
}

/// Broadcast channel capacity for thread events.
const THREAD_EVENT_CHANNEL_CAPACITY: usize = 256;

/// Manages multiple conversation threads.
///
/// The thread manager provides:
/// - Creating new threads
/// - Forking existing threads
/// - Switching between threads
/// - Closing threads
/// - Event broadcasting for thread lifecycle changes
pub struct ThreadManager {
    /// Thread state protected by RwLock.
    state: Arc<RwLock<ThreadManagerState>>,
    /// Broadcast sender for thread events.
    broadcast_tx: broadcast::Sender<ThreadEvent>,
    /// Configuration (swappable at runtime).
    config: Arc<RwLock<Config>>,
}

impl ThreadManager {
    /// Create a new thread manager with the given configuration.
    pub fn new(config: Config) -> Self {
        let (broadcast_tx, _) = broadcast::channel(THREAD_EVENT_CHANNEL_CAPACITY);
        Self {
            state: Arc::new(RwLock::new(ThreadManagerState::new())),
            broadcast_tx,
            config: Arc::new(RwLock::new(config)),
        }
    }

    /// Create a new thread with the given session and return its ID.
    pub async fn create_thread(&self, session: crate::Session) -> Result<ThreadId> {
        let thread = CortexThread::new(session);
        let id = thread.id;

        {
            let mut state = self.state.write().await;
            state.insert(thread);

            // If this is the first thread, make it active
            if state.active_thread().is_none() {
                state.set_active(Some(id));
            }
        }

        // Broadcast the creation event
        let _ = self.broadcast_tx.send(ThreadEvent::Created { id });

        Ok(id)
    }

    /// Fork an existing thread, creating a new thread with a cloned session.
    ///
    /// The caller must provide a cloned/forked session since Session cloning
    /// requires specific initialization logic.
    pub async fn fork_thread(
        &self,
        parent_id: ThreadId,
        forked_session: crate::Session,
    ) -> Result<ThreadId> {
        // Verify parent exists
        {
            let state = self.state.read().await;
            if state.get(&parent_id).is_none() {
                return Err(CortexError::invalid_input(format!(
                    "Thread not found: {}",
                    parent_id
                )));
            }
        }

        let forked_thread = CortexThread::forked(forked_session, parent_id);
        let child_id = forked_thread.id;

        {
            let mut state = self.state.write().await;
            state.insert(forked_thread);
        }

        // Broadcast the fork event
        let _ = self.broadcast_tx.send(ThreadEvent::Forked {
            parent: parent_id,
            child: child_id,
        });

        Ok(child_id)
    }

    /// Switch to a different thread.
    pub async fn switch_to(&self, id: ThreadId) -> Result<()> {
        let (from, to) = {
            let mut state = self.state.write().await;

            // Verify the thread exists
            if state.get(&id).is_none() {
                return Err(CortexError::invalid_input(format!(
                    "Thread not found: {}",
                    id
                )));
            }

            let from = state.active_thread();
            state.set_active(Some(id));
            (from, id)
        };

        // Broadcast the switch event
        let _ = self.broadcast_tx.send(ThreadEvent::Switched { from, to });

        Ok(())
    }

    /// Close a thread and remove it from the manager.
    pub async fn close_thread(&self, id: ThreadId) -> Result<()> {
        {
            let mut state = self.state.write().await;
            if state.remove(&id).is_none() {
                return Err(CortexError::invalid_input(format!(
                    "Thread not found: {}",
                    id
                )));
            }
        }

        // Broadcast the close event
        let _ = self.broadcast_tx.send(ThreadEvent::Closed { id });

        Ok(())
    }

    /// Subscribe to thread events.
    pub fn subscribe(&self) -> broadcast::Receiver<ThreadEvent> {
        self.broadcast_tx.subscribe()
    }

    /// Get a thread by ID.
    pub async fn get_thread(&self, id: ThreadId) -> Option<ThreadId> {
        let state = self.state.read().await;
        state.get(&id).map(|t| t.id)
    }

    /// List all thread IDs.
    pub async fn list_threads(&self) -> Vec<ThreadId> {
        let state = self.state.read().await;
        state.list_ids()
    }

    /// Get the currently active thread ID.
    pub async fn active_thread(&self) -> Option<ThreadId> {
        let state = self.state.read().await;
        state.active_thread()
    }

    /// Get a clone of the current configuration.
    pub async fn config(&self) -> Config {
        self.config.read().await.clone()
    }

    /// Update the configuration.
    pub async fn update_config(&self, config: Config) {
        *self.config.write().await = config;
    }

    /// Get the number of threads.
    pub async fn thread_count(&self) -> usize {
        let state = self.state.read().await;
        state.len()
    }
}
