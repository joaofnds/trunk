//! The preferences the user's choices are kept in (`trunk-prefs.json`), a flat JSON
//! object read once and rewritten whole on every change.
//!
//! Rewriting it whole is safe only while one process owns the file, since a second would
//! write over it from its own stale copy. `tauri-plugin-single-instance` (registered first
//! in `lib.rs`) makes it so: its lock is keyed on the app identifier, so a development
//! build and the installed app run side by side, each alone with its own data directory.
//! The drive build has no such lock. Its instances share nothing because the drive plugin
//! refuses to start without a `TRUNK_DATA_DIR`, and its launcher gives each instance a
//! directory of its own.

mod recent_repositories;
mod tab_session;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::Value;
use trunk_git::error::{Code, TrunkError};

use crate::storage::{atomic_write_json, quarantine_corrupt};

pub(crate) use recent_repositories::recent_repositories;
pub(crate) use tab_session::TabSave;
pub(crate) use tab_session::TabSession;
use tab_session::TabWriters;

pub(crate) const FILE: &str = "trunk-prefs.json";

#[derive(Default)]
pub(crate) struct Preferences(Mutex<Kept>);

#[derive(Default)]
struct Kept {
    values: Option<HashMap<String, Value>>,
    tab_writers: TabWriters,
}

impl Preferences {
    /// One preference, or `None` when the key is unset.
    ///
    /// # Errors
    ///
    /// Returns `io_error` when the preferences file exists but will not read. An
    /// unparseable file is not an error: it is quarantined and the map starts empty.
    ///
    /// # Panics
    ///
    /// Panics when the preferences lock is poisoned.
    pub(crate) fn get(&self, data_dir: &Path, key: &str) -> Result<Option<Value>, TrunkError> {
        let mut kept = self.0.lock().unwrap();
        let value = kept.values(data_dir)?.get(key).cloned();
        drop(kept);

        Ok(value)
    }

    /// Store one preference, rolling the in-memory value back if the write fails.
    ///
    /// # Errors
    ///
    /// Returns `serialize` when the map will not encode, and the filesystem error
    /// when the preferences file will not write.
    ///
    /// # Panics
    ///
    /// Panics when the preferences lock is poisoned.
    pub(crate) fn set(&self, data_dir: &Path, key: String, value: Value) -> Result<(), TrunkError> {
        // The lock is held across the write so the rollback restores the value this
        // call replaced, not one a concurrent write left behind.
        let mut kept = self.0.lock().unwrap();
        let written = write(data_dir, kept.values(data_dir)?, [(key, value)]);
        drop(kept);

        written
    }
}

impl Kept {
    fn values(&mut self, data_dir: &Path) -> Result<&mut HashMap<String, Value>, TrunkError> {
        if self.values.is_none() {
            self.values = Some(load(data_dir)?);
        }

        Ok(self.values.as_mut().expect("filled by the branch above"))
    }
}

/// The preferences on disk, or none when the file is missing or was set aside because it
/// would not parse.
fn load(data_dir: &Path) -> Result<HashMap<String, Value>, TrunkError> {
    let path = file_in(data_dir);
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(error) => return Err(error.into()),
    };
    if let Ok(values) = serde_json::from_str(&raw) {
        return Ok(values);
    }

    quarantine_corrupt(&path)?;
    Ok(HashMap::new())
}

fn write<const N: usize>(
    data_dir: &Path,
    values: &mut HashMap<String, Value>,
    changes: [(String, Value); N],
) -> Result<(), TrunkError> {
    let previous = changes.map(|(key, value)| {
        let previous = values.insert(key.clone(), value);
        (key, previous)
    });
    let written = serde_json::to_string_pretty(&*values)
        .map_err(|error| TrunkError::new(Code::Serialize, error.to_string()))
        .and_then(|json| atomic_write_json(&file_in(data_dir), &json));
    if written.is_err() {
        for (key, value) in previous {
            match value {
                Some(value) => values.insert(key, value),
                None => values.remove(&key),
            };
        }
    }

    written
}

fn file_in(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE)
}

#[cfg(test)]
mod tests;
