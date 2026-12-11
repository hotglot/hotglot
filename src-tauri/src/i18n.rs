//! The few strings the backend shows itself (tray menu). The interface is
//! translated in the page (src/i18n).

pub fn t(lang: &str, key: &str) -> &'static str {
    match (lang, key) {
        ("uk", "trayOpen") => "Відкрити Hotglot",
        ("uk", "traySettings") => "Налаштування…",
        ("uk", "trayQuit") => "Вийти",

        ("ru", "trayOpen") => "Открыть Hotglot",
        ("ru", "traySettings") => "Настройки…",
        ("ru", "trayQuit") => "Выход",

        ("de", "trayOpen") => "Hotglot öffnen",
        ("de", "traySettings") => "Einstellungen…",
        ("de", "trayQuit") => "Beenden",

        ("es", "trayOpen") => "Abrir Hotglot",
        ("es", "traySettings") => "Ajustes…",
        ("es", "trayQuit") => "Salir",

        ("fr", "trayOpen") => "Ouvrir Hotglot",
        ("fr", "traySettings") => "Paramètres…",
        ("fr", "trayQuit") => "Quitter",

        ("pt", "trayOpen") => "Abrir o Hotglot",
        ("pt", "traySettings") => "Configurações…",
        ("pt", "trayQuit") => "Sair",

        (_, "trayOpen") => "Open Hotglot",
        (_, "traySettings") => "Settings…",
        (_, "trayQuit") => "Quit",
        _ => "",
    }
}
