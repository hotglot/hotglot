//! KDE Plasma on Wayland: the popup stays off the taskbar and the window
//! switcher, and opens at the mouse. GTK's skip-taskbar hint and window moves
//! work on X11 only, and a Wayland program does not know where the mouse is,
//! so the popup asks KWin itself through org_kde_plasma_shell, on GTK's own
//! Wayland connection. Other desktops lack the protocol and keep their ways.
//!
//! GTK destroys a window's wl_surface on every hide and makes a new one on
//! show, so the popup gets a new plasma surface each time it is mapped, and
//! gives it up before it hides (the protocol wants it destroyed before its
//! wl_surface). Everything here runs on GTK's thread.

use std::cell::RefCell;

use gtk::gdk;
use gtk::prelude::*;
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols_plasma::plasma_shell::client::org_kde_plasma_shell::{
    self, OrgKdePlasmaShell,
};
use wayland_protocols_plasma::plasma_shell::client::org_kde_plasma_surface::{
    self, OrgKdePlasmaSurface,
};

/// Requests by protocol version: 2 skip_taskbar, 5 skip_switcher,
/// 7 open_under_cursor.
const VERSIONS: std::ops::RangeInclusive<u32> = 2..=8;

struct Shell {
    conn: Connection,
    queue: EventQueue<State>,
    shell: OrgKdePlasmaShell,
    /// The popup's, while it is shown.
    surface: Option<OrgKdePlasmaSurface>,
}

struct State;

thread_local! {
    /// Set at the first show; `Some(None)`: not KDE on Wayland.
    static SHELL: RefCell<Option<Option<Shell>>> = const { RefCell::new(None) };
}

/// Hooks the popup's GTK window.
pub fn attach(window: &tauri::WebviewWindow) {
    match window.gtk_window() {
        Ok(gtk_window) => {
            gtk_window.connect_map(|w| {
                if let Some(gdk_window) = w.window() {
                    mapped(&gdk_window);
                }
            });
        }
        Err(e) => eprintln!("popup: no GTK window: {e}"),
    }
}

/// Called right before the popup hides.
pub fn release() {
    SHELL.with_borrow_mut(|cell| {
        if let Some(Some(shell)) = cell {
            if let Some(surface) = shell.surface.take() {
                surface.destroy();
                let _ = shell.conn.flush();
            }
        }
    });
}

/// GTK has made the wl_surface and committed it without a buffer: the last
/// moment for open_under_cursor.
fn mapped(window: &gdk::Window) {
    SHELL.with_borrow_mut(|cell| {
        if let Some(shell) = cell.get_or_insert_with(|| connect(&window.display())) {
            shell.set_up(window);
        }
    });
}

fn connect(display: &gdk::Display) -> Option<Shell> {
    if display.type_().name() != "GdkWaylandDisplay" {
        return None;
    }
    // SAFETY: a GdkWaylandDisplay, as checked above; its wl_display lives as
    // long as the program.
    let wl_display =
        unsafe { gdk_wayland_sys::gdk_wayland_display_get_wl_display(display.as_ptr().cast()) };
    if wl_display.is_null() {
        return None;
    }
    // SAFETY: a live wl_display that GTK keeps owning.
    let conn =
        Connection::from_backend(unsafe { Backend::from_foreign_display(wl_display.cast()) });
    let (globals, queue) = registry_queue_init::<State>(&conn).ok()?;
    let shell = globals
        .bind::<OrgKdePlasmaShell, _, _>(&queue.handle(), VERSIONS, ())
        .ok()?;
    Some(Shell {
        conn,
        queue,
        shell,
        surface: None,
    })
}

impl Shell {
    fn set_up(&mut self, window: &gdk::Window) {
        // Hidden some other way than through `release`: that surface is gone
        // together with its wl_surface, and a request to it could be a
        // protocol error, which would end GTK's connection. Forgotten instead.
        self.surface = None;
        // SAFETY: a mapped window of a Wayland display.
        let ptr =
            unsafe { gdk_wayland_sys::gdk_wayland_window_get_wl_surface(window.as_ptr().cast()) };
        if ptr.is_null() {
            return;
        }
        // SAFETY: GTK's live wl_surface proxy; it outlives this call.
        let Ok(id) = (unsafe { ObjectId::from_ptr(WlSurface::interface(), ptr.cast()) }) else {
            return;
        };
        let Ok(wl_surface) = WlSurface::from_id(&self.conn, id) else {
            return;
        };
        let surface = self
            .shell
            .get_surface(&wl_surface, &self.queue.handle(), ());
        surface.set_skip_taskbar(1);
        if surface.version() >= 5 {
            surface.set_skip_switcher(1);
        }
        if surface.version() >= 7 {
            surface.open_under_cursor();
        }
        let _ = self.conn.flush();
        // Nothing here needs the events; this keeps the queue from growing.
        let _ = self.queue.dispatch_pending(&mut State);
        self.surface = Some(surface);
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<OrgKdePlasmaShell, ()> for State {
    fn event(
        _: &mut Self,
        _: &OrgKdePlasmaShell,
        _: org_kde_plasma_shell::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<OrgKdePlasmaSurface, ()> for State {
    fn event(
        _: &mut Self,
        _: &OrgKdePlasmaSurface,
        _: org_kde_plasma_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
