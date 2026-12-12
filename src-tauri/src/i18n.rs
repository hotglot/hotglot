//! The few strings the backend shows itself (tray menu, the hotkeys' names in
//! the desktop's settings on Wayland). The interface is translated in the page
//! (src/i18n).

pub fn t(lang: &str, key: &str) -> &'static str {
    match (lang, key) {
        ("uk", "trayOpen") => "Відкрити Hotglot",
        ("uk", "traySettings") => "Налаштування…",
        ("uk", "trayQuit") => "Вийти",
        ("uk", "hkSelection") => "Перекласти виділений текст",
        ("uk", "hkWindow") => "Відкрити вікно Hotglot",

        ("ru", "trayOpen") => "Открыть Hotglot",
        ("ru", "traySettings") => "Настройки…",
        ("ru", "trayQuit") => "Выход",
        ("ru", "hkSelection") => "Перевести выделенный текст",
        ("ru", "hkWindow") => "Открыть окно Hotglot",

        ("de", "trayOpen") => "Hotglot öffnen",
        ("de", "traySettings") => "Einstellungen…",
        ("de", "trayQuit") => "Beenden",
        ("de", "hkSelection") => "Markierten Text übersetzen",
        ("de", "hkWindow") => "Hotglot-Fenster öffnen",

        ("es", "trayOpen") => "Abrir Hotglot",
        ("es", "traySettings") => "Ajustes…",
        ("es", "trayQuit") => "Salir",
        ("es", "hkSelection") => "Traducir el texto seleccionado",
        ("es", "hkWindow") => "Abrir la ventana de Hotglot",

        ("fr", "trayOpen") => "Ouvrir Hotglot",
        ("fr", "traySettings") => "Paramètres…",
        ("fr", "trayQuit") => "Quitter",
        ("fr", "hkSelection") => "Traduire le texte sélectionné",
        ("fr", "hkWindow") => "Ouvrir la fenêtre de Hotglot",

        ("pt", "trayOpen") => "Abrir o Hotglot",
        ("pt", "traySettings") => "Configurações…",
        ("pt", "trayQuit") => "Sair",
        ("pt", "hkSelection") => "Traduzir o texto selecionado",
        ("pt", "hkWindow") => "Abrir a janela do Hotglot",

        (_, "trayOpen") => "Open Hotglot",
        (_, "traySettings") => "Settings…",
        (_, "trayQuit") => "Quit",
        (_, "hkSelection") => "Translate the selected text",
        (_, "hkWindow") => "Open the Hotglot window",
        _ => "",
    }
}
