use std::io::Write;
use std::path::{Path, PathBuf};

use trunk_git::error::{Code, TrunkError};

use crate::activity::Activity;

/// What `FETCH_HEAD` holds, empty when there is none.
pub(super) async fn read(activity: &Activity, path: PathBuf) -> Result<Vec<u8>, TrunkError> {
    activity
        .spawn_blocking(move || contents(&path, "Fetch metadata could not be read"))
        .await
        .map_err(|_| TrunkError::new(Code::SpawnError, "Fetch metadata could not be read"))?
}

/// Put `earlier` back at the start of `FETCH_HEAD`, since a killed worker cannot run its
/// own cleanup. Call it only once the worker has exited.
pub(super) async fn restore(
    activity: &Activity,
    path: PathBuf,
    earlier: Vec<u8>,
) -> Result<(), TrunkError> {
    if earlier.is_empty() {
        return Ok(());
    }

    activity
        .spawn_blocking(move || {
            let current = contents(&path, NOT_RESTORED)?;
            if current.starts_with(&earlier) {
                return Ok(());
            }

            replace(&path, &[&earlier, &current])
        })
        .await
        .map_err(|_| TrunkError::new(Code::SpawnError, NOT_RESTORED))?
}

const NOT_RESTORED: &str = "Fetch metadata could not be restored";

fn contents(path: &Path, unreadable: &str) -> Result<Vec<u8>, TrunkError> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(TrunkError::new(
            Code::FetchHeadError,
            format!("{unreadable}: {error}"),
        )),
    }
}

fn replace(path: &Path, parts: &[&[u8]]) -> Result<(), TrunkError> {
    let parent = path
        .parent()
        .ok_or_else(|| TrunkError::new(Code::FetchHeadError, "Fetch metadata has no directory"))?;
    let written = || -> std::io::Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        for part in parts {
            file.write_all(part)?;
        }
        file.persist(path)?;
        Ok(())
    };

    written()
        .map_err(|error| TrunkError::new(Code::FetchHeadError, format!("{NOT_RESTORED}: {error}")))
}
