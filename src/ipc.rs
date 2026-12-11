//! Session-scoped Named Pipe transport: bounded frames, a listener and a client.

use std::io::{self, Read, Write};
use thiserror::Error;

/// Matches `native-contracts::MAX_FRAME` (256 KiB).
pub const MAX_FRAME: usize = 256 * 1024;

#[derive(Debug, Error)]
pub enum IpcError {
    #[error("invalid endpoint name")]
    InvalidEndpoint,
    #[error("frame payload exceeds MAX_FRAME ({0} bytes)")]
    FrameTooLarge(usize),
    #[error("empty frame payload")]
    EmptyFrame,
    #[error("IPC I/O error: {0}")]
    Io(#[from] io::Error),
}

/// Formats a session-scoped Windows Named Pipe path for a `native.` endpoint (e.g. `host`, `clip`, `run`).
pub fn pipe_path(endpoint: &str, session_id: u32) -> Result<String, IpcError> {
    if endpoint.is_empty()
        || endpoint.len() > 48
        || !endpoint
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(IpcError::InvalidEndpoint);
    }
    Ok(format!(r"\\.\pipe\native.{endpoint}.{session_id}"))
}

/// Writes a single 4-byte little-endian length-prefixed frame.
pub fn write_frame(writer: &mut impl Write, payload: &[u8]) -> Result<(), IpcError> {
    if payload.is_empty() {
        return Err(IpcError::EmptyFrame);
    }
    if payload.len() > MAX_FRAME {
        return Err(IpcError::FrameTooLarge(payload.len()));
    }
    let len = payload.len() as u32;
    writer.write_all(&len.to_le_bytes())?;
    writer.write_all(payload)?;
    writer.flush()?;
    Ok(())
}

/// Reads a single 4-byte little-endian length-prefixed frame.
pub fn read_frame(reader: &mut impl Read) -> Result<Vec<u8>, IpcError> {
    let mut header = [0u8; 4];
    reader.read_exact(&mut header)?;
    let len = u32::from_le_bytes(header) as usize;
    if len == 0 {
        return Err(IpcError::EmptyFrame);
    }
    if len > MAX_FRAME {
        return Err(IpcError::FrameTooLarge(len));
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    Ok(buf)
}

#[cfg(windows)]
mod win {
    use super::{IpcError, MAX_FRAME, pipe_path};
    use std::{
        fs::{File, OpenOptions},
        io,
        os::windows::io::{FromRawHandle, RawHandle},
        time::{Duration, Instant},
    };
    use windows_sys::Win32::{
        Foundation::{
            CloseHandle, ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GetLastError,
            HANDLE, INVALID_HANDLE_VALUE,
        },
        Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX},
        System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT, WaitNamedPipeW,
        },
    };

    fn wide(path: &str) -> Vec<u16> {
        path.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn create_instance(path: &[u16], first: bool) -> io::Result<HANDLE> {
        let open_mode = if first {
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            PIPE_ACCESS_DUPLEX
        };
        let handle = unsafe {
            CreateNamedPipeW(
                path.as_ptr(),
                open_mode,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                MAX_FRAME as u32,
                MAX_FRAME as u32,
                0,
                std::ptr::null(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        Ok(handle)
    }

    /// Connects to a session-scoped pipe, waiting up to `timeout` while every instance is busy.
    pub fn connect_pipe(
        endpoint: &str,
        session_id: u32,
        timeout: Duration,
    ) -> Result<File, IpcError> {
        let path = pipe_path(endpoint, session_id)?;
        let wide_path = wide(&path);
        let deadline = Instant::now() + timeout;
        loop {
            match OpenOptions::new().read(true).write(true).open(&path) {
                Ok(file) => return Ok(file),
                Err(err) if err.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return Err(IpcError::Io(err));
                    }
                    let millis = left.as_millis().clamp(1, u128::from(u32::MAX - 1)) as u32;
                    unsafe { WaitNamedPipeW(wide_path.as_ptr(), millis) };
                }
                Err(err) => return Err(IpcError::Io(err)),
            }
        }
    }

    /// Pipe server that owns the endpoint name for its whole lifetime.
    ///
    /// The first instance is created with `FILE_FLAG_FIRST_PIPE_INSTANCE`, so binding fails if
    /// another process already serves this name. A spare instance always exists between
    /// `accept` calls, so clients never see the name disappear.
    pub struct PipeListener {
        path: Vec<u16>,
        pending: HANDLE,
    }

    // SAFETY: the pending handle is owned exclusively and only used through `&mut self`.
    unsafe impl Send for PipeListener {}

    impl PipeListener {
        pub fn bind(endpoint: &str, session_id: u32) -> Result<Self, IpcError> {
            let path = wide(&pipe_path(endpoint, session_id)?);
            let pending = create_instance(&path, true)?;
            Ok(Self { path, pending })
        }

        /// Blocks until a client connects and returns its stream.
        pub fn accept(&mut self) -> Result<File, IpcError> {
            let connected = unsafe { ConnectNamedPipe(self.pending, std::ptr::null_mut()) };
            if connected == 0 {
                let code = unsafe { GetLastError() };
                // ERROR_NO_DATA: the client connected and already closed. Hand the dead stream
                // to the caller (its first read fails) so the instance is never reused.
                if code != ERROR_PIPE_CONNECTED && code != ERROR_NO_DATA {
                    let err = io::Error::from_raw_os_error(code as i32);
                    let fresh = create_instance(&self.path, false)?;
                    unsafe { CloseHandle(std::mem::replace(&mut self.pending, fresh)) };
                    return Err(IpcError::Io(err));
                }
            }
            let next = create_instance(&self.path, false)?;
            let client = std::mem::replace(&mut self.pending, next);
            // SAFETY: `client` is a connected pipe handle owned by nobody else.
            Ok(unsafe { File::from_raw_handle(client as RawHandle) })
        }
    }

    impl Drop for PipeListener {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.pending);
            }
        }
    }
}

#[cfg(windows)]
pub use win::{PipeListener, connect_pipe};
