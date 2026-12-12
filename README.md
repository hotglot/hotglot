# Hotglot

[Website](https://hotglot.github.io) · [Download](https://github.com/hotglot/hotglot/releases/latest) · [What's new](CHANGELOG.md)

Select text in any program, press **Ctrl+Alt+H**, and the translation appears next to the mouse pointer:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/popup-dark.png">
  <img alt="The Hotglot popup: an English sentence and its Spanish translation" src="docs/screenshots/popup-light.png" width="512">
</picture>

For your own text there is a translator window. Windows, Linux and macOS.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/main-dark.png">
  <img alt="The Hotglot window: English text on the left, its Spanish translation on the right" src="docs/screenshots/main-light.png" width="932">
</picture>

Built with Tauri 2, Rust and React + TypeScript.

> **Status: early development (0.1).** It works on Windows and on Linux (KDE Plasma 6, Wayland). The macOS build
> has not been tried yet.

## Features

- **Selected text:** translated in a small popup next to the pointer, or in the main window.
- **Translator window:** translates as you type, detects the language, swaps languages, shows dictionary
  variants for a single word.
- **Second language:** text already in the target language is translated into a second one (English by
  default). Ukrainian text goes into English, English text into Ukrainian.
- **Translation services:**
  - Google Translate (the default, no key);
  - Google Cloud Translation, Microsoft Translator, DeepL;
  - LibreTranslate;
  - Claude, OpenAI and OpenAI-compatible servers, Ollama. The AI prompt is editable, with a reset to the
    default.
- **Fallback service:** steps in when the main one fails.
- **Switching services:** right under the translation, in the window and in the popup. When a translation
  fails, the other services you have set up are one click away.
- **Copying:** buttons for the translation and the original. Optionally, the popup's translation is copied to
  the clipboard by itself.
- **History:** with search, kept on this computer only. It can be turned off.
- **Recent languages:** shown at the top of every language list.
- **Interface:** English, German, Spanish, French, Portuguese (Brazil), Ukrainian, Russian; the system's
  language by default, otherwise English. Light and dark themes; lives in the tray.
- **Starts with the system,** straight into the tray (can be turned off in Settings).
- **Updates:** looks for a new version every day, every week or never. It asks before installing, or, if you
  choose, installs the update by itself while Hotglot is not in use and comes back to the tray. Updates are
  signed and checked before installing.

## Install

The files are on the [Releases](https://github.com/hotglot/hotglot/releases/latest) page. Installed copies
update themselves (see Settings).

### Windows

Download `Hotglot_x.y.z_x64-setup.exe` and run it. It installs for your user only, without administrator
rights.

The installer is not code-signed yet, so Windows may say "Windows protected your PC". Choose **More info →
Run anyway**.

### macOS

Download `Hotglot_x.y.z_universal.dmg` (Apple silicon and Intel), open it and drag Hotglot to Applications.

The app is not notarized by Apple yet, so macOS blocks the first launch. Open **System Settings → Privacy &
Security** and press **Open Anyway** next to Hotglot. Then allow Hotglot in **Privacy & Security →
Accessibility**: it needs that to copy the selected text.

### Linux

| Distribution                      | File and command                                                                   |
| --------------------------------- | ---------------------------------------------------------------------------------- |
| Debian, Ubuntu, Linux Mint        | `sudo apt install ./Hotglot_x.y.z_amd64.deb`                                       |
| Fedora, RHEL                      | `sudo dnf install ./Hotglot-x.y.z-1.x86_64.rpm`                                    |
| openSUSE                          | `sudo zypper install ./Hotglot-x.y.z-1.x86_64.rpm`                                 |
| Arch, CachyOS, Manjaro, any other | `chmod +x Hotglot_x.y.z_amd64.AppImage`, then run `./Hotglot_x.y.z_amd64.AppImage` |

The AppImage needs FUSE 2: if it does not start on Arch or CachyOS, run `sudo pacman -S fuse2`. Installing
a `.deb` or `.rpm` update asks for your password, as any system package does.

## Hotkeys

| Action                                                                           | Keys (default)                                                  |
| -------------------------------------------------------------------------------- | --------------------------------------------------------------- |
| Translate selected text (popup by the pointer)                                   | `Ctrl+Alt+H`                                                    |
| Open the translator window with the selected text (empty if nothing is selected) | `Ctrl+Alt+Shift+H`                                              |
| Translate now, without waiting for a pause                                       | `Ctrl+Enter` in the input field                                 |
| History                                                                          | `Ctrl+H` in the window                                          |
| Copy the translation / the original in the popup                                 | `Ctrl+C` / `Ctrl+Shift+C` when nothing in the popup is selected |
| Hide the window or the popup                                                     | `Esc`                                                           |

The hotkeys can be changed in Settings.

On Linux with Wayland the desktop keeps the hotkeys: on first start it asks to confirm them, and the hotkey fields
in Settings open its shortcut settings. For this, and for its icon in the title bar and the taskbar, Hotglot
keeps a hidden menu entry, `~/.local/share/applications/io.github.hotglot.Hotglot.desktop`, with its icon in
`~/.local/share/icons/hicolor/256x256/apps/`. Desktops without the GlobalShortcuts portal
(GNOME before 48, some window managers) do not let programs set hotkeys: bind `hotglot --selection` and
`hotglot --window` to keys in the system settings; Settings shows the exact commands.

## Privacy

- **Your text** goes only to the translation service you choose. Hotglot has no server of its own and collects
  nothing.
- **Settings and history** stay on this computer, in `settings.json` and `history.json` in the app's data
  folder (Windows: `%APPDATA%\app.hotglot.desktop`).
- **API keys** are kept in the system keychain (Windows Credential Manager, macOS Keychain, Secret Service on
  Linux), not in the settings file. If no key is saved, `ANTHROPIC_API_KEY`, `OPENAI_API_KEY` and
  `DEEPL_AUTH_KEY` are used.
- **Google Translate** (the default) goes through Google's free unofficial endpoint (`client=gtx`), the one
  its own widgets use. With many requests in a row it may slow down. Google Cloud Translation is the official,
  paid API with a free monthly allowance.
- **Update check** downloads `latest.json` of the latest release from GitHub; nothing about you is sent.
  It can be set to weekly or turned off in Settings.

## How the selected text is read

- **Windows, macOS:** Hotglot waits until you release the keys, presses Ctrl+C (Cmd+C) itself, reads the
  clipboard and puts its previous text back. On macOS this needs the Accessibility permission.
- **Linux:** the selection is read from PRIMARY directly; the clipboard is not touched. When a program drops its
  selection, KDE's clipboard history puts old copied text there; Hotglot ignores it.

Known limitations:

- Some code editors copy the whole line on Ctrl+C when nothing is selected, so that line gets translated.
- Linux with Wayland: programs cannot place their own windows. On KDE Plasma the popup asks KWin to open it at the
  pointer; on other desktops it appears where the desktop puts it.
- If the clipboard held an image or files, only text is put back.

## Development

You need Node.js 20.19+ and Rust (stable; `rust-toolchain.toml` adds rustfmt and clippy).

- **Windows:** Visual Studio Build Tools (C++).
- **Linux:** the packages listed in `.github/workflows/ci.yml` (`libwebkit2gtk-4.1-dev` and others).

```bash
npm install
npm run tauri dev      # the app, with hot reload
npm run dev            # the interface alone in a browser, with fake translations: http://localhost:1420 (popup: ?popup)
npm run tauri build    # installers in src-tauri/target/release/bundle/
npm run check          # everything CI checks: formatting, lint, types, clippy, tests
npm run fmt            # format the code
```

In a git clone, `npm install` also sets up git hooks: formatting is checked before a commit, `npm run check`
runs before a push. See [CONTRIBUTING.md](CONTRIBUTING.md) for translations and releases.

## Project layout

```
src/                         interface (React + TypeScript)
  components/MainView        translator window
  components/PopupView       popup with the translation of selected text
  components/Settings*       settings, hotkey recording
  components/EngineSettings  translation service: key, address, model, prompt, "Check"
  components/EngineMenu      service menu under the translation, "Translate with" on errors
  components/HistoryPanel    translation history
  components/Updates         update notice and the Settings row
  i18n/                      interface languages, one file each
src-tauri/src/               Rust
  hotkeys.rs                 global hotkeys
  portal.rs                  hotkeys on Wayland, through the desktop's GlobalShortcuts portal
  selection.rs               reading the selected text (Windows / macOS / Linux)
  engines/                   translation services and the fallback
  engines/ai.rs              AI prompt and parsing the answer
  keys.rs                    API keys in the system keychain
  history.rs                 history.json, up to 1000 entries
  popup.rs                   popup: position, size, pinning
  plasma.rs                  KDE on Wayland: popup at the pointer, off the taskbar
  autostart.rs               starting with the system
  updates.rs                 update checks and installing
  tray.rs, settings.rs, commands.rs
```

## Contributing

Bug reports, ideas, translation fixes and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md).
Security problems: [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE)
