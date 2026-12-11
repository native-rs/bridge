//! Windows notification area (system tray) icon wrapper.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum TrayError {
    #[error("failed to register Windows tray icon")]
    CreateFailed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrayConfig {
    pub id: u32,
    pub tooltip: String,
    pub callback_message: u32,
}

#[cfg(windows)]
mod win {
    use super::{TrayConfig, TrayError};
    use windows_sys::Win32::{
        Foundation::HWND,
        UI::Shell::{
            NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
        },
    };

    /// RAII Windows system tray icon; removes itself cleanly on drop.
    pub struct TrayIcon {
        hwnd: HWND,
        id: u32,
    }

    impl TrayIcon {
        pub fn create(hwnd: isize, config: &TrayConfig) -> Result<Self, TrayError> {
            let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
            data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            data.hWnd = hwnd as HWND;
            data.uID = config.id;
            data.uFlags = NIF_MESSAGE | NIF_TIP;
            data.uCallbackMessage = config.callback_message;
            for (dst, src) in data.szTip.iter_mut().zip(config.tooltip.encode_utf16()) {
                *dst = src;
            }
            let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
            if ok == 0 {
                return Err(TrayError::CreateFailed);
            }
            Ok(Self {
                hwnd: hwnd as HWND,
                id: config.id,
            })
        }
    }

    impl Drop for TrayIcon {
        fn drop(&mut self) {
            let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
            data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            data.hWnd = self.hwnd;
            data.uID = self.id;
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &data);
            }
        }
    }
}

#[cfg(windows)]
pub use win::TrayIcon;
