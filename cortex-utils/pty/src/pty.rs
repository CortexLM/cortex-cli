//! Unix PTY implementation using POSIX pseudo-terminals.

#![cfg(unix)]

use std::ffi::CString;
use std::io::{self, Read, Write};
use std::os::unix::io::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::process::ExitStatus;

use crate::process::PtyConfig;

/// Unix PTY handle.
pub struct UnixPty {
    /// Master file descriptor for the PTY.
    master_fd: OwnedFd,
    /// Child process ID.
    child_pid: libc::pid_t,
}

impl UnixPty {
    /// Spawn a new process in a PTY.
    pub fn spawn(cmd: &str, args: &[&str], config: &PtyConfig) -> io::Result<(Self, u32)> {
        // Open a new PTY master
        let master_fd = Self::open_pty_master()?;
        let master_raw = master_fd.as_raw_fd();

        // Get the slave PTY name
        let slave_name = Self::get_slave_name(master_raw)?;

        // Fork the process
        let pid = unsafe { libc::fork() };
        if pid < 0 {
            return Err(io::Error::last_os_error());
        }

        if pid == 0 {
            // Child process
            Self::setup_child(&slave_name, cmd, args, config);
            // setup_child never returns on success
        }

        // Parent process - set the terminal size
        Self::set_window_size(master_raw, config.cols, config.rows)?;

        Ok((
            Self {
                master_fd,
                child_pid: pid,
            },
            pid as u32,
        ))
    }

    /// Open a PTY master using posix_openpt.
    fn open_pty_master() -> io::Result<OwnedFd> {
        let fd = unsafe { libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }

        // Grant access to the slave
        if unsafe { libc::grantpt(fd) } < 0 {
            unsafe { libc::close(fd) };
            return Err(io::Error::last_os_error());
        }

        // Unlock the slave
        if unsafe { libc::unlockpt(fd) } < 0 {
            unsafe { libc::close(fd) };
            return Err(io::Error::last_os_error());
        }

        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    }

    /// Get the name of the slave PTY.
    #[cfg(target_os = "linux")]
    fn get_slave_name(master_fd: RawFd) -> io::Result<CString> {
        let mut buf = [0i8; 256];
        let result = unsafe { libc::ptsname_r(master_fd, buf.as_mut_ptr(), buf.len()) };
        if result != 0 {
            return Err(io::Error::from_raw_os_error(result));
        }

        let cstr = unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) };
        Ok(cstr.to_owned())
    }

    /// Get the name of the slave PTY.
    /// macOS doesn't have ptsname_r, use ptsname instead.
    #[cfg(target_os = "macos")]
    fn get_slave_name(master_fd: RawFd) -> io::Result<CString> {
        let ptr = unsafe { libc::ptsname(master_fd) };
        if ptr.is_null() {
            return Err(io::Error::last_os_error());
        }

        let cstr = unsafe { std::ffi::CStr::from_ptr(ptr) };
        Ok(cstr.to_owned())
    }

    /// Setup the child process with the slave PTY.
    fn setup_child(slave_name: &CString, cmd: &str, args: &[&str], config: &PtyConfig) -> ! {
        // Create a new session
        if unsafe { libc::setsid() } < 0 {
            std::process::exit(1);
        }

        // Open the slave PTY
        let slave_fd = unsafe { libc::open(slave_name.as_ptr(), libc::O_RDWR) };
        if slave_fd < 0 {
            std::process::exit(1);
        }

        // Set the slave as the controlling terminal
        #[cfg(target_os = "linux")]
        {
            if unsafe { libc::ioctl(slave_fd, libc::TIOCSCTTY, 0) } < 0 {
                // Non-fatal on some systems
            }
        }

        // Redirect stdin, stdout, stderr to the slave PTY
        unsafe {
            libc::dup2(slave_fd, libc::STDIN_FILENO);
            libc::dup2(slave_fd, libc::STDOUT_FILENO);
            libc::dup2(slave_fd, libc::STDERR_FILENO);

            if slave_fd > libc::STDERR_FILENO {
                libc::close(slave_fd);
            }
        }

        // Change working directory if specified
        if let Some(ref cwd) = config.cwd {
            if let Ok(cwd_cstr) = CString::new(cwd.to_string_lossy().as_ref()) {
                unsafe {
                    libc::chdir(cwd_cstr.as_ptr());
                }
            }
        }

        // Set environment variables
        // SAFETY: We are in the child process after fork, single-threaded at this point
        for (key, value) in &config.env {
            unsafe { std::env::set_var(key, value) };
        }

        // Set TERM if not already set
        // SAFETY: We are in the child process after fork, single-threaded at this point
        if !config.env.contains_key("TERM") {
            unsafe { std::env::set_var("TERM", "xterm-256color") };
        }

        // Build the command arguments
        let cmd_cstr = CString::new(cmd).unwrap_or_else(|_| std::process::exit(1));
        let mut argv: Vec<CString> = vec![cmd_cstr.clone()];
        for arg in args {
            if let Ok(arg_cstr) = CString::new(*arg) {
                argv.push(arg_cstr);
            }
        }
        let argv_ptrs: Vec<*const i8> = argv
            .iter()
            .map(|s| s.as_ptr())
            .chain(std::iter::once(std::ptr::null()))
            .collect();

        // Execute the command
        unsafe {
            libc::execvp(cmd_cstr.as_ptr(), argv_ptrs.as_ptr());
        }

        // If execvp returns, it failed
        std::process::exit(127);
    }

    /// Set the window size of the PTY.
    fn set_window_size(fd: RawFd, cols: u16, rows: u16) -> io::Result<()> {
        let ws = libc::winsize {
            ws_row: rows,
            ws_col: cols,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };

        if unsafe { libc::ioctl(fd, libc::TIOCSWINSZ, &ws) } < 0 {
            return Err(io::Error::last_os_error());
        }

        Ok(())
    }

    /// Resize the PTY terminal.
    pub fn resize(&mut self, cols: u16, rows: u16) -> io::Result<()> {
        Self::set_window_size(self.master_fd.as_raw_fd(), cols, rows)
    }

    /// Wait for the child process to exit.
    pub fn wait(&mut self) -> io::Result<ExitStatus> {
        let mut status: libc::c_int = 0;
        let result = unsafe { libc::waitpid(self.child_pid, &mut status, 0) };
        if result < 0 {
            return Err(io::Error::last_os_error());
        }

        // Convert to ExitStatus
        Ok(Self::make_exit_status(status))
    }

    /// Try to wait for the child process without blocking.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        let mut status: libc::c_int = 0;
        let result = unsafe { libc::waitpid(self.child_pid, &mut status, libc::WNOHANG) };
        if result < 0 {
            return Err(io::Error::last_os_error());
        }

        if result == 0 {
            Ok(None)
        } else {
            Ok(Some(Self::make_exit_status(status)))
        }
    }

    /// Convert a raw status to ExitStatus.
    fn make_exit_status(status: libc::c_int) -> ExitStatus {
        // Use std::os::unix::process::ExitStatusExt when stabilized
        // For now, we use a workaround
        use std::os::unix::process::ExitStatusExt;
        ExitStatus::from_raw(status)
    }

    /// Kill the child process.
    pub fn kill(&mut self) -> io::Result<()> {
        if unsafe { libc::kill(self.child_pid, libc::SIGKILL) } < 0 {
            let err = io::Error::last_os_error();
            // ESRCH means the process doesn't exist (already dead)
            if err.raw_os_error() != Some(libc::ESRCH) {
                return Err(err);
            }
        }
        Ok(())
    }

    /// Flush the PTY (no-op for Unix PTY).
    pub fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for UnixPty {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let fd = self.master_fd.as_raw_fd();
        let result = unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
        if result < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(result as usize)
        }
    }
}

impl Write for UnixPty {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let fd = self.master_fd.as_raw_fd();
        let result = unsafe { libc::write(fd, buf.as_ptr() as *const libc::c_void, buf.len()) };
        if result < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(result as usize)
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        UnixPty::flush(self)
    }
}

impl Drop for UnixPty {
    fn drop(&mut self) {
        // Try to kill the child process gracefully
        let _ = unsafe { libc::kill(self.child_pid, libc::SIGTERM) };
    }
}
