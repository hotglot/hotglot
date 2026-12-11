//! Updates from the project's GitHub releases. The updater plugin reads
//! `latest.json` of the latest release; every package is signed with the
//! project's key and checked against `pubkey` in tauri.conf.json before it is
//! installed.
//!
//! Two ways, by the setting: "ask" shows the new version and waits for a
//! click; "auto" downloads it in the background and installs it once Hotglot
//! is not in use, restarting into the tray.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::AppState;

/// The update the last check found.
static FOUND: Mutex<Option<Update>> = Mutex::new(None);
/// Its package, downloaded and verified ahead in "auto" mode: (version, bytes).
static READY: Mutex<Option<(String, Vec<u8>)>> = Mutex::new(None);
/// "auto" is downloading the package or waiting for a quiet moment.
static WAITING: AtomicBool = AtomicBool::new(false);
/// The background download failed: the user is asked instead.
static AUTO_FAILED: AtomicBool = AtomicBool::new(false);
/// When Hotglot was last used (a hotkey, a translation), in seconds.
static LAST_USE: AtomicU64 = AtomicU64::new(0);
/// This run is a newer version than the last one: "Hotglot X installed".
static INSTALLED: Mutex<Option<String>> = Mutex::new(None);

const HOUR: u64 = 3600;
/// No window shown and no use for this long: a quiet moment to install.
const IDLE: u64 = 5 * 60;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    version: String,
    /// Release notes (Markdown), from CHANGELOG.md through the release text.
    notes: String,
    /// Hotglot installs it by itself when not in use.
    auto: bool,
    /// Downloaded and verified: only the quiet moment is missing.
    ready: bool,
}

fn info(app: &AppHandle, u: &Update) -> Info {
    let ready = READY
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|(v, _)| *v == u.version);
    Info {
        version: u.version.clone(),
        notes: u.body.clone().unwrap_or_default(),
        auto: auto(app) && !AUTO_FAILED.load(Ordering::SeqCst),
        ready,
    }
}

/// Installing by itself: the setting says so, and this package installs
/// without questions. Linux packages need the user's password, an MSI may
/// need an administrator.
fn auto(app: &AppHandle) -> bool {
    app.state::<AppState>().settings.get().update_install == "auto"
        && !matches!(
            bundle_type(),
            Some(BundleType::Deb | BundleType::Rpm | BundleType::Pacman | BundleType::Msi)
        )
}

/// Hotglot is in use: an automatic update waits.
pub fn touch() {
    LAST_USE.store(now(), Ordering::Relaxed);
}

fn quiet(app: &AppHandle) -> bool {
    let shown = |label: &str| {
        app.get_webview_window(label)
            .is_some_and(|w| w.is_visible().unwrap_or(true))
    };
    !shown("main")
        && !shown("popup")
        && now().saturating_sub(LAST_USE.load(Ordering::Relaxed)) >= IDLE
}

/// How long after the last check the next one is due; None: only by hand.
fn interval(setting: &str) -> Option<u64> {
    match setting {
        "daily" => Some(24 * HOUR),
        "weekly" => Some(7 * 24 * HOUR),
        _ => None,
    }
}

/// A check is due when the interval has passed since the last one (or the
/// clock went back).
fn due(setting: &str, last: u64, now: u64) -> bool {
    interval(setting).is_some_and(|every| now < last || now - last >= every)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// A small file of ours, apart from the settings, which the page writes whole.
fn data_file(app: &AppHandle, name: &str) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join(name))
}

fn write(app: &AppHandle, name: &str, text: &str) {
    if let Some(p) = data_file(app, name) {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(p, text);
    }
}

fn read(app: &AppHandle, name: &str) -> Option<String> {
    let text = std::fs::read_to_string(data_file(app, name)?).ok()?;
    Some(text.trim().to_string())
}

/// "1.10.0" is newer than "1.9.2"; a pre-release counts as its base version.
fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Vec<u64> {
        let base = v.split(['-', '+']).next().unwrap_or("");
        base.split('.').map(|p| p.parse().unwrap_or(0)).collect()
    };
    parts(a) > parts(b)
}

/// Started by an automatic update: back into the tray, where it was.
pub fn take_start_hidden(app: &AppHandle) -> bool {
    data_file(app, "start-hidden").is_some_and(|p| std::fs::remove_file(p).is_ok())
}

/// Checks in the background: shortly after start, then hourly it looks
/// whether a check is due by the setting, so "weekly" holds across restarts.
/// Debug builds skip it: their version number means nothing.
pub fn start(app: &AppHandle) {
    let current = app.package_info().version.to_string();
    if read(app, "last-version").is_some_and(|before| newer(&current, &before)) {
        *INSTALLED.lock().unwrap() = Some(current.clone());
    }
    write(app, "last-version", &current);

    if cfg!(debug_assertions) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(15));
        loop {
            let setting = app.state::<AppState>().settings.get().updates;
            let last = read(&app, "last-update-check").and_then(|s| s.parse().ok());
            if due(&setting, last.unwrap_or(0), now()) {
                if let Err(e) = tauri::async_runtime::block_on(check(&app)) {
                    eprintln!("update check failed: {e}");
                }
            }
            std::thread::sleep(Duration::from_secs(HOUR));
        }
    });
}

async fn check(app: &AppHandle) -> Result<Option<Info>, String> {
    let update = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?;
    write(app, "last-update-check", &now().to_string());
    *FOUND.lock().unwrap() = update.clone();
    let Some(update) = update else {
        return Ok(None);
    };
    if auto(app) {
        install_when_quiet(app);
    }
    let found = info(app, &update);
    let _ = app.emit_to("main", "update-available", &found);
    Ok(Some(found))
}

/// "auto": downloads the package in the background, then installs it at the
/// first quiet moment. Switched to "ask" meanwhile: it waits for the click.
fn install_when_quiet(app: &AppHandle) {
    if WAITING.swap(true, Ordering::SeqCst) {
        return;
    }
    AUTO_FAILED.store(false, Ordering::SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        let result = (|| -> Result<(), String> {
            let update = FOUND.lock().unwrap().clone().ok_or("no update")?;
            let have = READY
                .lock()
                .unwrap()
                .as_ref()
                .is_some_and(|(v, _)| *v == update.version);
            if !have {
                let bytes = tauri::async_runtime::block_on(update.download(|_, _| {}, || {}))
                    .map_err(|e| e.to_string())?;
                *READY.lock().unwrap() = Some((update.version.clone(), bytes));
                let _ = app.emit_to("main", "update-available", info(&app, &update));
            }
            loop {
                std::thread::sleep(Duration::from_secs(60));
                if !auto(&app) {
                    return Ok(());
                }
                if quiet(&app) {
                    return tauri::async_runtime::block_on(install(&app, true));
                }
            }
        })();
        WAITING.store(false, Ordering::SeqCst);
        if let Err(e) = result {
            eprintln!("automatic update failed: {e}");
            AUTO_FAILED.store(true, Ordering::SeqCst);
            if let Some(u) = FOUND.lock().unwrap().as_ref() {
                let _ = app.emit_to("main", "update-available", info(&app, u));
            }
        }
    });
}

/// Installs the found version and restarts: the package downloaded ahead,
/// or now, with progress to the main window as `update-progress`
/// [received, total]. On Windows the installer closes Hotglot and starts the
/// new version itself. `quietly`: the new version starts in the tray.
async fn install(app: &AppHandle, quietly: bool) -> Result<(), String> {
    let update = FOUND.lock().unwrap().clone().ok_or("no update")?;
    let ahead = READY
        .lock()
        .unwrap()
        .take()
        .filter(|(v, _)| *v == update.version);
    let bytes = match ahead {
        Some((_, bytes)) => bytes,
        None => {
            let progress = app.clone();
            let mut received = 0u64;
            update
                .download(
                    move |chunk, total| {
                        received += chunk as u64;
                        let _ = progress.emit_to("main", "update-progress", (received, total));
                    },
                    || {},
                )
                .await
                .map_err(|e| e.to_string())?
        }
    };
    if quietly {
        write(app, "start-hidden", "");
    }
    if let Err(e) = update.install(&bytes) {
        if let Some(p) = data_file(app, "start-hidden") {
            let _ = std::fs::remove_file(p);
        }
        *READY.lock().unwrap() = Some((update.version.clone(), bytes));
        return Err(e.to_string());
    }
    app.restart()
}

/// "Check now" in Settings; also after the user picks "auto", so it starts.
#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Option<Info>, String> {
    check(&app).await
}

/// An update found before the page was ready to hear about it.
#[tauri::command]
pub fn update_found(app: AppHandle) -> Option<Info> {
    FOUND.lock().unwrap().as_ref().map(|u| info(&app, u))
}

/// "Install and restart".
#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), String> {
    install(&app, false).await
}

/// The version this run was updated to, if it was.
#[tauri::command]
pub fn update_installed() -> Option<String> {
    INSTALLED.lock().unwrap().clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_fall_due_by_the_setting() {
        let day = 24 * HOUR;
        let t = 1_000 * day;
        assert!(due("daily", 0, t), "never checked");
        assert!(!due("daily", t - day + 60, t));
        assert!(due("daily", t - day, t));
        assert!(!due("weekly", t - 6 * day, t));
        assert!(due("weekly", t - 7 * day, t));
        assert!(due("daily", t + HOUR, t), "the clock went back");
        assert!(!due("never", 0, t));
        assert!(!due("", 0, t));
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(newer("0.2.0", "0.1.9"));
        assert!(newer("1.10.0", "1.9.2"));
        assert!(newer("1.0.0", "0.99.99"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.1.0", "0.2.0"), "an older build is no update");
        assert!(!newer("0.2.0-beta.1", "0.2.0"));
    }
}
