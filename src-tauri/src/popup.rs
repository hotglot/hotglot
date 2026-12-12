//! The small window with the translation of the selected text, next to the mouse.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewWindow, Window};

const LABEL: &str = "popup";
/// Gap between the mouse pointer and the window, physical pixels.
const GAP: i32 = 14;
const MIN_HEIGHT: f64 = 60.0;
const MAX_HEIGHT: f64 = 520.0;

/// The text being translated: the page asks for it if it missed the event.
static TEXT: Mutex<Option<String>> = Mutex::new(None);
/// Pinned: stays open when the user clicks elsewhere, and where it was dragged to.
static PINNED: AtomicBool = AtomicBool::new(false);

pub fn open(app: &AppHandle, text: String) {
    *TEXT.lock().unwrap() = Some(text.clone());
    let Some(w) = app.get_webview_window(LABEL) else {
        return;
    };
    let _ = app.emit_to(LABEL, "popup-text", text);
    let visible = w.is_visible().unwrap_or(false);
    if !(PINNED.load(Ordering::SeqCst) && visible) {
        place_near_cursor(app, &w);
    }
    let _ = w.show();
    let _ = w.set_focus();
}

/// Below and right of the pointer; above or left of it where the screen ends.
fn place_near_cursor(app: &AppHandle, w: &WebviewWindow) {
    let Ok(p) = app.cursor_position() else {
        return;
    };
    let size = w.outer_size().unwrap_or_default();
    let (cx, cy) = (p.x as i32, p.y as i32);
    let (width, height) = (size.width as i32, size.height as i32);
    let (mut x, mut y) = (cx + GAP, cy + GAP);
    if let Ok(Some(m)) = app.monitor_from_point(p.x, p.y) {
        let a = m.work_area();
        let (left, top) = (a.position.x, a.position.y);
        let (right, bottom) = (left + a.size.width as i32, top + a.size.height as i32);
        if x + width > right {
            x = (cx - GAP - width).max(left);
        }
        if y + height > bottom {
            y = (cy - GAP - height).max(top);
        }
    }
    let _ = w.set_position(PhysicalPosition::new(x, y));
}

/// Moves the window back inside its screen's work area.
fn keep_on_screen(w: &WebviewWindow, width: u32, height: u32) {
    let (Ok(pos), Ok(Some(m))) = (w.outer_position(), w.current_monitor()) else {
        return;
    };
    let a = m.work_area();
    let right = a.position.x + a.size.width as i32;
    let bottom = a.position.y + a.size.height as i32;
    let x = pos.x.min(right - width as i32).max(a.position.x);
    let y = pos.y.min(bottom - height as i32).max(a.position.y);
    if (x, y) != (pos.x, pos.y) {
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
}

pub fn focus_lost(window: &Window) {
    if !PINNED.load(Ordering::SeqCst) {
        hide(window);
        forget(window.app_handle());
    }
}

/// KDE's handle on the popup goes first: the protocol wants it destroyed
/// before the window's Wayland surface, which GTK destroys on hide.
pub fn hide(window: &Window) {
    #[cfg(target_os = "linux")]
    {
        let w = window.clone();
        let _ = window.run_on_main_thread(move || {
            crate::plasma::release();
            let _ = w.hide();
        });
    }
    #[cfg(not(target_os = "linux"))]
    let _ = window.hide();
}

/// Hidden, the popup drops its text: a settings change does not translate it
/// again unseen (and auto-copy over the clipboard), and a late answer is
/// thrown away.
fn forget(app: &AppHandle) {
    *TEXT.lock().unwrap() = None;
    let _ = app.emit_to(LABEL, "popup-hidden", ());
}

#[tauri::command]
pub fn popup_text() -> Option<String> {
    TEXT.lock().unwrap().clone()
}

/// The page measured its content: the window takes that height.
#[tauri::command]
pub fn popup_fit(window: WebviewWindow, height: f64) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let Ok(inner) = window.inner_size() else {
        return;
    };
    let width = inner.width as f64 / scale;
    let height = height.clamp(MIN_HEIGHT, MAX_HEIGHT);
    if (inner.height as f64 / scale - height).abs() < 1.0 {
        return;
    }
    let _ = window.set_size(LogicalSize::new(width, height));
    keep_on_screen(
        &window,
        (width * scale).round() as u32,
        (height * scale).round() as u32,
    );
}

#[tauri::command]
pub fn popup_pin(pinned: bool) {
    PINNED.store(pinned, Ordering::SeqCst);
}

#[tauri::command]
pub fn popup_hide(window: WebviewWindow) {
    PINNED.store(false, Ordering::SeqCst);
    hide(&window.as_ref().window());
    forget(window.app_handle());
}
