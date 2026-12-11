//! Windows integration and local IPC bridge for the `native.` ecosystem.
//!
//! Keeps background utilities lightweight (thin Win32 event listeners without a GPU context)
//! and provides safe helpers for Windows 11 DWM backdrops, global hotkeys, single-instance
//! guards, and Named Pipe framing compatible with `native-contracts`.

pub mod hotkey;
pub mod instance;
pub mod ipc;
pub mod window;
