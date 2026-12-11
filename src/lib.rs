//! Low-level Windows 11 integration and local IPC layer for the `native.` ecosystem.
//!
//! Keeps background processes lightweight (Win32-only, zero GPU context until a window is shown),
//! provides session-scoped Named Pipe IPC, RAII global hotkeys, tray icon, per-user autostart,
//! system theme detection, single-instance locking, and Win11 DWM Mica/corner styling.

pub mod autostart;
pub mod hotkey;
pub mod instance;
pub mod ipc;
pub mod theme;
pub mod tray;
pub mod window;
