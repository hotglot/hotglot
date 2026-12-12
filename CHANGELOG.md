# Changelog

Notable changes in each version of Hotglot. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); version numbers follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.3] - 2026-12-12

### Added

- Hotglot starts with the system, into the tray. It is turned on at the first start; the switch is in Settings →
  Behavior.

### Fixed

- KDE Plasma with Wayland: the translation popup showed up in the taskbar and in Alt+Tab, and opened in the middle of
  the screen. It now stays out of both and opens at the mouse pointer.

## [0.1.2] - 2026-12-12

### Fixed

- Linux with Wayland: the window's title bar and the taskbar showed a generic icon instead of Hotglot's, and the
  window's own header repeated the logo and the name under the system title bar.
- A LibreTranslate or OpenAI-compatible server of one's own whose address merely contains `libretranslate.com` or
  `api.openai.com` (such as `libretranslate.company.org`) was taken for the public one and asked for a key.

## [0.1.1] - 2026-12-12

### Fixed

- Linux with Wayland: the hotkeys did nothing in most programs. Hotglot now asks the desktop for them through
  the GlobalShortcuts portal (KDE Plasma 6, GNOME 48 and newer, Hyprland and others). On first start the desktop
  asks to confirm the keys; the hotkey fields in Settings open its shortcut settings.
- Linux with KDE: old text from the clipboard history was translated instead of the selection when the program
  had dropped its selection. Now the window opens empty, as when nothing is selected.

### Added

- `--selection` and `--window` command-line options do what the two hotkeys do. On Wayland desktops without the
  portal, Settings shows these commands to bind to keys in the system settings.

## [0.1.0] - 2026-12-11

The first public version.

### Added

- Translation of the selected text in a popup by the pointer (`Ctrl+Alt+H`), and a translator window
  (`Ctrl+Alt+Shift+H` opens it with the selected text).
- Services: Google Translate (no key), Google Cloud Translation, Microsoft Translator, DeepL, LibreTranslate,
  Claude, OpenAI and compatible servers, Ollama; a fallback service; switching services right under the
  translation.
- Second language for text that is already in the target one.
- History with search; recent languages at the top of the lists; copy buttons and optional copying of the
  popup's translation.
- Interface in English, German, Spanish, French, Portuguese (Brazil), Ukrainian and Russian.
- Updates from GitHub releases, checked daily, weekly or never; installed on a click or by themselves while
  Hotglot is not in use.
