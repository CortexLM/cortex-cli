//! Async Output Watcher for Unified Exec System
//!
//! Provides asynchronous watching and streaming of process output.

use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Notify;
use tokio::sync::mpsc;
use tokio::time::{Instant, Sleep};
use tokio_util::sync::CancellationToken;

/// Grace period after exit to collect trailing output.
pub const TRAILING_OUTPUT_GRACE: Duration = Duration::from_millis(100);

/// Maximum size for a single output delta chunk.
pub const OUTPUT_DELTA_MAX_BYTES: usize = 8192;

/// Maximum number of output delta events per call.
pub const MAX_OUTPUT_DELTAS_PER_CALL: usize = 1000;

/// A chunk of output from a process.
#[derive(Debug, Clone)]
pub enum OutputChunk {
    /// Standard output data.
    Stdout(Vec<u8>),
    /// Standard error data.
    Stderr(Vec<u8>),
    /// Process exited with the given code.
    Exit(i32),
}

impl OutputChunk {
    /// Check if this is an exit chunk.
    pub fn is_exit(&self) -> bool {
        matches!(self, OutputChunk::Exit(_))
    }

    /// Get the exit code if this is an exit chunk.
    pub fn exit_code(&self) -> Option<i32> {
        match self {
            OutputChunk::Exit(code) => Some(*code),
            _ => None,
        }
    }

    /// Get the data if this is stdout or stderr.
    pub fn data(&self) -> Option<&[u8]> {
        match self {
            OutputChunk::Stdout(data) | OutputChunk::Stderr(data) => Some(data),
            OutputChunk::Exit(_) => None,
        }
    }

    /// Check if this is stdout.
    pub fn is_stdout(&self) -> bool {
        matches!(self, OutputChunk::Stdout(_))
    }

    /// Check if this is stderr.
    pub fn is_stderr(&self) -> bool {
        matches!(self, OutputChunk::Stderr(_))
    }
}

/// Watcher for asynchronous process output.
///
/// Collects output chunks from a process and provides them through an async interface.
pub struct AsyncOutputWatcher {
    /// Receiver for output chunks.
    rx: mpsc::Receiver<OutputChunk>,
    /// Buffer for pending bytes (incomplete UTF-8 sequences).
    buffer: Vec<u8>,
    /// Whether the process has exited.
    has_exited: bool,
    /// Exit code if exited.
    exit_code: Option<i32>,
}

impl AsyncOutputWatcher {
    /// Create a new async output watcher from a receiver.
    pub fn new(rx: mpsc::Receiver<OutputChunk>) -> Self {
        Self {
            rx,
            buffer: Vec::new(),
            has_exited: false,
            exit_code: None,
        }
    }

    /// Create a new watcher with a channel pair.
    ///
    /// Returns the watcher and a sender for sending output chunks.
    pub fn create(buffer_size: usize) -> (Self, mpsc::Sender<OutputChunk>) {
        let (tx, rx) = mpsc::channel(buffer_size);
        (Self::new(rx), tx)
    }

    /// Get the next chunk of output.
    ///
    /// Returns `None` if the channel is closed and no more data is available.
    pub async fn next_chunk(&mut self) -> Option<OutputChunk> {
        if self.has_exited {
            return None;
        }

        match self.rx.recv().await {
            Some(chunk) => {
                if let OutputChunk::Exit(code) = &chunk {
                    self.has_exited = true;
                    self.exit_code = Some(*code);
                }
                Some(chunk)
            }
            None => {
                self.has_exited = true;
                None
            }
        }
    }

    /// Try to get the next chunk without waiting.
    pub fn try_next_chunk(&mut self) -> Option<OutputChunk> {
        match self.rx.try_recv() {
            Ok(chunk) => {
                if let OutputChunk::Exit(code) = &chunk {
                    self.has_exited = true;
                    self.exit_code = Some(*code);
                }
                Some(chunk)
            }
            Err(_) => None,
        }
    }

    /// Get the buffered data (incomplete UTF-8 sequences).
    pub fn get_buffered(&self) -> &[u8] {
        &self.buffer
    }

    /// Clear the buffer.
    pub fn clear_buffer(&mut self) {
        self.buffer.clear();
    }

    /// Check if the process has exited.
    pub fn has_exited(&self) -> bool {
        self.has_exited
    }

    /// Get the exit code if the process has exited.
    pub fn exit_code(&self) -> Option<i32> {
        self.exit_code
    }

    /// Collect all remaining output.
    ///
    /// Drains the channel and returns all collected output.
    pub async fn collect_remaining(&mut self) -> Vec<u8> {
        let mut collected = Vec::new();

        while let Some(chunk) = self.next_chunk().await {
            if let Some(data) = chunk.data() {
                collected.extend_from_slice(data);
            }
        }

        collected
    }
}

/// Output buffer that can be shared across tasks.
pub struct OutputBuffer {
    /// The actual buffer storage.
    chunks: Vec<Vec<u8>>,
}

impl OutputBuffer {
    /// Create a new output buffer.
    pub fn new() -> Self {
        Self { chunks: Vec::new() }
    }

    /// Push a chunk to the buffer.
    pub fn push_chunk(&mut self, chunk: Vec<u8>) {
        self.chunks.push(chunk);
    }

    /// Drain all chunks from the buffer.
    pub fn drain_chunks(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.chunks)
    }

    /// Check if the buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }
}

impl Default for OutputBuffer {
    fn default() -> Self {
        Self::new()
    }
}

/// Handles for process output management.
pub struct OutputHandles {
    /// Shared output buffer.
    pub output_buffer: Arc<tokio::sync::Mutex<OutputBuffer>>,
    /// Notify when new output is available.
    pub output_notify: Arc<Notify>,
    /// Token to signal process cancellation/exit.
    pub cancellation_token: CancellationToken,
}

impl OutputHandles {
    /// Create new output handles.
    pub fn new() -> Self {
        Self {
            output_buffer: Arc::new(tokio::sync::Mutex::new(OutputBuffer::new())),
            output_notify: Arc::new(Notify::new()),
            cancellation_token: CancellationToken::new(),
        }
    }

    /// Clone the handles for sharing across tasks.
    pub fn clone_handles(&self) -> Self {
        Self {
            output_buffer: Arc::clone(&self.output_buffer),
            output_notify: Arc::clone(&self.output_notify),
            cancellation_token: self.cancellation_token.clone(),
        }
    }
}

impl Default for OutputHandles {
    fn default() -> Self {
        Self::new()
    }
}

/// Collect output from handles until a deadline.
pub async fn collect_output_until_deadline(
    output_buffer: &Arc<tokio::sync::Mutex<OutputBuffer>>,
    output_notify: &Arc<Notify>,
    cancellation_token: &CancellationToken,
    deadline: Instant,
) -> Vec<u8> {
    const POST_EXIT_OUTPUT_GRACE: Duration = Duration::from_millis(50);

    let mut collected: Vec<u8> = Vec::with_capacity(4096);
    let mut exit_signal_received = cancellation_token.is_cancelled();

    loop {
        let drained_chunks: Vec<Vec<u8>>;
        let mut wait_for_output = None;

        {
            let mut guard = output_buffer.lock().await;
            drained_chunks = guard.drain_chunks();
            if drained_chunks.is_empty() {
                wait_for_output = Some(output_notify.notified());
            }
        }

        if drained_chunks.is_empty() {
            exit_signal_received |= cancellation_token.is_cancelled();
            let remaining = deadline.saturating_duration_since(Instant::now());

            if remaining == Duration::ZERO {
                break;
            }

            let notified = wait_for_output.unwrap_or_else(|| output_notify.notified());

            if exit_signal_received {
                let grace = remaining.min(POST_EXIT_OUTPUT_GRACE);
                if tokio::time::timeout(grace, notified).await.is_err() {
                    break;
                }
                continue;
            }

            tokio::pin!(notified);
            let exit_notified = cancellation_token.cancelled();
            tokio::pin!(exit_notified);

            tokio::select! {
                _ = &mut notified => {}
                _ = &mut exit_notified => exit_signal_received = true,
                _ = tokio::time::sleep(remaining) => break,
            }
            continue;
        }

        for chunk in drained_chunks {
            collected.extend_from_slice(&chunk);
        }

        exit_signal_received |= cancellation_token.is_cancelled();
        if Instant::now() >= deadline {
            break;
        }
    }

    collected
}

/// Split a valid UTF-8 prefix from a buffer.
///
/// Returns the valid prefix as a vector, removing it from the buffer.
/// If no valid UTF-8 can be found, returns a single byte to make progress.
pub fn split_valid_utf8_prefix(buffer: &mut Vec<u8>) -> Option<Vec<u8>> {
    split_valid_utf8_prefix_with_max(buffer, OUTPUT_DELTA_MAX_BYTES)
}

/// Split a valid UTF-8 prefix with a maximum size.
pub fn split_valid_utf8_prefix_with_max(buffer: &mut Vec<u8>, max_bytes: usize) -> Option<Vec<u8>> {
    if buffer.is_empty() {
        return None;
    }

    let max_len = buffer.len().min(max_bytes);
    let mut split = max_len;

    while split > 0 {
        if std::str::from_utf8(&buffer[..split]).is_ok() {
            let prefix = buffer[..split].to_vec();
            buffer.drain(..split);
            return Some(prefix);
        }

        // Don't backtrack too far looking for valid UTF-8
        if max_len - split > 4 {
            break;
        }
        split -= 1;
    }

    // If no valid UTF-8 prefix was found, emit the first byte so the stream
    // keeps making progress and the transcript reflects all bytes.
    let byte = buffer.drain(..1).collect();
    Some(byte)
}

/// Stream processor for output events.
pub struct OutputStreamProcessor {
    /// Pending bytes not yet emitted.
    pending: Vec<u8>,
    /// Number of deltas emitted.
    emitted_deltas: usize,
    /// Maximum deltas to emit.
    max_deltas: usize,
}

impl OutputStreamProcessor {
    /// Create a new output stream processor.
    pub fn new(max_deltas: usize) -> Self {
        Self {
            pending: Vec::new(),
            emitted_deltas: 0,
            max_deltas,
        }
    }

    /// Process a chunk of output.
    ///
    /// Returns output chunks that are ready to be emitted.
    pub fn process_chunk(&mut self, chunk: &[u8]) -> Vec<Vec<u8>> {
        self.pending.extend_from_slice(chunk);

        let mut ready = Vec::new();

        while let Some(prefix) = split_valid_utf8_prefix(&mut self.pending) {
            if self.emitted_deltas < self.max_deltas {
                ready.push(prefix);
                self.emitted_deltas += 1;
            }
        }

        ready
    }

    /// Get remaining pending bytes.
    pub fn pending(&self) -> &[u8] {
        &self.pending
    }

    /// Check if delta limit is reached.
    pub fn is_delta_limit_reached(&self) -> bool {
        self.emitted_deltas >= self.max_deltas
    }

    /// Get the number of emitted deltas.
    pub fn emitted_deltas(&self) -> usize {
        self.emitted_deltas
    }
}

impl Default for OutputStreamProcessor {
    fn default() -> Self {
        Self::new(MAX_OUTPUT_DELTAS_PER_CALL)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_output_chunk() {
        let stdout = OutputChunk::Stdout(b"hello".to_vec());
        assert!(stdout.is_stdout());
        assert!(!stdout.is_stderr());
        assert!(!stdout.is_exit());
        assert_eq!(stdout.data(), Some(b"hello".as_slice()));
        assert_eq!(stdout.exit_code(), None);

        let exit = OutputChunk::Exit(42);
        assert!(exit.is_exit());
        assert_eq!(exit.exit_code(), Some(42));
        assert_eq!(exit.data(), None);
    }

    #[tokio::test]
    async fn test_async_output_watcher() {
        let (mut watcher, tx) = AsyncOutputWatcher::create(10);

        tx.send(OutputChunk::Stdout(b"hello".to_vec()))
            .await
            .unwrap();
        tx.send(OutputChunk::Exit(0)).await.unwrap();

        let chunk1 = watcher.next_chunk().await.unwrap();
        assert!(chunk1.is_stdout());

        let chunk2 = watcher.next_chunk().await.unwrap();
        assert!(chunk2.is_exit());
        assert!(watcher.has_exited());
        assert_eq!(watcher.exit_code(), Some(0));
    }

    #[test]
    fn test_split_valid_utf8_prefix_ascii() {
        let mut buf = b"hello world!".to_vec();

        let first = split_valid_utf8_prefix_with_max(&mut buf, 5).expect("expected prefix");
        assert_eq!(first, b"hello".to_vec());
        assert_eq!(buf, b" world!".to_vec());
    }

    #[test]
    fn test_split_valid_utf8_prefix_unicode() {
        // "é" is 2 bytes in UTF-8
        let mut buf = "ééé".as_bytes().to_vec();

        let first = split_valid_utf8_prefix_with_max(&mut buf, 3).expect("expected prefix");
        // Should only emit 1 char (2 bytes) to avoid splitting the UTF-8 sequence
        assert_eq!(std::str::from_utf8(&first).unwrap(), "é");
    }

    #[test]
    fn test_split_valid_utf8_prefix_invalid() {
        let mut buf = vec![0xff, b'a', b'b'];

        let first = split_valid_utf8_prefix_with_max(&mut buf, 2).expect("expected prefix");
        // Should emit single invalid byte to make progress
        assert_eq!(first, vec![0xff]);
        assert_eq!(buf, b"ab".to_vec());
    }

    #[test]
    fn test_output_stream_processor() {
        let mut processor = OutputStreamProcessor::new(10);

        let ready = processor.process_chunk(b"hello ");
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0], b"hello ");

        let ready = processor.process_chunk(b"world!");
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0], b"world!");

        assert_eq!(processor.emitted_deltas(), 2);
    }

    #[test]
    fn test_output_stream_processor_limit() {
        let mut processor = OutputStreamProcessor::new(3);

        processor.process_chunk(b"one");
        processor.process_chunk(b"two");
        assert!(!processor.is_delta_limit_reached()); // 2 < 3

        processor.process_chunk(b"three");
        assert!(processor.is_delta_limit_reached()); // 3 >= 3
    }

    #[test]
    fn test_output_buffer() {
        let mut buffer = OutputBuffer::new();
        assert!(buffer.is_empty());

        buffer.push_chunk(b"hello".to_vec());
        buffer.push_chunk(b"world".to_vec());
        assert!(!buffer.is_empty());

        let chunks = buffer.drain_chunks();
        assert_eq!(chunks.len(), 2);
        assert!(buffer.is_empty());
    }
}
