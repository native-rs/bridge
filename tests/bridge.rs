use native_bridge::{
    hotkey::{Hotkey, Modifiers},
    instance::{InstanceError, mutex_name},
    ipc::{IpcError, MAX_FRAME, pipe_path, read_frame, write_frame},
    window::{Backdrop, CornerStyle, WindowChrome},
};
use std::io::Cursor;

#[test]
fn pipe_and_mutex_names_reject_invalid_ids() {
    assert_eq!(pipe_path("host", 1).unwrap(), r"\\.\pipe\native.host.1");
    assert_eq!(mutex_name("clip").unwrap(), "Local\\native.clip.instance");
    assert!(matches!(
        pipe_path("../evil", 1),
        Err(IpcError::InvalidEndpoint)
    ));
    assert!(matches!(
        mutex_name("BadName"),
        Err(InstanceError::InvalidAppId)
    ));
}

#[test]
fn ipc_frame_round_trip_and_limits() {
    let mut wire = Vec::new();
    let payload = br#"{"action":"clip.open"}"#;
    write_frame(&mut wire, payload).unwrap();

    let mut cursor = Cursor::new(wire);
    let decoded = read_frame(&mut cursor).unwrap();
    assert_eq!(decoded, payload);

    let oversize = vec![0u8; MAX_FRAME + 1];
    assert!(matches!(
        write_frame(&mut Vec::new(), &oversize),
        Err(IpcError::FrameTooLarge(_))
    ));
    assert!(matches!(
        write_frame(&mut Vec::new(), &[]),
        Err(IpcError::EmptyFrame)
    ));
}

#[test]
fn hotkey_and_chrome_defaults() {
    let shortcut = Hotkey::new(Modifiers::ALT, 0x20);
    assert_eq!(shortcut.to_string(), "Alt + VK(0x20)");

    let chrome = WindowChrome::default();
    assert_eq!(chrome.backdrop, Backdrop::MicaAlt);
    assert_eq!(chrome.corners, CornerStyle::Round);
    assert!(!chrome.dark_mode);
}
