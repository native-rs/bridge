//! Windows 11 DWM surface helpers (Mica, Mica Alt, Acrylic, rounded corners, dark frame).

/// Supported Windows 11 DWM backdrop materials matching `native-rs/design` v2 tokens.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Backdrop {
    None,
    Mica,
    #[default]
    MicaAlt,
    Acrylic,
}

/// Corner rounding preference for top-level windows and popups.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CornerStyle {
    #[default]
    Round,
    RoundSmall,
    Square,
}

/// Desired native Windows 11 frame appearance.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WindowChrome {
    pub dark_mode: bool,
    pub backdrop: Backdrop,
    pub corners: CornerStyle,
}

#[cfg(windows)]
pub fn apply_chrome(hwnd: windows_sys::Win32::Foundation::HWND, chrome: WindowChrome) {
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows_sys::Win32::Graphics::Dwm::{
        DWMSBT_MAINWINDOW, DWMSBT_NONE, DWMSBT_TABBEDWINDOW, DWMSBT_TRANSIENTWINDOW,
        DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND, DWMWCP_ROUND, DWMWCP_ROUNDSMALL, DwmSetWindowAttribute,
    };

    let dark: i32 = i32::from(chrome.dark_mode);
    let corner = match chrome.corners {
        CornerStyle::Round => DWMWCP_ROUND,
        CornerStyle::RoundSmall => DWMWCP_ROUNDSMALL,
        CornerStyle::Square => DWMWCP_DONOTROUND,
    };
    let backdrop = match chrome.backdrop {
        Backdrop::None => DWMSBT_NONE,
        Backdrop::Mica => DWMSBT_MAINWINDOW,
        Backdrop::MicaAlt => DWMSBT_TABBEDWINDOW,
        Backdrop::Acrylic => DWMSBT_TRANSIENTWINDOW,
    };

    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const dark) as *const c_void,
            size_of::<i32>() as u32,
        );
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&raw const corner) as *const c_void,
            size_of::<i32>() as u32,
        );
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE as u32,
            (&raw const backdrop) as *const c_void,
            size_of::<i32>() as u32,
        );
    }
}
