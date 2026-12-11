//! Session-scoped Windows Named Pipe framing (`MAX_FRAME = 256 KiB`) and server/client helpers.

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
    };
    use windows_sys::Win32::{
        Foundation::{ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE},
        Storage::FileSystem::PIPE_ACCESS_DUPLEX,
        System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
        },
    };

    /// Connects to a local session-scoped `native.` Named Pipe server.
    pub fn connect_pipe(endpoint: &str, session_id: u32) -> Result<File, IpcError> {
        let path = pipe_path(endpoint, session_id)?;
        Ok(OpenOptions::new().read(true).write(true).open(path)?)
    }

    /// Creates a local-only Named Pipe instance and waits for one client connection.
    pub fn accept_pipe_once(endpoint: &str, session_id: u32) -> Result<File, IpcError> {
        let path = pipe_path(endpoint, session_id)?;
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let handle = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                MAX_FRAME as u32,
                MAX_FRAME as u32,
                0,
                std::ptr::null(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(IpcError::Io(io::Error::last_os_error()));
        }
        let connected = unsafe { ConnectNamedPipe(handle, std::ptr::null_mut()) };
        if connected == 0 && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED {
            let err = io::Error::last_os_error();
            unsafe { windows_sys::Win32::Foundation::CloseHandle(handle) };
            return Err(IpcError::Io(err));
        }
        // SAFETY: `handle` is a valid owned OS pipe handle.
        let file = unsafe { File::from_raw_handle(handle as RawHandle) };
        Ok(file)
    }
}

#[cfg(windows)]
pub use win::{accept_pipe_once, connect_pipe};
