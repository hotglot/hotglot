//! Hotkeys on Wayland. A program there cannot see keys pressed in other
//! programs, so the desktop holds the hotkeys (KDE Plasma 6, GNOME 48+,
//! Hyprland…) and reports presses through the GlobalShortcuts portal. Hotglot
//! proposes the keys from its settings; the user confirms or changes them in
//! the desktop's own dialog.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::OnceLock;
use std::time::Duration;

use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut, Shortcut};
use ashpd::desktop::Session;
use ashpd::WindowIdentifier;
use futures_util::StreamExt;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use tauri::{AppHandle, Manager};

use crate::hotkeys::{self, Action, Mode};
use crate::{i18n, AppState};

struct Portal {
    gs: GlobalShortcuts,
    session: Session<GlobalShortcuts>,
}

static PORTAL: OnceLock<Portal> = OnceLock::new();

/// Hotglot's name for the portal and the desktop, and its windows' app id. Not
/// the Tauri identifier (app.hotglot.desktop): KDE takes a name ending in
/// ".desktop" for a menu entry's actions and silently drops the hotkeys. This
/// is the form Flathub would give Hotglot, so a Flatpak would find the same
/// hotkeys.
const APP_ID: &str = "io.github.hotglot.Hotglot";

const ICON: &[u8] = include_bytes!("../icons/128x128@2x.png");

pub fn wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
}

/// Called before GTK starts. On Wayland the desktop finds a window's icon and
/// name by its app id in the menu entry of that name, once, when the window
/// opens. Left alone, the app id is the program's file name, "hotglot", which
/// no entry has (the packages install Hotglot.desktop, the AppImage nothing):
/// KDE then shows its generic Wayland icon in the title bar and the taskbar.
pub fn identify() {
    if !wayland() {
        return;
    }
    glib::set_prgname(Some(APP_ID));
    if let Err(e) = desktop_entry(APP_ID) {
        eprintln!("desktop entry: {e}");
    }
}

/// Connects and then serves the presses for as long as Hotglot runs. Without
/// the portal the hotkeys stay as commands for the system settings.
pub async fn run(app: AppHandle) {
    if let Err(e) = serve(&app).await {
        eprintln!("GlobalShortcuts portal: {e}");
    }
}

enum Event {
    Pressed(String),
    Changed(Vec<Shortcut>),
}

async fn serve(app: &AppHandle) -> ashpd::Result<()> {
    // An unsandboxed program is nameless to the portal until it says who it
    // is, and KDE refuses a nameless one. The entry it checks is written by
    // `identify`.
    register(APP_ID).await;
    let gs = GlobalShortcuts::new().await?;
    let session = gs.create_session(Default::default()).await?;
    let pressed = gs
        .receive_activated()
        .await?
        .map(|a| Event::Pressed(a.shortcut_id().to_owned()));
    let changed = gs
        .receive_shortcuts_changed()
        .await?
        .map(|c| Event::Changed(c.shortcuts().to_vec()));
    let portal = PORTAL.get_or_init(|| Portal { gs, session });
    // The page reports the interface language (for the hotkeys' names) and
    // shows the main window (the parent of the desktop's dialog).
    let state = app.state::<AppState>();
    for _ in 0..50 {
        if state.page_ready.load(Ordering::SeqCst) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    if let Err(e) = bind(app, portal).await {
        // Declined in the desktop's dialog: Settings offers to try again.
        eprintln!("GlobalShortcuts portal: binding failed: {e}");
        show(app, &[]);
    }
    let mut events = futures_util::stream::select(pressed, changed);
    while let Some(event) = events.next().await {
        match event {
            Event::Pressed(id) => {
                if let Some(action) = Action::from_id(&id) {
                    hotkeys::fire(app, action);
                }
            }
            Event::Changed(shortcuts) => show(app, &shortcuts),
        }
    }
    Ok(())
}

/// The portal believes a name only if a desktop entry of that name exists, and
/// the desktop takes the windows' icon from it. The packages install theirs as
/// Hotglot.desktop and the AppImage none, so Hotglot keeps a hidden one (not in
/// the menus) under its id, with its icon beside it: the AppImage installs no
/// icon either.
fn desktop_entry(id: &str) -> std::io::Result<()> {
    let file = format!("applications/{id}.desktop");
    let data_dirs =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    if data_dirs
        .split(':')
        .any(|d| !d.is_empty() && PathBuf::from(d).join(&file).exists())
    {
        return Ok(());
    }
    let data_home = data_home()?;
    let icon = icon_file()?;
    let entry = [
        "[Desktop Entry]",
        "Type=Application",
        "Name=Hotglot",
        "Comment=Translate selected text with a hotkey",
        &format!("Exec={}", crate::hotkeys::exe()),
        // A path, not a name: a new icon in the theme folder is seen only
        // after the desktop rereads it.
        &format!("Icon={}", icon.display()),
        &format!("StartupWMClass={id}"),
        "NoDisplay=true",
        "",
    ]
    .join("\n");
    // The AppImage may have moved since.
    write_if_changed(&data_home.join(&file), entry.as_bytes())
}

fn data_home() -> std::io::Result<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .ok_or_else(|| std::io::Error::other("no home folder"))
}

/// Hotglot's icon as a file for the desktop's entries: an AppImage has none
/// outside itself.
pub fn icon_file() -> std::io::Result<PathBuf> {
    let icon = data_home()?.join(format!("icons/hicolor/256x256/apps/{APP_ID}.png"));
    write_if_changed(&icon, ICON)?;
    Ok(icon)
}

pub fn write_if_changed(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    if std::fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, bytes)
}

async fn register(id: &str) {
    let Ok(app_id) = ashpd::AppID::try_from(id) else {
        return;
    };
    // A just written entry reaches the portal's cache a moment later.
    for attempt in 0..5 {
        match ashpd::register_host_app(app_id.clone()).await {
            Ok(()) => return,
            Err(e) if attempt == 4 => eprintln!("portal registry: {e}"),
            Err(_) => tokio::time::sleep(Duration::from_millis(300)).await,
        }
    }
}

/// Asks the desktop for both hotkeys. The first time it shows its dialog with
/// the keys from the settings; later it keeps what the user chose there.
async fn bind(app: &AppHandle, p: &Portal) -> ashpd::Result<()> {
    let state = app.state::<AppState>();
    let (s, lang) = (state.settings.get(), state.lang());
    let new = [
        NewShortcut::new(Action::Selection.id(), i18n::t(&lang, "hkSelection"))
            .preferred_trigger(xdg_trigger(&s.hotkey_selection).as_deref()),
        NewShortcut::new(Action::Window.id(), i18n::t(&lang, "hkWindow"))
            .preferred_trigger(xdg_trigger(&s.hotkey_window).as_deref()),
    ];
    let parent = parent(app).await;
    let bound =
        p.gs.bind_shortcuts(&p.session, &new, parent.as_ref(), Default::default())
            .await?
            .response()?;
    show(app, bound.shortcuts());
    Ok(())
}

/// The main window's raw handles, taken on the main thread where GTK lives.
struct Handles(RawWindowHandle, RawDisplayHandle);

// SAFETY: pointers to the main window's surface and to the display, which
// live as long as Hotglot; they only serve to export the window to the portal.
unsafe impl Send for Handles {}

/// The main window, when shown, as the parent of the desktop's dialog:
/// otherwise the dialog may open behind it.
async fn parent(app: &AppHandle) -> Option<WindowIdentifier> {
    let w = app.get_webview_window("main")?;
    if !w.is_visible().unwrap_or(false) {
        return None;
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        let handles = w
            .window_handle()
            .ok()
            .zip(w.display_handle().ok())
            .map(|(win, display)| Handles(win.as_raw(), display.as_raw()));
        let _ = tx.send(handles);
    })
    .ok()?;
    let handles = rx.await.ok()??;
    // Exporting keeps the raw pointers across its awaits, which the
    // multithreaded runtime does not allow: it gets a thread of its own.
    tauri::async_runtime::spawn_blocking(move || {
        // Bound whole: the closure must take the Send wrapper, not its fields.
        let handles = handles;
        let Handles(window, display) = handles;
        tauri::async_runtime::block_on(WindowIdentifier::from_raw_handle(&window, Some(&display)))
    })
    .await
    .ok()?
}

fn show(app: &AppHandle, shortcuts: &[Shortcut]) {
    let key = |action: Action| {
        shortcuts
            .iter()
            .find(|s| s.id() == action.id())
            .map(|s| s.trigger_description().to_owned())
            .unwrap_or_default()
    };
    hotkeys::set_mode(
        app,
        Mode::Desktop {
            selection: key(Action::Selection),
            window: key(Action::Window),
        },
    );
}

/// The desktop's settings for Hotglot's hotkeys. Portals before version 2
/// have none: binding again is the closest thing. (KDE remembers a declined
/// dialog and does not show it again, so only its settings can help then.)
pub async fn configure(app: &AppHandle) -> ashpd::Result<()> {
    let Some(p) = PORTAL.get() else {
        return Ok(());
    };
    if p.gs.version() >= 2 {
        let parent = parent(app).await;
        p.gs.configure_shortcuts(&p.session, parent.as_ref(), Default::default())
            .await
    } else {
        bind(app, p).await
    }
}

/// "Ctrl+Alt+H" from the settings in the portal's notation, "CTRL+ALT+h".
/// `None` for keys it has no name for: the desktop then asks for one.
fn xdg_trigger(combo: &str) -> Option<String> {
    let mut parts: Vec<&str> = combo.split('+').map(str::trim).collect();
    let key = parts.pop().filter(|k| !k.is_empty())?;
    let mut out = Vec::new();
    for m in parts {
        out.push(match m {
            "Ctrl" | "Control" => "CTRL",
            "Alt" | "Option" => "ALT",
            "Shift" => "SHIFT",
            "Super" | "Cmd" | "Meta" | "Win" => "LOGO",
            _ => return None,
        });
    }
    let key = match key {
        k if k.len() == 1 && k.chars().all(|c| c.is_ascii_alphanumeric()) => k.to_ascii_lowercase(),
        k if k.starts_with('F') && k[1..].parse::<u8>().is_ok_and(|n| (1..=24).contains(&n)) => {
            k.to_owned()
        }
        k => {
            let name = match k {
                "Space" => "space",
                "Enter" => "Return",
                "Tab" => "Tab",
                "Backquote" => "grave",
                "Minus" => "minus",
                "Equal" => "equal",
                "BracketLeft" => "bracketleft",
                "BracketRight" => "bracketright",
                "Backslash" => "backslash",
                "Semicolon" => "semicolon",
                "Quote" => "apostrophe",
                "Comma" => "comma",
                "Period" => "period",
                "Slash" => "slash",
                "ArrowUp" => "Up",
                "ArrowDown" => "Down",
                "ArrowLeft" => "Left",
                "ArrowRight" => "Right",
                "Insert" => "Insert",
                "Delete" => "Delete",
                "Home" => "Home",
                "End" => "End",
                "PageUp" => "Page_Up",
                "PageDown" => "Page_Down",
                _ => return None,
            };
            name.to_owned()
        }
    };
    out.push(&key);
    Some(out.join("+"))
}

#[cfg(test)]
mod tests {
    use super::xdg_trigger;

    #[test]
    fn settings_keys_in_portal_notation() {
        assert_eq!(xdg_trigger("Ctrl+Alt+H").as_deref(), Some("CTRL+ALT+h"));
        assert_eq!(
            xdg_trigger("Ctrl+Alt+Shift+H").as_deref(),
            Some("CTRL+ALT+SHIFT+h")
        );
        assert_eq!(xdg_trigger("Super+1").as_deref(), Some("LOGO+1"));
        assert_eq!(xdg_trigger("F8").as_deref(), Some("F8"));
        assert_eq!(xdg_trigger("Ctrl+Space").as_deref(), Some("CTRL+space"));
        assert_eq!(xdg_trigger("Alt+ArrowUp").as_deref(), Some("ALT+Up"));
    }

    #[test]
    fn unknown_keys_give_no_trigger() {
        assert_eq!(xdg_trigger(""), None);
        assert_eq!(xdg_trigger("Ctrl+"), None);
        assert_eq!(xdg_trigger("Ctrl+NumpadMultiply"), None);
        assert_eq!(xdg_trigger("Hyper+H"), None);
    }
}
