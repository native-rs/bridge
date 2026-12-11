//! Portable global hotkey definitions and Win32 registration helpers.

use std::fmt;

/// Modifier bitmask for global hotkeys.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub struct Modifiers(u8);

impl Modifiers {
    pub const NONE: Self = Self(0);
    pub const ALT: Self = Self(1 << 0);
    pub const CTRL: Self = Self(1 << 1);
    pub const SHIFT: Self = Self(1 << 2);
    pub const WIN: Self = Self(1 << 3);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[cfg(windows)]
    pub const fn to_win32(self) -> u32 {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
        };
        let mut flags = MOD_NOREPEAT;
        if self.contains(Self::ALT) {
            flags |= MOD_ALT;
        }
        if self.contains(Self::CTRL) {
            flags |= MOD_CONTROL;
        }
        if self.contains(Self::SHIFT) {
            flags |= MOD_SHIFT;
        }
        if self.contains(Self::WIN) {
            flags |= MOD_WIN;
        }
        flags
    }
}

/// A keyboard shortcut binding (`modifiers` + Windows virtual-key code).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Hotkey {
    pub modifiers: Modifiers,
    pub vk: u32,
}

impl Hotkey {
    pub const fn new(modifiers: Modifiers, vk: u32) -> Self {
        Self { modifiers, vk }
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts = Vec::with_capacity(5);
        if self.modifiers.contains(Modifiers::WIN) {
            parts.push("Win");
        }
        if self.modifiers.contains(Modifiers::CTRL) {
            parts.push("Ctrl");
        }
        if self.modifiers.contains(Modifiers::ALT) {
            parts.push("Alt");
        }
        if self.modifiers.contains(Modifiers::SHIFT) {
            parts.push("Shift");
        }
        for part in parts {
            write!(f, "{part} + ")?;
        }
        write!(f, "VK(0x{:02X})", self.vk)
    }
}
