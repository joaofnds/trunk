use std::fs::File;
use std::io::Read;
use std::path::Path;

use semver::Version;
use serde::{Deserialize, Serialize};
use trunk_git::error::{Code, TrunkError};
use trunk_git::widen;

const FILE_NAME: &str = "trunk-updater.json";
const MAX_RECORD_BYTES: u64 = 8 * 1024;

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    pub(super) installing: Option<Version>,
}

pub(super) fn load(dir: &Path) -> Result<Record, TrunkError> {
    let file = match File::open(dir.join(FILE_NAME)) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Record::default()),
        Err(error) => {
            return Err(unusable(format!("Update state could not be read: {error}")));
        }
    };

    let metadata = file
        .metadata()
        .map_err(|error| unusable(format!("Update state could not be inspected: {error}")))?;
    if !metadata.is_file() || metadata.len() > MAX_RECORD_BYTES {
        return Err(unusable(
            "Update state exceeds its supported size or is not a regular file",
        ));
    }

    let mut bytes = Vec::new();
    file.take(MAX_RECORD_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| unusable(format!("Update state could not be read: {error}")))?;
    if widen::size(bytes.len()) > MAX_RECORD_BYTES {
        return Err(unusable("Update state exceeds its supported size"));
    }

    serde_json::from_slice(&bytes).map_err(|error| {
        unusable(format!(
            "Update state is malformed; preserve it for recovery: {error}"
        ))
    })
}

pub(super) fn save(dir: &Path, record: &Record) -> Result<(), TrunkError> {
    load(dir)?;
    let json = serde_json::to_string(record)
        .map_err(|error| unusable(format!("Update state could not be encoded: {error}")))?;
    if widen::size(json.len()) > MAX_RECORD_BYTES {
        return Err(unusable("Update state exceeds its supported size"));
    }

    crate::storage::atomic_write_json(&dir.join(FILE_NAME), &json)
        .map_err(|error| unusable(format!("Update state could not be saved: {error}")))?;
    #[cfg(unix)]
    File::open(dir)
        .and_then(|directory| directory.sync_all())
        .map_err(|error| {
            unusable(format!(
                "Update state directory could not be synchronized: {error}"
            ))
        })?;

    Ok(())
}

fn unusable(message: impl Into<String>) -> TrunkError {
    TrunkError::new(Code::UpdateRecord, message)
}

#[cfg(test)]
mod tests;
