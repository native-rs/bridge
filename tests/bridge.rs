use native_bridge::{
    autostart::{AutostartError, validate_entry_name},
    hotkey::{Hotkey, Modifiers},
    instance::{InstanceError, mutex_name},
    ipc::{IpcError, MAX_FRAME, pipe_path, read_frame, write_frame},
    theme::SystemTheme,
    tray::TrayConfig,
    window::{Backdrop, CornerStyle, WindowChrome},
};
use std::io::Cursor;

#[test]
fn pipe_mutex_and_autostart_names_reject_invalid_ids() {
    assert_eq!(pipe_path("host", 1).unwrap(), r"\\.\pipe\native.host.1");
    assert_eq!(mutex_name("clip").unwrap(), "Local\\native.clip.instance");
    assert!(validate_entry_name("native.clip").is_ok());
    assert!(matches!(
        pipe_path("../evil", 1),
        Err(IpcError::InvalidEndpoint)
    ));
    assert!(matches!(
        mutex_name("BadName"),
        Err(InstanceError::InvalidAppId)
    ));
    assert!(matches!(
        validate_entry_name("bad/name"),
        Err(AutostartError::InvalidName)
    ));
}

#[test]
fn ipc_frame_round_trip_and_limits() {
    let mut buf = Cursor::new(Vec::new());
    write_frame(&mut buf, b"hello native.").unwrap();
    buf.set_position(0);
    assert_eq!(read_frame(&mut buf).unwrap(), b"hello native.");

    let mut empty = Cursor::new(Vec::new());
    assert!(matches!(
        write_frame(&mut empty, b""),
        Err(IpcError::EmptyFrame)
    ));

    let big = vec![0u8; MAX_FRAME + 1];
    assert!(matches!(
        write_frame(&mut empty, &big),
        Err(IpcError::FrameTooLarge(_))
    ));
}

#[test]
fn hotkey_tray_theme_and_chrome_defaults() {
    let hk = Hotkey {
        id: 1,
        modifiers: Modifiers {
            win: true,
            shift: true,
            ..Default::default()
        },
        vk: 0x56,
    };
    assert_eq!(hk.modifiers.to_win32(), 0x4000 | 0x0008 | 0x0004);
    let chrome = WindowChrome::default();
    assert_eq!(chrome.backdrop, Backdrop::MicaAlt);
    assert_eq!(chrome.corners, CornerStyle::Round);
    assert_ne!(SystemTheme::Light, SystemTheme::Dark);
    let tray = TrayConfig {
        id: 1,
        tooltip: "native. Clip".to_string(),
        callback_message: 0x8001,
        icon_handle: None,
    };
    assert_eq!(tray.id, 1);
}
