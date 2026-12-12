//! Commands the pages call.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::engines::{self, Model, Translation};
use crate::history::Entry;
use crate::hotkeys::{self, HotkeyError};
use crate::settings::Settings;
use crate::{keys, tray, AppState};

#[tauri::command]
pub fn platform() -> &'static str {
    std::env::consts::OS
}

#[tauri::command]
pub fn settings_get(state: State<AppState>) -> Settings {
    state.settings.get()
}

/// Saves the settings and tells every window; returns the hotkeys that could
/// not be registered.
#[tauri::command]
pub fn settings_set(
    app: AppHandle,
    state: State<AppState>,
    settings: Settings,
) -> Result<Vec<HotkeyError>, String> {
    let old = state.settings.get();
    state
        .settings
        .set(settings.clone())
        .map_err(|e| e.to_string())?;
    if old.hotkey_selection != settings.hotkey_selection
        || old.hotkey_window != settings.hotkey_window
    {
        hotkeys::apply(&app);
        tray::refresh(&app);
    }
    let _ = app.emit("settings-changed", &settings);
    Ok(state.hotkey_errors.lock().unwrap().clone())
}

#[tauri::command]
pub fn hotkey_errors(state: State<AppState>) -> Vec<HotkeyError> {
    state.hotkey_errors.lock().unwrap().clone()
}

#[tauri::command]
pub fn hotkeys_suspend(app: AppHandle, on: bool) {
    hotkeys::suspend(&app, on);
}

#[tauri::command]
pub fn hotkey_mode() -> hotkeys::Mode {
    hotkeys::mode()
}

/// Wayland: the desktop's dialog for Hotglot's hotkeys.
#[tauri::command]
pub async fn hotkeys_configure(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    crate::portal::configure(&app)
        .await
        .map_err(|e| e.to_string())?;
    let _ = app;
    Ok(())
}

#[tauri::command]
pub fn set_ui_language(app: AppHandle, state: State<AppState>, lang: String) {
    *state.lang.write().unwrap() = lang;
    tray::refresh(&app);
}

/// Runs a blocking job (network, keychain) off the main thread.
async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|e| e.to_string())?
}

/// `engine`: this service only, without the fallback (the "Check" button).
#[tauri::command]
pub async fn translate(
    state: State<'_, AppState>,
    text: String,
    from: String,
    to: String,
    second: String,
    engine: Option<String>,
) -> Result<Translation, String> {
    crate::updates::touch();
    let ui = state.lang();
    let settings = state.settings.get();
    blocking(move || {
        engines::translate(
            &settings,
            &text,
            &from,
            &to,
            &second,
            &ui,
            engine.as_deref(),
        )
    })
    .await
}

/// The models an AI service offers.
#[tauri::command]
pub async fn engine_models(
    state: State<'_, AppState>,
    engine: String,
) -> Result<Vec<Model>, String> {
    let settings = state.settings.get();
    blocking(move || engines::models(&engine, &settings)).await
}

/// The AI services' default rules and the whole instructions, for Settings.
#[tauri::command]
pub fn ai_prompt(state: State<AppState>, to: String, second: String) -> engines::AiPrompt {
    engines::ai_prompt(&state.settings.get(), &to, &second)
}

/// Which services have an API key: "saved" or "env".
#[tauri::command]
pub async fn keys_status() -> Result<HashMap<String, String>, String> {
    blocking(|| Ok(keys::status())).await
}

/// Saves a service's API key in the system keychain; empty removes it.
#[tauri::command]
pub async fn key_set(app: AppHandle, engine: String, key: String) -> Result<(), String> {
    blocking(move || keys::set(&engine, &key)).await?;
    // Both windows offer only the services that are ready.
    let _ = app.emit("keys-changed", ());
    Ok(())
}

/// The main window with Settings open (from the popup's service list). The
/// popup's text goes along: it stays in the window under Settings.
#[tauri::command]
pub fn open_settings(app: AppHandle, text: Option<String>) {
    tray::show_main(&app);
    if let Some(text) = text.filter(|t| !t.is_empty()) {
        let _ = app.emit_to("main", "main-text", text);
    }
    let _ = app.emit_to("main", "open-settings", ());
}

#[tauri::command]
pub async fn history_list(app: AppHandle) -> Result<Vec<Entry>, String> {
    blocking(move || Ok(app.state::<AppState>().history.list())).await
}

/// Keeps a translation, if history is on, and gives its id: the next one of
/// the same edit passes it as `replace`.
#[tauri::command]
pub async fn history_add(
    app: AppHandle,
    entry: Entry,
    replace: Option<u64>,
) -> Result<Option<u64>, String> {
    if !app.state::<AppState>().settings.get().history {
        return Ok(None);
    }
    if entry.text.trim().is_empty() || entry.translation.trim().is_empty() {
        return Ok(None);
    }
    let handle = app.clone();
    let id = blocking(move || {
        handle
            .state::<AppState>()
            .history
            .add(entry, replace)
            .map_err(|e| e.to_string())
    })
    .await?;
    let _ = app.emit("history-changed", ());
    Ok(Some(id))
}

#[tauri::command]
pub async fn history_remove(app: AppHandle, id: u64) -> Result<(), String> {
    let handle = app.clone();
    blocking(move || {
        handle
            .state::<AppState>()
            .history
            .remove(id)
            .map_err(|e| e.to_string())
    })
    .await?;
    let _ = app.emit("history-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn history_clear(app: AppHandle) -> Result<(), String> {
    let handle = app.clone();
    blocking(move || {
        handle
            .state::<AppState>()
            .history
            .clear()
            .map_err(|e| e.to_string())
    })
    .await?;
    let _ = app.emit("history-changed", ());
    Ok(())
}

/// Opens a web page in the browser: where to get a key, and the like.
#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("url".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

/// Kept for the app's lifetime: on Linux the copied text lives only as long
/// as its clipboard owner.
static CLIPBOARD: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

#[tauri::command]
pub fn copy_text(text: String) -> Result<(), String> {
    let mut slot = CLIPBOARD.lock().unwrap();
    if slot.is_none() {
        *slot = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
    }
    slot.as_mut()
        .unwrap()
        .set_text(text)
        .map_err(|e| e.to_string())
}

/// The main page is drawn: show the window, unless started into the tray.
#[tauri::command]
pub fn main_ready(app: AppHandle, state: State<AppState>) {
    state.page_ready.store(true, Ordering::SeqCst);
    if state.start_hidden.swap(false, Ordering::SeqCst) {
        return;
    }
    tray::show_main(&app);
}

/// "Open in the window" from the popup: the main window with that text.
#[tauri::command]
pub fn open_main(app: AppHandle, text: Option<String>) {
    tray::show_main(&app);
    if let Some(text) = text {
        let _ = app.emit_to("main", "main-text", text);
    }
}

#[tauri::command]
pub fn app_quit(app: AppHandle) {
    app.exit(0);
}
