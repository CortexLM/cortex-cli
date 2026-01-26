//! Thread types for the Cortex thread manager.

use std::time::Instant;

use uuid::Uuid;

use crate::Session;

/// A unique identifier for a conversation thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ThreadId(pub Uuid);

impl ThreadId {
    /// Create a new random thread ID.
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    /// Get the inner UUID value.
    pub fn inner(&self) -> Uuid {
        self.0
    }
}

impl Default for ThreadId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for ThreadId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<Uuid> for ThreadId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

/// Represents a single conversation thread.
///
/// A thread contains a session and tracks its lifecycle, including
/// creation time and optional parent thread for forked conversations.
pub struct CortexThread {
    /// Unique identifier for this thread.
    pub id: ThreadId,
    /// The session associated with this thread.
    pub session: Session,
    /// When this thread was created.
    pub created_at: Instant,
    /// Parent thread ID if this was forked from another thread.
    pub parent_id: Option<ThreadId>,
}

impl CortexThread {
    /// Create a new thread with the given session.
    pub fn new(session: Session) -> Self {
        Self {
            id: ThreadId::new(),
            session,
            created_at: Instant::now(),
            parent_id: None,
        }
    }

    /// Create a new thread with a specific ID.
    pub fn with_id(id: ThreadId, session: Session) -> Self {
        Self {
            id,
            session,
            created_at: Instant::now(),
            parent_id: None,
        }
    }

    /// Create a forked thread from a parent.
    pub fn forked(session: Session, parent_id: ThreadId) -> Self {
        Self {
            id: ThreadId::new(),
            session,
            created_at: Instant::now(),
            parent_id: Some(parent_id),
        }
    }

    /// Check if this thread was forked from another.
    pub fn is_forked(&self) -> bool {
        self.parent_id.is_some()
    }

    /// Get the thread's age since creation.
    pub fn age(&self) -> std::time::Duration {
        self.created_at.elapsed()
    }
}
