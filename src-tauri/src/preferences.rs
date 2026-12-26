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
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::Value;
use trunk_git::error::{Code, TrunkError};

use crate::storage::{atomic_write_json, quarantine_corrupt};

pub(crate) use recent_repositories::recent_repositories;
pub(crate) use tab_session::TabSave;
pub(crate) use tab_session::TabSession;
use tab_session::TabWriters;

const FILE: &str = "trunk-prefs.json";

#[derive(Debug)]
pub(crate) enum Unreadable {
    NotRead(io::Error),
    NotJson(serde_json::Error),
}

impl fmt::Display for Unreadable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRead(error) => write!(formatter, "could not be read: {error}"),
            Self::NotJson(error) => write!(formatter, "could not be verified: {error}"),
        }
    }
}

/// Whether the preferences in `data_dir` would open, which they do where there are none.
/// Damaged ones stay where they are, for the user to recover.
pub(crate) fn verify_readable(data_dir: &Path) -> Result<(), Unreadable> {
    let raw = match fs::read(file_in(data_dir)) {
        Ok(raw) => raw,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(Unreadable::NotRead(error)),
    };

    serde_json::from_slice::<HashMap<String, Value>>(&raw).map_err(Unreadable::NotJson)?;
    Ok(())
}

#[derive(Default)]
pub(crate) struct Preferences(Mutex<Kept>);

#[derive(Default)]
struct Kept {
    values: Option<HashMap<String, Value>>,
    tab_writers: TabWriters,
}

impl Preferences {
    pub(crate) fn get(&self, data_dir: &Path, key: &str) -> Result<Option<Value>, TrunkError> {
        let mut kept = self.0.lock().unwrap();
        let value = kept.values(data_dir)?.get(key).cloned();
        drop(kept);

        Ok(value)
    }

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

fn load(data_dir: &Path) -> Result<HashMap<String, Value>, TrunkError> {
    let path = file_in(data_dir);
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(HashMap::new()),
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
