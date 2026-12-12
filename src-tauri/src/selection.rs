//! Takes the text selected in the program in front.
//!
//! Windows and macOS have no common way to read another program's selection,
//! so Hotglot does what the user would: presses Ctrl+C (Cmd+C), reads the
//! clipboard and puts the old clipboard text back. Linux keeps the selection
//! in the PRIMARY clipboard, which is read directly.

/// The selected text, or `None` when nothing is selected.
pub fn grab() -> Option<String> {
    platform::grab().filter(|t| !t.trim().is_empty())
}

#[cfg(windows)]
mod platform {
    use std::time::{Duration, Instant};

    use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
        VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    };

    /// Virtual key of C: the same whatever the keyboard layout.
    const VK_C: VIRTUAL_KEY = 0x43;
    /// The hotkey's modifiers are still held: Ctrl+C would arrive as Ctrl+Alt+C.
    const RELEASE_WAIT: Duration = Duration::from_millis(1000);
    /// How long the program in front gets to put the selection on the clipboard.
    const COPY_WAIT: Duration = Duration::from_millis(600);

    fn down(vk: VIRTUAL_KEY) -> bool {
        unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 }
    }

    fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn clipboard_seq() -> u32 {
        unsafe { GetClipboardSequenceNumber() }
    }

    /// The program that copied may still hold the clipboard open for a moment.
    fn read_text(clipboard: &mut arboard::Clipboard) -> Option<String> {
        for _ in 0..10 {
            match clipboard.get_text() {
                Ok(t) => return Some(t),
                Err(arboard::Error::ContentNotAvailable) => return None,
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        }
        None
    }

    pub fn grab() -> Option<String> {
        let start = Instant::now();
        while [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
            .into_iter()
            .any(down)
            && start.elapsed() < RELEASE_WAIT
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        // Still held: let go of Alt and Shift for the program (not of Win:
        // that would open Start).
        let mut keys: Vec<INPUT> = [VK_MENU, VK_SHIFT]
            .into_iter()
            .filter(|&vk| down(vk))
            .map(|vk| key(vk, true))
            .collect();
        keys.extend([
            key(VK_CONTROL, false),
            key(VK_C, false),
            key(VK_C, true),
            key(VK_CONTROL, true),
        ]);

        let mut clipboard = arboard::Clipboard::new().ok()?;
        let before = clipboard.get_text().ok();
        let seq = clipboard_seq();
        unsafe {
            SendInput(
                keys.len() as u32,
                keys.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
        }
        let start = Instant::now();
        while clipboard_seq() == seq {
            if start.elapsed() > COPY_WAIT {
                // Nothing selected, or the program does not copy.
                return None;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        let text = read_text(&mut clipboard);
        // Non-text content (a picture, files) cannot be put back yet.
        if let Some(before) = before {
            let _ = clipboard.set_text(before);
        }
        text
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::time::{Duration, Instant};

    use enigo::{Direction, Enigo, Key, Keyboard, Settings};

    /// kVK_ANSI_C: the C key whatever the keyboard layout.
    const KEY_C: u32 = 8;
    const COPY_WAIT: Duration = Duration::from_millis(600);

    pub fn grab() -> Option<String> {
        let mut clipboard = arboard::Clipboard::new().ok()?;
        let before = clipboard.get_text().ok();
        let _ = clipboard.clear();
        let mut enigo = Enigo::new(&Settings::default()).ok()?;
        for k in [Key::Control, Key::Alt, Key::Shift] {
            let _ = enigo.key(k, Direction::Release);
        }
        let _ = enigo.key(Key::Meta, Direction::Press);
        let _ = enigo.key(Key::Other(KEY_C), Direction::Click);
        let _ = enigo.key(Key::Meta, Direction::Release);
        let start = Instant::now();
        let text = loop {
            if let Ok(t) = clipboard.get_text() {
                if !t.is_empty() {
                    break Some(t);
                }
            }
            if start.elapsed() > COPY_WAIT {
                break None;
            }
            std::thread::sleep(Duration::from_millis(15));
        };
        if let Some(before) = before {
            let _ = clipboard.set_text(before);
        }
        text
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use arboard::{GetExtLinux, LinuxClipboardKind};
    use wl_clipboard_rs::paste::{get_mime_types, ClipboardType, Seat};

    /// KDE's clipboard history refills an emptied selection with the last
    /// copied text and marks it with this type. It is not what the user
    /// selected: translating it would show some old clipboard text.
    const KLIPPER_REFILL: &str = "application/x-kde-onlyReplaceEmpty";

    pub fn grab() -> Option<String> {
        if refilled() {
            return None;
        }
        arboard::Clipboard::new()
            .ok()?
            .get()
            .clipboard(LinuxClipboardKind::Primary)
            .text()
            .ok()
    }

    /// Wayland desktops with the data-control protocol (KDE, wlroots) list
    /// the types; elsewhere this finds nothing and the selection is taken as is.
    fn refilled() -> bool {
        std::env::var_os("WAYLAND_DISPLAY").is_some()
            && get_mime_types(ClipboardType::Primary, Seat::Unspecified)
                .is_ok_and(|types| types.contains(KLIPPER_REFILL))
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod platform {
    pub fn grab() -> Option<String> {
        None
    }
}
