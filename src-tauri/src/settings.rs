//! Settings: settings.json in the app's config folder.

use std::path::PathBuf;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Interface language: "auto" (the system one if Hotglot has it, else English) or en, uk, ru, de, es, fr, pt.
    pub language: String,
    /// "system", "dark", "light".
    pub theme: String,
    /// Translate into this language; empty: the interface language.
    pub target: String,
    /// The text is already in `target`: translate into this one instead
    /// (empty: leave it).
    pub second: String,
    /// Translate the selected text (empty: off).
    pub hotkey_selection: String,
    /// Open the translator window (empty: off).
    pub hotkey_window: String,
    /// Closing the main window hides it to the tray.
    pub close_to_tray: bool,
    /// WebView2 GPU rendering: smoother, ~100 MB more memory.
    pub hardware_acceleration: bool,
    /// The translation of selected text goes to the clipboard by itself.
    pub auto_copy: bool,
    /// Translations are kept in history.json.
    pub history: bool,
    /// How often to look for a new version on GitHub: "daily", "weekly",
    /// "never" (only "Check now"). Installing always takes a click.
    pub updates: String,
    /// A new version: "ask" (shown, installed on a click) or "auto" (installed
    /// by itself while Hotglot is not in use).
    pub update_install: String,
    /// Languages lately chosen to translate into, the last one first: they
    /// head the language lists.
    pub recent_langs: Vec<String>,
    /// Translation service: one of `engines::ENGINES`.
    pub engine: String,
    /// Translates when the main service fails (empty: none, show the error).
    pub fallback: String,
    /// Region of the Azure resource for Microsoft Translator (empty: global).
    pub microsoft_region: String,
    /// LibreTranslate server.
    pub libre_url: String,
    /// Anthropic's API, or a proxy / gateway with the same API.
    pub claude_url: String,
    pub claude_model: String,
    /// OpenAI or a server with the same API, up to the version: ".../v1".
    pub openai_url: String,
    pub openai_model: String,
    pub ollama_url: String,
    pub ollama_model: String,
    /// The editable rules of the AI services' instructions (role, style,
    /// terms); empty: the default ones.
    pub ai_prompt: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "auto".into(),
            theme: "system".into(),
            target: String::new(),
            second: "en".into(),
            hotkey_selection: "Ctrl+Alt+H".into(),
            hotkey_window: "Ctrl+Alt+Shift+H".into(),
            close_to_tray: true,
            hardware_acceleration: false,
            auto_copy: false,
            history: true,
            updates: "daily".into(),
            update_install: "ask".into(),
            recent_langs: Vec::new(),
            engine: "google".into(),
            fallback: String::new(),
            microsoft_region: String::new(),
            libre_url: "https://libretranslate.com".into(),
            claude_url: "https://api.anthropic.com".into(),
            claude_model: "claude-opus-5-5".into(),
            openai_url: "https://api.openai.com/v1".into(),
            openai_model: String::new(),
            ollama_url: "http://localhost:11434".into(),
            ollama_model: String::new(),
            ai_prompt: String::new(),
        }
    }
}

pub struct Store {
    path: PathBuf,
    current: RwLock<Settings>,
}

impl Store {
    /// A missing or damaged file gives the defaults.
    pub fn load(dir: PathBuf) -> Self {
        let path = dir.join("settings.json");
        let current = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            path,
            current: RwLock::new(current),
        }
    }

    pub fn get(&self) -> Settings {
        self.current.read().unwrap().clone()
    }

    /// Written to a temporary file first: a crash never leaves half a file.
    pub fn set(&self, s: Settings) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&s)?)?;
        std::fs::rename(&tmp, &self.path)?;
        *self.current.write().unwrap() = s;
        Ok(())
    }
}
