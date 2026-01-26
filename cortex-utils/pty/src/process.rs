//! Cross-platform process handle for PTY operations.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitStatus;

#[cfg(windows)]
use crate::conpty::ConPty;
#[cfg(unix)]
use crate::pty::UnixPty;

/// Configuration for spawning a PTY process.
#[derive(Debug, Clone)]
pub struct PtyConfig {
    /// Number of columns in the terminal.
    pub cols: u16,
    /// Number of rows in the terminal.
    pub rows: u16,
    /// Environment variables to set for the process.
    pub env: HashMap<String, String>,
    /// Working directory for the process.
    pub cwd: Option<PathBuf>,
}

impl Default for PtyConfig {
    fn default() -> Self {
        Self {
            cols: 80,
            rows: 24,
            env: HashMap::new(),
            cwd: None,
        }
    }
}

impl PtyConfig {
    /// Create a new PTY configuration with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the terminal size.
    pub fn size(mut self, cols: u16, rows: u16) -> Self {
        self.cols = cols;
        self.rows = rows;
        self
    }

    /// Add an environment variable.
    pub fn env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.insert(key.into(), value.into());
        self
    }

    /// Set the working directory.
    pub fn cwd(mut self, cwd: impl Into<PathBuf>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }
}

/// Result from spawning a PTY process.
#[derive(Debug)]
pub struct SpawnResult {
    /// The process handle.
    pub handle: ProcessHandle,
    /// The process ID.
    pub pid: u32,
}

/// Cross-platform PTY process handle.
///
/// This struct provides a unified interface for interacting with a PTY process
/// on both Unix and Windows platforms.
pub struct ProcessHandle {
    #[cfg(unix)]
    inner: UnixPty,
    #[cfg(windows)]
    inner: ConPty,
}

impl std::fmt::Debug for ProcessHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProcessHandle").finish_non_exhaustive()
    }
}

impl ProcessHandle {
    /// Spawn a new process in a PTY.
    ///
    /// # Arguments
    ///
    /// * `cmd` - The command to execute.
    /// * `args` - Arguments to pass to the command.
    /// * `config` - PTY configuration.
    ///
    /// # Returns
    ///
    /// Returns a `SpawnResult` containing the process handle and PID on success.
    pub fn spawn(cmd: &str, args: &[&str], config: PtyConfig) -> io::Result<SpawnResult> {
        #[cfg(unix)]
        {
            let (pty, pid) = UnixPty::spawn(cmd, args, &config)?;
            Ok(SpawnResult {
                handle: ProcessHandle { inner: pty },
                pid,
            })
        }
        #[cfg(windows)]
        {
            let (conpty, pid) = ConPty::spawn(cmd, args, &config)?;
            Ok(SpawnResult {
                handle: ProcessHandle { inner: conpty },
                pid,
            })
        }
    }

    /// Read data from the PTY.
    ///
    /// # Arguments
    ///
    /// * `buf` - Buffer to read data into.
    ///
    /// # Returns
    ///
    /// Returns the number of bytes read on success.
    pub fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }

    /// Write data to the PTY.
    ///
    /// # Arguments
    ///
    /// * `data` - Data to write.
    ///
    /// # Returns
    ///
    /// Returns the number of bytes written on success.
    pub fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.inner.write(data)
    }

    /// Resize the PTY terminal.
    ///
    /// # Arguments
    ///
    /// * `cols` - New number of columns.
    /// * `rows` - New number of rows.
    pub fn resize(&mut self, cols: u16, rows: u16) -> io::Result<()> {
        self.inner.resize(cols, rows)
    }

    /// Wait for the process to exit.
    ///
    /// # Returns
    ///
    /// Returns the exit status of the process.
    pub fn wait(&mut self) -> io::Result<ExitStatus> {
        self.inner.wait()
    }

    /// Kill the process.
    pub fn kill(&mut self) -> io::Result<()> {
        self.inner.kill()
    }

    /// Check if the process is still running.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.inner.try_wait()
    }
}

impl Read for ProcessHandle {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        ProcessHandle::read(self, buf)
    }
}

impl Write for ProcessHandle {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        ProcessHandle::write(self, buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pty_config_default() {
        let config = PtyConfig::default();
        assert_eq!(config.cols, 80);
        assert_eq!(config.rows, 24);
        assert!(config.env.is_empty());
        assert!(config.cwd.is_none());
    }

    #[test]
    fn test_pty_config_builder() {
        let config = PtyConfig::new()
            .size(120, 40)
            .env("TERM", "xterm-256color")
            .cwd("/tmp");

        assert_eq!(config.cols, 120);
        assert_eq!(config.rows, 40);
        assert_eq!(config.env.get("TERM"), Some(&"xterm-256color".to_string()));
        assert_eq!(config.cwd, Some(PathBuf::from("/tmp")));
    }
}
