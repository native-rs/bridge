//! Local IPC pipe naming and length-prefixed frame I/O compatible with `native-contracts`.

use std::io::{self, Read, Write};

/// Maximum IPC frame payload size (256 KiB), matching `native-contracts::MAX_FRAME`.
pub const MAX_FRAME: usize = 256 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum IpcError {
    #[error("invalid pipe endpoint name")]
    InvalidEndpoint,
    #[error("IPC frame exceeds MAX_FRAME ({0} bytes)")]
    FrameTooLarge(usize),
    #[error("IPC frame is empty")]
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
    let len = (payload.len() as u32).to_le_bytes();
    writer.write_all(&len)?;
    writer.write_all(payload)?;
    writer.flush()?;
    Ok(())
}

/// Reads a single 4-byte little-endian length-prefixed frame, enforcing `MAX_FRAME` before allocating.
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
