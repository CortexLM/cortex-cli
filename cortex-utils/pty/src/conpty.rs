//! Windows ConPTY implementation using the Windows Console Pseudo Terminal API.

#![cfg(windows)]

use std::ffi::OsStr;
use std::io::{self, Read, Write};
use std::mem::{MaybeUninit, size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::process::ExitStatus;
use std::ptr::{null, null_mut};

use crate::process::PtyConfig;

// Windows API type definitions
#[allow(non_camel_case_types)]
type HPCON = *mut std::ffi::c_void;
#[allow(non_camel_case_types)]
type HANDLE = *mut std::ffi::c_void;
#[allow(non_camel_case_types)]
type DWORD = u32;
#[allow(non_camel_case_types)]
type BOOL = i32;
#[allow(non_camel_case_types)]
type HRESULT = i32;
#[allow(non_camel_case_types)]
type LPVOID = *mut std::ffi::c_void;
#[allow(non_camel_case_types)]
type LPCWSTR = *const u16;
#[allow(non_camel_case_types)]
type LPWSTR = *mut u16;
#[allow(non_camel_case_types)]
type SIZE_T = usize;
#[allow(non_camel_case_types)]
type WORD = u16;
#[allow(non_camel_case_types)]
type BYTE = u8;

const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;
const EXTENDED_STARTUPINFO_PRESENT: DWORD = 0x00080000;
const CREATE_UNICODE_ENVIRONMENT: DWORD = 0x00000400;
const PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE: usize = 0x00020016;
const STILL_ACTIVE: DWORD = 259;

#[repr(C)]
#[allow(non_snake_case)]
struct COORD {
    X: i16,
    Y: i16,
}

#[repr(C)]
#[allow(non_snake_case)]
struct SECURITY_ATTRIBUTES {
    nLength: DWORD,
    lpSecurityDescriptor: LPVOID,
    bInheritHandle: BOOL,
}

#[repr(C)]
#[allow(non_snake_case)]
struct STARTUPINFOEXW {
    StartupInfo: STARTUPINFOW,
    lpAttributeList: LPVOID,
}

#[repr(C)]
#[allow(non_snake_case)]
struct STARTUPINFOW {
    cb: DWORD,
    lpReserved: LPWSTR,
    lpDesktop: LPWSTR,
    lpTitle: LPWSTR,
    dwX: DWORD,
    dwY: DWORD,
    dwXSize: DWORD,
    dwYSize: DWORD,
    dwXCountChars: DWORD,
    dwYCountChars: DWORD,
    dwFillAttribute: DWORD,
    dwFlags: DWORD,
    wShowWindow: WORD,
    cbReserved2: WORD,
    lpReserved2: *mut BYTE,
    hStdInput: HANDLE,
    hStdOutput: HANDLE,
    hStdError: HANDLE,
}

#[repr(C)]
#[allow(non_snake_case)]
struct PROCESS_INFORMATION {
    hProcess: HANDLE,
    hThread: HANDLE,
    dwProcessId: DWORD,
    dwThreadId: DWORD,
}

// Windows API functions
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreatePipe(
        hReadPipe: *mut HANDLE,
        hWritePipe: *mut HANDLE,
        lpPipeAttributes: *const SECURITY_ATTRIBUTES,
        nSize: DWORD,
    ) -> BOOL;

    fn CreatePseudoConsole(
        size: COORD,
        hInput: HANDLE,
        hOutput: HANDLE,
        dwFlags: DWORD,
        phPC: *mut HPCON,
    ) -> HRESULT;

    fn ResizePseudoConsole(hPC: HPCON, size: COORD) -> HRESULT;

    fn ClosePseudoConsole(hPC: HPCON);

    fn CloseHandle(hObject: HANDLE) -> BOOL;

    fn InitializeProcThreadAttributeList(
        lpAttributeList: LPVOID,
        dwAttributeCount: DWORD,
        dwFlags: DWORD,
        lpSize: *mut SIZE_T,
    ) -> BOOL;

    fn UpdateProcThreadAttribute(
        lpAttributeList: LPVOID,
        dwFlags: DWORD,
        Attribute: usize,
        lpValue: LPVOID,
        cbSize: SIZE_T,
        lpPreviousValue: LPVOID,
        lpReturnSize: *mut SIZE_T,
    ) -> BOOL;

    fn DeleteProcThreadAttributeList(lpAttributeList: LPVOID);

    fn CreateProcessW(
        lpApplicationName: LPCWSTR,
        lpCommandLine: LPWSTR,
        lpProcessAttributes: *const SECURITY_ATTRIBUTES,
        lpThreadAttributes: *const SECURITY_ATTRIBUTES,
        bInheritHandles: BOOL,
        dwCreationFlags: DWORD,
        lpEnvironment: LPVOID,
        lpCurrentDirectory: LPCWSTR,
        lpStartupInfo: *const STARTUPINFOEXW,
        lpProcessInformation: *mut PROCESS_INFORMATION,
    ) -> BOOL;

    fn ReadFile(
        hFile: HANDLE,
        lpBuffer: LPVOID,
        nNumberOfBytesToRead: DWORD,
        lpNumberOfBytesRead: *mut DWORD,
        lpOverlapped: LPVOID,
    ) -> BOOL;

    fn WriteFile(
        hFile: HANDLE,
        lpBuffer: *const std::ffi::c_void,
        nNumberOfBytesToWrite: DWORD,
        lpNumberOfBytesWritten: *mut DWORD,
        lpOverlapped: LPVOID,
    ) -> BOOL;

    fn WaitForSingleObject(hHandle: HANDLE, dwMilliseconds: DWORD) -> DWORD;

    fn GetExitCodeProcess(hProcess: HANDLE, lpExitCode: *mut DWORD) -> BOOL;

    fn TerminateProcess(hProcess: HANDLE, uExitCode: u32) -> BOOL;

    fn GetLastError() -> DWORD;
}

/// Windows ConPTY handle.
pub struct ConPty {
    /// Pseudo console handle.
    hpc: HPCON,
    /// Process handle.
    process: OwnedHandle,
    /// Process ID.
    pid: u32,
    /// Input pipe (write end - to send data to the PTY).
    input_pipe: OwnedHandle,
    /// Output pipe (read end - to receive data from the PTY).
    output_pipe: OwnedHandle,
    /// Attribute list for cleanup.
    attribute_list: Vec<u8>,
}

// Safety: ConPty handles can be safely sent between threads
unsafe impl Send for ConPty {}

impl ConPty {
    /// Spawn a new process in a ConPTY.
    pub fn spawn(cmd: &str, args: &[&str], config: &PtyConfig) -> io::Result<(Self, u32)> {
        unsafe {
            // Create pipes for PTY I/O
            let (pty_input_read, pty_input_write) = Self::create_pipe()?;
            let (pty_output_read, pty_output_write) = Self::create_pipe()?;

            // Create the pseudo console
            let size = COORD {
                X: config.cols as i16,
                Y: config.rows as i16,
            };

            let mut hpc: HPCON = null_mut();
            let hr = CreatePseudoConsole(
                size,
                pty_input_read.as_raw_handle() as HANDLE,
                pty_output_write.as_raw_handle() as HANDLE,
                0,
                &mut hpc,
            );

            if hr < 0 {
                return Err(io::Error::from_raw_os_error(hr));
            }

            // Close the handles that are now owned by the pseudo console
            drop(pty_input_read);
            drop(pty_output_write);

            // Initialize the startup info with the pseudo console
            let (startup_info, attribute_list) = Self::create_startup_info(hpc)?;

            // Build the command line
            let command_line = Self::build_command_line(cmd, args);
            let mut command_line_wide: Vec<u16> =
                command_line.encode_utf16().chain(Some(0)).collect();

            // Build the environment block
            let env_block = Self::build_environment_block(config);

            // Set the current directory
            let cwd_wide: Option<Vec<u16>> = config
                .cwd
                .as_ref()
                .map(|p| p.as_os_str().encode_wide().chain(Some(0)).collect());

            // Create the process
            let mut proc_info: PROCESS_INFORMATION = zeroed();
            let result = CreateProcessW(
                null(),
                command_line_wide.as_mut_ptr(),
                null(),
                null(),
                0, // Don't inherit handles
                EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
                env_block
                    .map(|b| b.as_ptr() as LPVOID)
                    .unwrap_or(null_mut()),
                cwd_wide.as_ref().map(|s| s.as_ptr()).unwrap_or(null()),
                &startup_info,
                &mut proc_info,
            );

            if result == 0 {
                ClosePseudoConsole(hpc);
                return Err(io::Error::last_os_error());
            }

            // Close the thread handle, we only need the process handle
            CloseHandle(proc_info.hThread);

            let pid = proc_info.dwProcessId;
            let process = OwnedHandle::from_raw_handle(proc_info.hProcess as *mut std::ffi::c_void);

            Ok((
                ConPty {
                    hpc,
                    process,
                    pid,
                    input_pipe: pty_input_write,
                    output_pipe: pty_output_read,
                    attribute_list,
                },
                pid,
            ))
        }
    }

    /// Create a pipe.
    fn create_pipe() -> io::Result<(OwnedHandle, OwnedHandle)> {
        unsafe {
            let mut read_pipe: HANDLE = null_mut();
            let mut write_pipe: HANDLE = null_mut();

            let sa = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as DWORD,
                lpSecurityDescriptor: null_mut(),
                bInheritHandle: 1,
            };

            if CreatePipe(&mut read_pipe, &mut write_pipe, &sa, 0) == 0 {
                return Err(io::Error::last_os_error());
            }

            Ok((
                OwnedHandle::from_raw_handle(read_pipe as *mut std::ffi::c_void),
                OwnedHandle::from_raw_handle(write_pipe as *mut std::ffi::c_void),
            ))
        }
    }

    /// Create startup info with pseudo console.
    fn create_startup_info(hpc: HPCON) -> io::Result<(STARTUPINFOEXW, Vec<u8>)> {
        unsafe {
            // Get the size needed for the attribute list
            let mut size: SIZE_T = 0;
            InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size);

            // Allocate the attribute list
            let mut attribute_list: Vec<u8> = vec![0; size];

            // Initialize the attribute list
            if InitializeProcThreadAttributeList(
                attribute_list.as_mut_ptr() as LPVOID,
                1,
                0,
                &mut size,
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }

            // Add the pseudo console attribute
            if UpdateProcThreadAttribute(
                attribute_list.as_mut_ptr() as LPVOID,
                0,
                PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE,
                hpc as LPVOID,
                size_of::<HPCON>(),
                null_mut(),
                null_mut(),
            ) == 0
            {
                DeleteProcThreadAttributeList(attribute_list.as_mut_ptr() as LPVOID);
                return Err(io::Error::last_os_error());
            }

            // Create the startup info
            let mut startup_info: STARTUPINFOEXW = zeroed();
            startup_info.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as DWORD;
            startup_info.lpAttributeList = attribute_list.as_mut_ptr() as LPVOID;

            Ok((startup_info, attribute_list))
        }
    }

    /// Build the command line string.
    fn build_command_line(cmd: &str, args: &[&str]) -> String {
        let mut command_line = Self::quote_arg(cmd);
        for arg in args {
            command_line.push(' ');
            command_line.push_str(&Self::quote_arg(arg));
        }
        command_line
    }

    /// Quote a command-line argument for Windows.
    fn quote_arg(arg: &str) -> String {
        if arg.is_empty() {
            return "\"\"".to_string();
        }

        // Check if quoting is needed
        if !arg.contains(|c: char| c == ' ' || c == '\t' || c == '"' || c == '\\') {
            return arg.to_string();
        }

        let mut result = String::with_capacity(arg.len() + 2);
        result.push('"');

        let mut chars = arg.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    let mut num_backslashes = 1;
                    while chars.peek() == Some(&'\\') {
                        chars.next();
                        num_backslashes += 1;
                    }
                    if chars.peek() == Some(&'"') || chars.peek().is_none() {
                        // Double backslashes before quote or at end
                        for _ in 0..num_backslashes * 2 {
                            result.push('\\');
                        }
                    } else {
                        for _ in 0..num_backslashes {
                            result.push('\\');
                        }
                    }
                }
                '"' => {
                    result.push('\\');
                    result.push('"');
                }
                _ => result.push(c),
            }
        }

        result.push('"');
        result
    }

    /// Build the environment block.
    fn build_environment_block(config: &PtyConfig) -> Option<Vec<u16>> {
        if config.env.is_empty() {
            return None;
        }

        // Get current environment
        let mut env_vars: Vec<(String, String)> = std::env::vars().collect();

        // Override/add specified environment variables
        for (key, value) in &config.env {
            if let Some(pos) = env_vars
                .iter()
                .position(|(k, _)| k.eq_ignore_ascii_case(key))
            {
                env_vars[pos] = (key.clone(), value.clone());
            } else {
                env_vars.push((key.clone(), value.clone()));
            }
        }

        // Set TERM if not present
        if !env_vars.iter().any(|(k, _)| k.eq_ignore_ascii_case("TERM")) {
            env_vars.push(("TERM".to_string(), "xterm-256color".to_string()));
        }

        // Build the block
        let mut block: Vec<u16> = Vec::new();
        for (key, value) in env_vars {
            let entry = format!("{}={}", key, value);
            block.extend(entry.encode_utf16());
            block.push(0);
        }
        block.push(0); // Double null terminator

        Some(block)
    }

    /// Resize the PTY terminal.
    pub fn resize(&mut self, cols: u16, rows: u16) -> io::Result<()> {
        let size = COORD {
            X: cols as i16,
            Y: rows as i16,
        };

        let hr = unsafe { ResizePseudoConsole(self.hpc, size) };
        if hr < 0 {
            return Err(io::Error::from_raw_os_error(hr));
        }

        Ok(())
    }

    /// Wait for the process to exit.
    pub fn wait(&mut self) -> io::Result<ExitStatus> {
        unsafe {
            WaitForSingleObject(self.process.as_raw_handle() as HANDLE, 0xFFFFFFFF);

            let mut exit_code: DWORD = 0;
            if GetExitCodeProcess(self.process.as_raw_handle() as HANDLE, &mut exit_code) == 0 {
                return Err(io::Error::last_os_error());
            }

            Ok(Self::make_exit_status(exit_code))
        }
    }

    /// Try to wait for the process without blocking.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        unsafe {
            let mut exit_code: DWORD = 0;
            if GetExitCodeProcess(self.process.as_raw_handle() as HANDLE, &mut exit_code) == 0 {
                return Err(io::Error::last_os_error());
            }

            if exit_code == STILL_ACTIVE {
                Ok(None)
            } else {
                Ok(Some(Self::make_exit_status(exit_code)))
            }
        }
    }

    /// Convert an exit code to ExitStatus.
    fn make_exit_status(code: DWORD) -> ExitStatus {
        use std::os::windows::process::ExitStatusExt;
        ExitStatus::from_raw(code)
    }

    /// Kill the process.
    pub fn kill(&mut self) -> io::Result<()> {
        unsafe {
            if TerminateProcess(self.process.as_raw_handle() as HANDLE, 1) == 0 {
                let err = io::Error::last_os_error();
                // Ignore if process is already terminated
                if err.raw_os_error() != Some(5) {
                    // ERROR_ACCESS_DENIED often means already dead
                    return Err(err);
                }
            }
        }
        Ok(())
    }

    /// Flush the PTY (no-op for ConPTY).
    pub fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for ConPty {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        unsafe {
            let mut bytes_read: DWORD = 0;
            let result = ReadFile(
                self.output_pipe.as_raw_handle() as HANDLE,
                buf.as_mut_ptr() as LPVOID,
                buf.len() as DWORD,
                &mut bytes_read,
                null_mut(),
            );

            if result == 0 {
                let err = GetLastError();
                if err == 109 {
                    // ERROR_BROKEN_PIPE - pipe has been closed
                    return Ok(0);
                }
                return Err(io::Error::from_raw_os_error(err as i32));
            }

            Ok(bytes_read as usize)
        }
    }
}

impl Write for ConPty {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        unsafe {
            let mut bytes_written: DWORD = 0;
            let result = WriteFile(
                self.input_pipe.as_raw_handle() as HANDLE,
                buf.as_ptr() as *const std::ffi::c_void,
                buf.len() as DWORD,
                &mut bytes_written,
                null_mut(),
            );

            if result == 0 {
                return Err(io::Error::last_os_error());
            }

            Ok(bytes_written as usize)
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        ConPty::flush(self)
    }
}

impl Drop for ConPty {
    fn drop(&mut self) {
        unsafe {
            // Delete the attribute list
            if !self.attribute_list.is_empty() {
                DeleteProcThreadAttributeList(self.attribute_list.as_mut_ptr() as LPVOID);
            }

            // Close the pseudo console
            ClosePseudoConsole(self.hpc);
        }
    }
}
