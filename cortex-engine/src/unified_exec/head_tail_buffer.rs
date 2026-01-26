//! Head-Tail Buffer for Unified Exec System
//!
//! A capped buffer that preserves a stable prefix ("head") and suffix ("tail"),
//! dropping the middle once it exceeds the configured maximum.

use std::collections::VecDeque;

/// Default maximum bytes for the head-tail buffer.
pub const DEFAULT_HEAD_TAIL_MAX_BYTES: usize = 64 * 1024; // 64KB

/// Default head limit (bytes to preserve at the start).
pub const DEFAULT_HEAD_LIMIT: usize = 32 * 1024; // 32KB

/// Default tail limit (bytes to preserve at the end).
pub const DEFAULT_TAIL_LIMIT: usize = 32 * 1024; // 32KB

/// A capped buffer that preserves a stable prefix ("head") and suffix ("tail"),
/// dropping the middle once it exceeds the configured maximum.
///
/// The buffer is symmetric by default, meaning 50% of the capacity is allocated
/// to the head and 50% is allocated to the tail.
#[derive(Debug)]
pub struct HeadTailBuffer {
    /// Maximum total bytes to retain.
    max_bytes: usize,
    /// Budget for head bytes.
    head_budget: usize,
    /// Budget for tail bytes.
    tail_budget: usize,
    /// Head chunks (prefix).
    head: VecDeque<Vec<u8>>,
    /// Tail chunks (suffix).
    tail: VecDeque<Vec<u8>>,
    /// Current head bytes used.
    head_bytes: usize,
    /// Current tail bytes used.
    tail_bytes: usize,
    /// Total bytes that were dropped from the middle.
    omitted_bytes: usize,
}

impl Default for HeadTailBuffer {
    fn default() -> Self {
        Self::new(DEFAULT_HEAD_LIMIT, DEFAULT_TAIL_LIMIT)
    }
}

impl HeadTailBuffer {
    /// Create a new buffer with separate head and tail limits.
    pub fn new(head_limit: usize, tail_limit: usize) -> Self {
        Self {
            max_bytes: head_limit.saturating_add(tail_limit),
            head_budget: head_limit,
            tail_budget: tail_limit,
            head: VecDeque::new(),
            tail: VecDeque::new(),
            head_bytes: 0,
            tail_bytes: 0,
            omitted_bytes: 0,
        }
    }

    /// Create a new symmetric buffer with the given total size.
    ///
    /// Half the capacity is allocated to head, half to tail.
    pub fn symmetric(max_bytes: usize) -> Self {
        let head_budget = max_bytes / 2;
        let tail_budget = max_bytes.saturating_sub(head_budget);
        Self {
            max_bytes,
            head_budget,
            tail_budget,
            head: VecDeque::new(),
            tail: VecDeque::new(),
            head_bytes: 0,
            tail_bytes: 0,
            omitted_bytes: 0,
        }
    }

    /// Push data to the buffer.
    ///
    /// Bytes are first added to the head until the head budget is full;
    /// any remaining bytes are added to the tail, with older tail bytes
    /// being dropped to preserve the tail budget.
    pub fn push(&mut self, data: &[u8]) {
        self.push_chunk(data.to_vec());
    }

    /// Push a chunk of bytes to the buffer.
    pub fn push_chunk(&mut self, chunk: Vec<u8>) {
        if self.max_bytes == 0 {
            self.omitted_bytes = self.omitted_bytes.saturating_add(chunk.len());
            return;
        }

        // Fill the head budget first, then keep a capped tail.
        if self.head_bytes < self.head_budget {
            let remaining_head = self.head_budget.saturating_sub(self.head_bytes);

            if chunk.len() <= remaining_head {
                self.head_bytes = self.head_bytes.saturating_add(chunk.len());
                self.head.push_back(chunk);
                return;
            }

            // Split the chunk: part goes to head, remainder goes to tail.
            let (head_part, tail_part) = chunk.split_at(remaining_head);
            if !head_part.is_empty() {
                self.head_bytes = self.head_bytes.saturating_add(head_part.len());
                self.head.push_back(head_part.to_vec());
            }
            self.push_to_tail(tail_part.to_vec());
            return;
        }

        self.push_to_tail(chunk);
    }

    /// Get the content as a string.
    ///
    /// Invalid UTF-8 sequences are replaced with the replacement character.
    pub fn get_content(&self) -> String {
        String::from_utf8_lossy(&self.to_bytes()).to_string()
    }

    /// Get the total bytes seen (including omitted).
    pub fn total_bytes(&self) -> usize {
        self.head_bytes
            .saturating_add(self.tail_bytes)
            .saturating_add(self.omitted_bytes)
    }

    /// Check if any bytes were truncated (omitted from the middle).
    pub fn was_truncated(&self) -> bool {
        self.omitted_bytes > 0
    }

    /// Get the number of retained bytes (head + tail).
    pub fn retained_bytes(&self) -> usize {
        self.head_bytes.saturating_add(self.tail_bytes)
    }

    /// Get the number of omitted bytes.
    pub fn omitted_bytes(&self) -> usize {
        self.omitted_bytes
    }

    /// Get the head budget.
    pub fn head_budget(&self) -> usize {
        self.head_budget
    }

    /// Get the tail budget.
    pub fn tail_budget(&self) -> usize {
        self.tail_budget
    }

    /// Get the maximum bytes.
    pub fn max_bytes(&self) -> usize {
        self.max_bytes
    }

    /// Check if the buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.head_bytes == 0 && self.tail_bytes == 0
    }

    /// Return the retained output as a single byte vector.
    ///
    /// The output is formed by concatenating head chunks, then tail chunks.
    /// Omitted bytes are not represented in the returned value.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.retained_bytes());
        for chunk in self.head.iter() {
            out.extend_from_slice(chunk);
        }
        for chunk in self.tail.iter() {
            out.extend_from_slice(chunk);
        }
        out
    }

    /// Snapshot the retained output as a list of chunks.
    ///
    /// The returned chunks are ordered as: head chunks first, then tail chunks.
    pub fn snapshot_chunks(&self) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        out.extend(self.head.iter().cloned());
        out.extend(self.tail.iter().cloned());
        out
    }

    /// Drain all retained chunks from the buffer and reset its state.
    ///
    /// The drained chunks are returned in head-then-tail order.
    pub fn drain_chunks(&mut self) -> Vec<Vec<u8>> {
        let mut out: Vec<Vec<u8>> = self.head.drain(..).collect();
        out.extend(self.tail.drain(..));
        self.head_bytes = 0;
        self.tail_bytes = 0;
        self.omitted_bytes = 0;
        out
    }

    /// Clear the buffer entirely.
    pub fn clear(&mut self) {
        self.head.clear();
        self.tail.clear();
        self.head_bytes = 0;
        self.tail_bytes = 0;
        self.omitted_bytes = 0;
    }

    /// Get a truncation message if bytes were omitted.
    pub fn truncation_message(&self) -> Option<String> {
        if self.omitted_bytes > 0 {
            Some(format!(
                "\n[... {} bytes omitted ...]\n",
                self.omitted_bytes
            ))
        } else {
            None
        }
    }

    /// Get the content with truncation indicator if needed.
    pub fn get_content_with_indicator(&self) -> String {
        if self.omitted_bytes == 0 {
            return self.get_content();
        }

        let head_content = String::from_utf8_lossy(&self.head_to_bytes()).to_string();
        let tail_content = String::from_utf8_lossy(&self.tail_to_bytes()).to_string();

        format!(
            "{}[... {} bytes omitted ...]{}",
            head_content, self.omitted_bytes, tail_content
        )
    }

    /// Get just the head bytes.
    fn head_to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.head_bytes);
        for chunk in self.head.iter() {
            out.extend_from_slice(chunk);
        }
        out
    }

    /// Get just the tail bytes.
    fn tail_to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.tail_bytes);
        for chunk in self.tail.iter() {
            out.extend_from_slice(chunk);
        }
        out
    }

    /// Push data to the tail, managing the tail budget.
    fn push_to_tail(&mut self, chunk: Vec<u8>) {
        if self.tail_budget == 0 {
            self.omitted_bytes = self.omitted_bytes.saturating_add(chunk.len());
            return;
        }

        if chunk.len() >= self.tail_budget {
            // This single chunk is larger than the whole tail budget.
            // Keep only the last tail_budget bytes and drop everything else.
            let start = chunk.len().saturating_sub(self.tail_budget);
            let kept = chunk[start..].to_vec();
            let dropped = chunk.len().saturating_sub(kept.len());

            self.omitted_bytes = self
                .omitted_bytes
                .saturating_add(self.tail_bytes)
                .saturating_add(dropped);
            self.tail.clear();
            self.tail_bytes = kept.len();
            self.tail.push_back(kept);
            return;
        }

        self.tail_bytes = self.tail_bytes.saturating_add(chunk.len());
        self.tail.push_back(chunk);
        self.trim_tail_to_budget();
    }

    /// Trim the tail to fit within the budget.
    fn trim_tail_to_budget(&mut self) {
        let mut excess = self.tail_bytes.saturating_sub(self.tail_budget);

        while excess > 0 {
            match self.tail.front_mut() {
                Some(front) if excess >= front.len() => {
                    excess -= front.len();
                    self.tail_bytes = self.tail_bytes.saturating_sub(front.len());
                    self.omitted_bytes = self.omitted_bytes.saturating_add(front.len());
                    self.tail.pop_front();
                }
                Some(front) => {
                    front.drain(..excess);
                    self.tail_bytes = self.tail_bytes.saturating_sub(excess);
                    self.omitted_bytes = self.omitted_bytes.saturating_add(excess);
                    break;
                }
                None => break,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_head_tail_buffer_new() {
        let buf = HeadTailBuffer::new(100, 100);
        assert_eq!(buf.max_bytes(), 200);
        assert_eq!(buf.head_budget(), 100);
        assert_eq!(buf.tail_budget(), 100);
        assert!(buf.is_empty());
    }

    #[test]
    fn test_head_tail_buffer_symmetric() {
        let buf = HeadTailBuffer::symmetric(10);
        assert_eq!(buf.max_bytes(), 10);
        assert_eq!(buf.head_budget(), 5);
        assert_eq!(buf.tail_budget(), 5);
    }

    #[test]
    fn test_push_within_head_budget() {
        let mut buf = HeadTailBuffer::symmetric(10);
        buf.push(b"hello");

        assert_eq!(buf.retained_bytes(), 5);
        assert_eq!(buf.omitted_bytes(), 0);
        assert_eq!(buf.get_content(), "hello");
    }

    #[test]
    fn test_push_fills_head_then_tail() {
        let mut buf = HeadTailBuffer::symmetric(10);

        // Fill the 5-byte head budget
        buf.push(b"01234");
        assert_eq!(buf.retained_bytes(), 5);

        // Fill the 5-byte tail budget
        buf.push(b"56789");
        assert_eq!(buf.retained_bytes(), 10);
        assert_eq!(buf.omitted_bytes(), 0);
        assert_eq!(buf.get_content(), "0123456789");
    }

    #[test]
    fn test_keeps_prefix_and_suffix_when_over_budget() {
        let mut buf = HeadTailBuffer::symmetric(10);

        buf.push(b"0123456789");
        assert_eq!(buf.omitted_bytes(), 0);

        // Exceeds max by 2; should keep head+tail and omit the middle
        buf.push(b"ab");
        assert!(buf.omitted_bytes() > 0);

        let rendered = buf.get_content();
        assert!(rendered.starts_with("01234"));
        assert!(rendered.ends_with("89ab"));
    }

    #[test]
    fn test_max_bytes_zero_drops_everything() {
        let mut buf = HeadTailBuffer::symmetric(0);
        buf.push(b"abc");

        assert_eq!(buf.retained_bytes(), 0);
        assert_eq!(buf.omitted_bytes(), 3);
        assert_eq!(buf.get_content(), "");
    }

    #[test]
    fn test_head_budget_zero_keeps_only_tail() {
        let mut buf = HeadTailBuffer::new(0, 3);
        buf.push(b"abcdef");

        assert_eq!(buf.retained_bytes(), 3);
        assert_eq!(buf.omitted_bytes(), 3);
        assert_eq!(buf.get_content(), "def");
    }

    #[test]
    fn test_tail_budget_zero_keeps_only_head() {
        let mut buf = HeadTailBuffer::new(3, 0);
        buf.push(b"abcdef");

        assert_eq!(buf.retained_bytes(), 3);
        assert_eq!(buf.omitted_bytes(), 3);
        assert_eq!(buf.get_content(), "abc");
    }

    #[test]
    fn test_drain_resets_state() {
        let mut buf = HeadTailBuffer::symmetric(10);
        buf.push(b"0123456789");
        buf.push(b"ab");

        let drained = buf.drain_chunks();
        assert!(!drained.is_empty());

        assert_eq!(buf.retained_bytes(), 0);
        assert_eq!(buf.omitted_bytes(), 0);
        assert!(buf.is_empty());
    }

    #[test]
    fn test_chunk_larger_than_tail_budget() {
        let mut buf = HeadTailBuffer::symmetric(10);
        buf.push(b"0123456789");

        // Tail budget is 5 bytes. This chunk should replace the tail
        buf.push(b"ABCDEFGHIJK");

        let out = buf.get_content();
        assert!(out.starts_with("01234"));
        assert!(out.ends_with("GHIJK"));
        assert!(buf.omitted_bytes() > 0);
    }

    #[test]
    fn test_multiple_small_chunks() {
        let mut buf = HeadTailBuffer::symmetric(10);

        buf.push(b"01");
        buf.push(b"234");
        assert_eq!(buf.get_content(), "01234");

        buf.push(b"567");
        buf.push(b"89");
        assert_eq!(buf.get_content(), "0123456789");
        assert_eq!(buf.omitted_bytes(), 0);

        // One more byte causes the tail to drop its oldest byte
        buf.push(b"a");
        assert_eq!(buf.get_content(), "012346789a");
        assert_eq!(buf.omitted_bytes(), 1);
    }

    #[test]
    fn test_total_bytes() {
        let mut buf = HeadTailBuffer::symmetric(10);
        buf.push(b"0123456789abcdef");

        assert_eq!(buf.total_bytes(), 16);
        assert_eq!(buf.retained_bytes(), 10);
        assert_eq!(buf.omitted_bytes(), 6);
    }

    #[test]
    fn test_was_truncated() {
        let mut buf = HeadTailBuffer::symmetric(10);
        buf.push(b"hello");
        assert!(!buf.was_truncated());

        buf.push(b"0123456789");
        assert!(buf.was_truncated());
    }

    #[test]
    fn test_truncation_message() {
        let mut buf = HeadTailBuffer::symmetric(10);
        buf.push(b"hello");
        assert!(buf.truncation_message().is_none());

        buf.push(b"0123456789");
        let msg = buf.truncation_message().unwrap();
        assert!(msg.contains("bytes omitted"));
    }

    #[test]
    fn test_get_content_with_indicator() {
        let mut buf = HeadTailBuffer::symmetric(10);
        buf.push(b"hello");
        assert_eq!(buf.get_content_with_indicator(), "hello");

        let mut buf2 = HeadTailBuffer::symmetric(10);
        buf2.push(b"0123456789abcdef");
        let content = buf2.get_content_with_indicator();
        assert!(content.contains("bytes omitted"));
    }

    #[test]
    fn test_clear() {
        let mut buf = HeadTailBuffer::symmetric(10);
        buf.push(b"hello");
        buf.clear();

        assert!(buf.is_empty());
        assert_eq!(buf.retained_bytes(), 0);
        assert_eq!(buf.omitted_bytes(), 0);
    }

    #[test]
    fn test_snapshot_chunks() {
        let mut buf = HeadTailBuffer::symmetric(10);
        buf.push(b"012");
        buf.push(b"34");
        buf.push(b"567");
        buf.push(b"89");

        let chunks = buf.snapshot_chunks();
        assert!(!chunks.is_empty());

        let combined: Vec<u8> = chunks.into_iter().flatten().collect();
        assert_eq!(combined, b"0123456789");
    }
}
