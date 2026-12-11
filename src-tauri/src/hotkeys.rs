//! Global hotkeys: one translates the selected text, the other opens the window.

use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::{popup, selection, tray, AppState};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyError {
    /// "selection" or "window".
    pub which: String,
    pub key: String,
    /// "invalid": not a key combination; "busy": another program or the
    /// system holds it.
    pub reason: String,
}

/// A selection grab is under way: a repeated press waits for it.
static GRABBING: AtomicBool = AtomicBool::new(false);

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            crate::updates::touch();
            let s = app.state::<AppState>().settings.get();
            if same(shortcut, &s.hotkey_selection) {
                with_selection(app, |app, text| match text {
                    Some(text) => popup::open(app, text),
                    // Nothing selected: the window with its input field instead.
                    None => open_window(app, None),
                });
            } else if same(shortcut, &s.hotkey_window) {
                with_selection(app, open_window);
            }
        })
        .build()
}

fn same(shortcut: &Shortcut, combo: &str) -> bool {
    combo
        .parse::<Shortcut>()
        .is_ok_and(|s| s.id() == shortcut.id())
}

/// Reads the selected text of the program in front (before any window of
/// ours takes the focus from it), then hands it on; one press at a time.
fn with_selection(app: &AppHandle, then: fn(&AppHandle, Option<String>)) {
    if GRABBING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let text = selection::grab();
        GRABBING.store(false, Ordering::SeqCst);
        then(&app, text);
    });
}

/// The translator window: with the selected text, or empty with the cursor
/// in its input field.
fn open_window(app: &AppHandle, text: Option<String>) {
    tray::show_main(app);
    match text {
        Some(text) => {
            let _ = app.emit_to("main", "main-text", text);
        }
        None => {
            let _ = app.emit_to("main", "focus-input", ());
        }
    }
}

/// (Re)registers both hotkeys from the settings; failures are kept for the
/// Settings page.
pub fn apply(app: &AppHandle) {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let state = app.state::<AppState>();
    let s = state.settings.get();
    let mut errors = Vec::new();
    for (which, key) in [
        ("selection", s.hotkey_selection.trim()),
        ("window", s.hotkey_window.trim()),
    ] {
        if key.is_empty() {
            continue;
        }
        let reason = match key.parse::<Shortcut>() {
            Err(_) => Some("invalid"),
            Ok(sc) => gs.register(sc).err().map(|_| "busy"),
        };
        if let Some(reason) = reason {
            errors.push(HotkeyError {
                which: which.into(),
                key: key.into(),
                reason: reason.into(),
            });
        }
    }
    *state.hotkey_errors.lock().unwrap() = errors;
}

/// While a new combination is being recorded in Settings, the old ones must
/// not fire.
pub fn suspend(app: &AppHandle, on: bool) {
    if on {
        let _ = app.global_shortcut().unregister_all();
    } else {
        apply(app);
    }
}
