//! Starting with the system, into the tray (`--hidden`). The system's own
//! entry is the state, not a setting: turned off in the system's settings, it
//! shows as off in Hotglot too. Windows: a Run value of the current user;
//! macOS: a launch agent; Linux: an XDG autostart entry.

use tauri::{AppHandle, Manager};

const ARG: &str = "--hidden";

/// The first start of a version with this switch turns it on: a hotkey
/// translator is of use only while it runs. Later starts give an existing
/// entry this copy's path (an AppImage moved, for one). Debug builds leave the
/// system alone.
pub fn start(app: &AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    let Ok(dir) = app.path().app_data_dir() else {
        return;
    };
    let marker = dir.join("autostart-offered");
    let first = !marker.exists();
    if first || imp::enabled().unwrap_or(false) {
        if let Err(e) = imp::enable() {
            eprintln!("autostart: {e}");
            return;
        }
    }
    if first {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(marker, "");
    }
}

#[tauri::command]
pub fn autostart_get() -> bool {
    imp::enabled().unwrap_or(false)
}

#[tauri::command]
pub fn autostart_set(on: bool) -> Result<(), String> {
    if on {
        imp::enable()
    } else if imp::enabled()? {
        imp::disable()
    } else {
        Ok(())
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use auto_launch::{AutoLaunch, AutoLaunchBuilder};

    fn launcher() -> Result<AutoLaunch, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut b = AutoLaunchBuilder::new();
        b.set_app_name("Hotglot")
            .set_app_path(&exe.to_string_lossy())
            .set_args(&[super::ARG]);
        // Its default writes for all users when Hotglot happens to run as
        // administrator.
        #[cfg(windows)]
        b.set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser);
        #[cfg(target_os = "macos")]
        b.set_macos_launch_mode(auto_launch::MacOSLaunchMode::LaunchAgent);
        b.build().map_err(|e| e.to_string())
    }

    pub fn enabled() -> Result<bool, String> {
        launcher()?.is_enabled().map_err(|e| e.to_string())
    }

    pub fn enable() -> Result<(), String> {
        launcher()?.enable().map_err(|e| e.to_string())
    }

    pub fn disable() -> Result<(), String> {
        launcher()?.disable().map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::path::PathBuf;

    fn file() -> Result<PathBuf, String> {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|d| !d.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .ok_or("no home folder")?;
        Ok(config.join("autostart/io.github.hotglot.Hotglot.desktop"))
    }

    /// Off also when the desktop's settings hid the entry instead of
    /// deleting it.
    pub fn enabled() -> Result<bool, String> {
        let Ok(text) = std::fs::read_to_string(file()?) else {
            return Ok(false);
        };
        Ok(!text.lines().any(|l| {
            let l = l.replace(' ', "");
            l == "Hidden=true" || l == "X-GNOME-Autostart-enabled=false"
        }))
    }

    pub fn enable() -> Result<(), String> {
        let mut lines = vec![
            "[Desktop Entry]".to_owned(),
            "Type=Application".to_owned(),
            "Name=Hotglot".to_owned(),
            "Comment=Translate selected text with a hotkey".to_owned(),
            format!(
                "Exec={} {}",
                exec_arg(&crate::hotkeys::program()),
                super::ARG
            ),
        ];
        if let Ok(icon) = crate::portal::icon_file() {
            lines.push(format!("Icon={}", icon.display()));
        }
        lines.extend([
            "Terminal=false".to_owned(),
            "StartupNotify=false".to_owned(),
            String::new(),
        ]);
        crate::portal::write_if_changed(&file()?, lines.join("\n").as_bytes())
            .map_err(|e| e.to_string())
    }

    pub fn disable() -> Result<(), String> {
        match std::fs::remove_file(file()?) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }

    /// One argument of an Exec line: quoted where the Desktop Entry spec asks,
    /// then escaped once more as a desktop-file string.
    pub(super) fn exec_arg(arg: &str) -> String {
        let arg = arg.replace('%', "%%");
        let arg = if arg.is_empty() || arg.chars().any(|c| " \t\n\"'\\><~|&;$*?#()`".contains(c)) {
            let mut q = String::from("\"");
            for c in arg.chars() {
                if matches!(c, '"' | '`' | '$' | '\\') {
                    q.push('\\');
                }
                q.push(c);
            }
            q.push('"');
            q
        } else {
            arg
        };
        arg.replace('\\', "\\\\").replace('\n', "\\n")
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::imp::exec_arg;

    #[test]
    fn exec_arg_quotes_as_the_spec_asks() {
        assert_eq!(exec_arg("/usr/bin/hotglot"), "/usr/bin/hotglot");
        assert_eq!(
            exec_arg("/home/a b/Hotglot.AppImage"),
            "\"/home/a b/Hotglot.AppImage\""
        );
        assert_eq!(exec_arg("/opt/100%/x"), "/opt/100%%/x");
        // `$` is escaped for the Exec quoting, and that backslash once more
        // for the file's string escapes.
        assert_eq!(exec_arg("/x/$y"), "\"/x/\\\\$y\"");
    }
}
