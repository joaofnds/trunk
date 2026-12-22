use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde::{Deserialize, Serialize};
use trunk_git::error::{Code, TrunkError};

const FILE_NAME: &str = "trunk-updater.json";
const MAX_RECORD_BYTES: u64 = 8 * 1024;

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    pub adopted_for: Option<String>,
    pub intent: Option<Intent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Intent {
    pub from_version: String,
    pub to_version: String,
    pub target: String,
    pub artifact_sha256: String,
}

pub(super) fn load(dir: &Path) -> Result<Record, TrunkError> {
    let file = match File::open(dir.join(FILE_NAME)) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Record::default()),
        Err(_) => return Err(unusable("Update state could not be read")),
    };
    let metadata = file
        .metadata()
        .map_err(|_| unusable("Update state could not be inspected"))?;
    if !metadata.is_file() || metadata.len() > MAX_RECORD_BYTES {
        return Err(unusable(
            "Update state exceeds its supported size or is not a regular file",
        ));
    }
    let mut bytes = Vec::new();
    file.take(MAX_RECORD_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| unusable("Update state could not be read"))?;
    if bytes.len() as u64 > MAX_RECORD_BYTES {
        return Err(unusable("Update state exceeds its supported size"));
    }

    serde_json::from_slice(&bytes)
        .map_err(|_| unusable("Update state is malformed; preserve it for recovery"))
}

pub(super) fn save(dir: &Path, record: &Record) -> Result<(), TrunkError> {
    load(dir)?;
    let json =
        serde_json::to_string(record).map_err(|_| unusable("Update state could not be encoded"))?;
    if json.len() as u64 > MAX_RECORD_BYTES {
        return Err(unusable("Update state exceeds its supported size"));
    }
    crate::storage::atomic_write_json(&dir.join(FILE_NAME), &json)
        .map_err(|_| unusable("Update state could not be saved"))?;
    #[cfg(unix)]
    File::open(dir)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| unusable("Update state directory could not be synchronized"))?;

    Ok(())
}

fn unusable(message: &str) -> TrunkError {
    TrunkError::new(Code::UpdateRecord, message)
}

#[cfg(test)]
mod tests;
