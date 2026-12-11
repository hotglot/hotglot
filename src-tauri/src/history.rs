//! Translation history: history.json in the app's data folder, newest first.

use std::io;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Entries kept; older ones drop off.
const LIMIT: usize = 1000;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    #[serde(default)]
    pub id: u64,
    /// Milliseconds since 1970.
    #[serde(default)]
    pub time: u64,
    pub text: String,
    pub translation: String,
    pub source: String,
    pub target: String,
    pub engine: String,
}

pub struct History {
    path: PathBuf,
    /// Read from the file on first use.
    entries: Mutex<Option<Vec<Entry>>>,
}

impl History {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            path: dir.join("history.json"),
            entries: Mutex::new(None),
        }
    }

    fn with<T>(&self, f: impl FnOnce(&mut Vec<Entry>) -> T) -> T {
        let mut guard = self.entries.lock().unwrap();
        let list = guard.get_or_insert_with(|| {
            std::fs::read(&self.path)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default()
        });
        f(list)
    }

    pub fn list(&self) -> Vec<Entry> {
        self.with(|list| list.clone())
    }

    /// Puts the entry first and gives its id. `replace`: the id of an entry
    /// this one takes the place of: the window keeps one entry while the text
    /// is edited, the popup while its language changes. The same text into
    /// the same language as the newest entry replaces it too.
    pub fn add(&self, mut entry: Entry, replace: Option<u64>) -> io::Result<u64> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        entry.time = now;
        self.with(|list| {
            let old = match replace {
                Some(id) => list.iter().position(|e| e.id == id),
                None => None,
            }
            .or_else(|| {
                list.first()
                    .filter(|e| e.text == entry.text && e.target == entry.target)
                    .map(|_| 0)
            });
            entry.id = match old {
                Some(i) => list.remove(i).id,
                None => list
                    .iter()
                    .map(|e| e.id)
                    .max()
                    .map_or(now, |last| now.max(last + 1)),
            };
            let id = entry.id;
            list.insert(0, entry);
            list.truncate(LIMIT);
            self.save(list)?;
            Ok(id)
        })
    }

    pub fn remove(&self, id: u64) -> io::Result<()> {
        self.with(|list| {
            list.retain(|e| e.id != id);
            self.save(list)
        })
    }

    pub fn clear(&self) -> io::Result<()> {
        self.with(|list| {
            list.clear();
            match std::fs::remove_file(&self.path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        })
    }

    /// Written to a temporary file first: a crash never leaves half a file.
    fn save(&self, list: &[Entry]) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec(list)?)?;
        std::fs::rename(&tmp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(text: &str, target: &str) -> Entry {
        Entry {
            id: 0,
            time: 0,
            text: text.into(),
            translation: format!("[{target}] {text}"),
            source: "en".into(),
            target: target.into(),
            engine: "google".into(),
        }
    }

    #[test]
    fn an_edit_keeps_one_entry_and_new_text_makes_another() {
        let dir = std::env::temp_dir().join(format!("hotglot-history-test-{}", std::process::id()));
        let h = History::new(dir.clone());
        let id = h.add(entry("Helo wrld", "uk"), None).unwrap();
        assert_eq!(h.add(entry("Hello world", "uk"), Some(id)).unwrap(), id);
        assert_eq!(h.add(entry("Hello world", "de"), Some(id)).unwrap(), id);
        assert_eq!(h.list().len(), 1);
        assert_eq!(h.list()[0].target, "de");
        // The same selection translated again: still one entry.
        assert_eq!(h.add(entry("Hello world", "de"), None).unwrap(), id);
        let other = h.add(entry("Good night", "uk"), None).unwrap();
        let list = h.list();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].text, "Good night");
        assert_ne!(other, id);
        // An older entry edited again moves to the top.
        h.add(entry("Hello world!", "de"), Some(id)).unwrap();
        assert_eq!(h.list()[0].id, id);
        let list = h.list();

        // From the file, as after a restart.
        let again = History::new(dir.clone());
        assert_eq!(again.list().len(), 2);
        again.remove(list[1].id).unwrap();
        assert_eq!(again.list().len(), 1);
        again.clear().unwrap();
        assert!(History::new(dir.clone()).list().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
