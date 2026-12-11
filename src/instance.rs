//! Single-instance naming and Win32 named mutex guard.

/// Error returned when creating or validating an instance guard.
#[derive(Debug, thiserror::Error)]
pub enum InstanceError {
    #[error("invalid native. app identifier")]
    InvalidAppId,
    #[error("another instance is already running")]
    AlreadyRunning,
    #[cfg(windows)]
    #[error("Win32 mutex error: {0}")]
    Os(std::io::Error),
}

/// Validates an application slug (e.g. `clip`, `run`, `path`) and formats a per-user mutex name.
pub fn mutex_name(app_slug: &str) -> Result<String, InstanceError> {
    if app_slug.is_empty()
        || app_slug.len() > 48
        || !app_slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(InstanceError::InvalidAppId);
    }
    Ok(format!("Local\\native.{app_slug}.instance"))
}

#[cfg(windows)]
pub struct SingleInstance {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
impl SingleInstance {
    pub fn acquire(app_slug: &str) -> Result<Self, InstanceError> {
        use std::os::windows::ffi::OsStrExt;
        use std::ptr::null;
        use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
        use windows_sys::Win32::System::Threading::CreateMutexW;

        let name = mutex_name(app_slug)?;
        let wide: Vec<u16> = std::ffi::OsStr::new(&name)
            .encode_wide()
            .chain([0])
            .collect();
        let handle = unsafe { CreateMutexW(null(), 0, wide.as_ptr()) };
        if handle.is_null() {
            return Err(InstanceError::Os(std::io::Error::last_os_error()));
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(handle) };
            return Err(InstanceError::AlreadyRunning);
        }
        Ok(Self { handle })
    }
}

#[cfg(windows)]
impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.handle);
        }
    }
}
