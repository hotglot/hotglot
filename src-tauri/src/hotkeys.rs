//! Global hotkeys: one translates the selected text, the other opens the window.
//!
//! Hotglot registers them itself, except on Wayland: there the desktop holds
//! them (see `portal`), or the user binds Hotglot's command-line flags to keys
//! in the system settings.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::RwLock;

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

/// Who holds the hotkeys, for Settings and the hints.
#[derive(Clone, Serialize, PartialEq)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Mode {
    /// Hotglot registers them (Windows, macOS, Linux on X11).
    Own,
    /// Wayland: the desktop holds them. Its names for the keys; empty: none set.
    Desktop { selection: String, window: String },
    /// Wayland without the GlobalShortcuts portal: commands to bind to keys in
    /// the system settings.
    Commands { selection: String, window: String },
}

static MODE: RwLock<Mode> = RwLock::new(Mode::Own);

pub fn mode() -> Mode {
    MODE.read().unwrap().clone()
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn set_mode(app: &AppHandle, mode: Mode) {
    *MODE.write().unwrap() = mode;
    tray::refresh(app);
    let _ = app.emit("hotkeys-changed", ());
}

#[derive(Clone, Copy)]
pub enum Action {
    /// Translate the selected text in the popup.
    Selection,
    /// The main window, with the selected text.
    Window,
}

impl Action {
    pub fn id(self) -> &'static str {
        match self {
            Action::Selection => "selection",
            Action::Window => "window",
        }
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn from_id(id: &str) -> Option<Action> {
        [Action::Selection, Action::Window]
            .into_iter()
            .find(|a| a.id() == id)
    }

    /// `hotglot --selection`: what a system shortcut runs.
    fn flag(self) -> String {
        format!("--{}", self.id())
    }

    /// The action asked for on the command line, if any.
    pub fn from_args(args: &[String]) -> Option<Action> {
        [Action::Selection, Action::Window]
            .into_iter()
            .find(|a| args.iter().skip(1).any(|arg| *arg == a.flag()))
    }

    /// The whole command, with the path a system shortcut can run.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    fn command(self) -> String {
        format!("{} {}", exe(), self.flag())
    }
}

/// Hotglot's program file. An AppImage runs from a temporary mount that is
/// gone once it quits: the file itself must be called.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn program() -> String {
    std::env::var("APPIMAGE")
        .ok()
        .filter(|p| !p.is_empty())
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .map(|p| p.display().to_string())
        })
        .unwrap_or_else(|| "hotglot".into())
}

/// Hotglot's program file as a command line starts it, quoted if need be.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn exe() -> String {
    let exe = program();
    if exe.contains(' ') {
        format!("\"{exe}\"")
    } else {
        exe
    }
}

/// A selection grab is under way: a repeated press waits for it.
static GRABBING: AtomicBool = AtomicBool::new(false);

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            let s = app.state::<AppState>().settings.get();
            if same(shortcut, &s.hotkey_selection) {
                fire(app, Action::Selection);
            } else if same(shortcut, &s.hotkey_window) {
                fire(app, Action::Window);
            }
        })
        .build()
}

/// A hotkey was pressed, or a system shortcut ran Hotglot with its flag.
pub fn fire(app: &AppHandle, action: Action) {
    crate::updates::touch();
    match action {
        Action::Selection => with_selection(app, |app, text| match text {
            Some(text) => popup::open(app, text),
            // Nothing selected: the window with its input field instead.
            None => open_window(app, None),
        }),
        Action::Window => with_selection(app, open_window),
    }
}

/// Registers the hotkeys at startup, or on Wayland hands them to the desktop.
pub fn start(app: &AppHandle) {
    #[cfg(target_os = "linux")]
    if crate::portal::wayland() {
        // Until the portal answers, and for good if there is none.
        *MODE.write().unwrap() = Mode::Commands {
            selection: Action::Selection.command(),
            window: Action::Window.command(),
        };
        tauri::async_runtime::spawn(crate::portal::run(app.clone()));
        return;
    }
    apply(app);
}

/// The selection hotkey as the user knows it: for the tray's tooltip.
pub fn selection_key(app: &AppHandle) -> String {
    match mode() {
        Mode::Own => app.state::<AppState>().settings.get().hotkey_selection,
        Mode::Desktop { selection, .. } => selection,
        Mode::Commands { .. } => String::new(),
    }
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
    if mode() != Mode::Own {
        return;
    }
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
    if mode() != Mode::Own {
        return;
    }
    if on {
        let _ = app.global_shortcut().unregister_all();
    } else {
        apply(app);
    }
}
