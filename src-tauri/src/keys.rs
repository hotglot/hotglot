//! API keys of the translation services: in the system's keychain (Windows
//! Credential Manager, macOS Keychain, Secret Service on Linux), never in
//! settings.json. The page can save or remove a key but never reads one back.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::engines::ENGINES;

/// The app's identifier: the keychain shows its entries under it.
const SERVICE: &str = "app.hotglot.desktop";

/// Keys already read: the keychain is not asked on every translation.
static CACHE: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

/// Environment variables the services' own tools read: a key already set up
/// for them works here too.
fn env_var(engine: &str) -> Option<&'static str> {
    match engine {
        "claude" => Some("ANTHROPIC_API_KEY"),
        "openai" => Some("OPENAI_API_KEY"),
        "deepl" => Some("DEEPL_AUTH_KEY"),
        _ => None,
    }
}

fn stored(engine: &str) -> Option<String> {
    let mut cache = CACHE.lock().unwrap();
    let map = cache.get_or_insert_with(HashMap::new);
    if let Some(key) = map.get(engine) {
        return key.clone();
    }
    let read = keyring::Entry::new(SERVICE, engine).and_then(|e| e.get_password());
    let key = match read {
        Ok(k) => Some(k).filter(|k| !k.trim().is_empty()),
        Err(keyring::Error::NoEntry) => None,
        // The keychain is locked or missing: ask again next time.
        Err(_) => return None,
    };
    map.insert(engine.to_string(), key.clone());
    key
}

fn from_env(engine: &str) -> Option<String> {
    let name = env_var(engine)?;
    std::env::var(name).ok().filter(|k| !k.trim().is_empty())
}

/// The key to use: the saved one, else the environment's.
pub fn get(engine: &str) -> Option<String> {
    stored(engine).or_else(|| from_env(engine))
}

/// Saves the key; an empty one removes it.
pub fn set(engine: &str, key: &str) -> Result<(), String> {
    if !ENGINES.contains(&engine) {
        return Err("engine".into());
    }
    let entry = keyring::Entry::new(SERVICE, engine).map_err(|e| e.to_string())?;
    let key = key.trim();
    if key.is_empty() {
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(e) => return Err(e.to_string()),
        }
    } else {
        entry.set_password(key).map_err(|e| e.to_string())?;
    }
    CACHE
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(
            engine.to_string(),
            (!key.is_empty()).then(|| key.to_string()),
        );
    Ok(())
}

/// Which services have a key, and where it comes from: "saved" or "env".
pub fn status() -> HashMap<String, String> {
    ENGINES
        .iter()
        .filter_map(|&engine| {
            let source = if stored(engine).is_some() {
                "saved"
            } else if from_env(engine).is_some() {
                "env"
            } else {
                return None;
            };
            Some((engine.to_string(), source.to_string()))
        })
        .collect()
}
