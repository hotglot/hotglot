//! Hotglot — hotkey translator (Tauri 2 backend).
//!
//! Select text in any program and press the hotkey: the translation pops up
//! next to the mouse. The main window is a regular translator with an input
//! field. Between uses Hotglot waits in the tray.

mod autostart;
mod commands;
mod engines;
mod history;
mod hotkeys;
mod i18n;
mod keys;
#[cfg(target_os = "linux")]
mod plasma;
mod popup;
#[cfg(target_os = "linux")]
mod portal;
mod selection;
mod settings;
mod tray;
mod updates;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, RwLock};
use std::time::Duration;

use tauri::{Manager, WindowEvent};

pub struct AppState {
    pub settings: settings::Store,
    pub history: history::History,
    /// Interface language the page chose ("en", "uk", "de"…): tray menu and
    /// dictionary labels from the translation service.
    pub lang: RwLock<String>,
    /// Hotkeys that could not be registered: shown in Settings.
    pub hotkey_errors: Mutex<Vec<hotkeys::HotkeyError>>,
    /// Started with `--hidden` (autostart): the window stays in the tray.
    pub start_hidden: AtomicBool,
    /// The main page has rendered and asked to be shown.
    pub page_ready: AtomicBool,
}

impl AppState {
    pub fn lang(&self) -> String {
        self.lang.read().unwrap().clone()
    }
}

/// Tauri's default WebView2 arguments, plus software rendering unless the user
/// turned hardware acceleration on (the GPU process alone costs ~100 MB).
fn webview_args(hardware_acceleration: bool) -> String {
    let mut args = String::from("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection");
    if !hardware_acceleration {
        args.push_str(" --disable-gpu");
    }
    args
}

/// Builds a window declared in tauri.conf.json with `"create": false`: all
/// windows must get the same WebView2 arguments, they share one browser process.
fn build_window(
    app: &tauri::App,
    label: &str,
    _args: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let cfg = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == label)
        .cloned()
        .ok_or_else(|| format!("window `{label}` is missing in tauri.conf.json"))?;
    let builder = tauri::WebviewWindowBuilder::from_config(app.handle(), &cfg)?;
    #[cfg(windows)]
    let builder = builder.additional_browser_args(_args);
    let _window = builder.build()?;
    #[cfg(target_os = "linux")]
    if label == "popup" {
        plasma::attach(&_window);
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // ureq is built without its own crypto (aws-lc needs cmake/nasm): ring.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let args: Vec<String> = std::env::args().collect();
    // Started by a system shortcut (`--selection`): that action, no window.
    let first_action = hotkeys::Action::from_args(&args);
    let start_hidden = first_action.is_some() || args.iter().skip(1).any(|a| a == "--hidden");
    #[cfg(target_os = "linux")]
    portal::identify();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            match hotkeys::Action::from_args(&args) {
                Some(action) => hotkeys::fire(app, action),
                None => tray::show_main(app),
            }
        }))
        .plugin(hotkeys::plugin())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            // Restarted by an automatic update: back into the tray, where it was.
            let start_hidden = start_hidden || updates::take_start_hidden(app.handle());
            let store = settings::Store::load(app.path().app_config_dir()?);
            let args = webview_args(store.get().hardware_acceleration);
            app.manage(AppState {
                settings: store,
                history: history::History::new(app.path().app_data_dir()?),
                lang: RwLock::new("en".into()),
                hotkey_errors: Mutex::new(Vec::new()),
                start_hidden: AtomicBool::new(start_hidden),
                page_ready: AtomicBool::new(false),
            });
            build_window(app, "main", &args)?;
            // Made at startup, so the first hotkey press shows it at once.
            build_window(app, "popup", &args)?;
            tray::create(app.handle())?;
            hotkeys::start(app.handle());
            updates::start(app.handle());
            autostart::start(app.handle());
            if let Some(action) = first_action {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    // The page must be there to receive the text.
                    for _ in 0..50 {
                        if handle.state::<AppState>().page_ready.load(Ordering::SeqCst) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    hotkeys::fire(&handle, action);
                });
            }

            // The page shows the main window once drawn; this is a safety net
            // in case it never does.
            if !start_hidden {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(5));
                    if !handle.state::<AppState>().page_ready.load(Ordering::SeqCst) {
                        tray::show_main(&handle);
                    }
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => match window.label() {
                "popup" => {
                    api.prevent_close();
                    popup::hide(window);
                }
                "main" => {
                    if window.state::<AppState>().settings.get().close_to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        // The hidden popup would keep the app running otherwise.
                        window.app_handle().exit(0);
                    }
                }
                _ => {}
            },
            WindowEvent::Focused(false) if window.label() == "popup" => popup::focus_lost(window),
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            autostart::autostart_get,
            autostart::autostart_set,
            commands::platform,
            commands::settings_get,
            commands::settings_set,
            commands::hotkey_errors,
            commands::hotkeys_suspend,
            commands::hotkey_mode,
            commands::hotkeys_configure,
            commands::set_ui_language,
            commands::translate,
            commands::engine_models,
            commands::ai_prompt,
            commands::keys_status,
            commands::key_set,
            commands::open_url,
            commands::open_settings,
            commands::history_list,
            commands::history_add,
            commands::history_remove,
            commands::history_clear,
            commands::copy_text,
            commands::main_ready,
            commands::open_main,
            commands::app_quit,
            popup::popup_text,
            popup::popup_fit,
            popup::popup_pin,
            popup::popup_hide,
            updates::update_check,
            updates::update_found,
            updates::update_install,
            updates::update_installed,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Hotglot");
}
