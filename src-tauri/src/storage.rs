use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use trunk_git::error::{Code, TrunkError};

/// `rename` is only atomic within a filesystem, so the tmp file lives next to the target.
pub(crate) fn atomic_write_json(final_path: &Path, json: &str) -> Result<(), TrunkError> {
    let dir = final_path
        .parent()
        .ok_or_else(|| TrunkError::new(Code::BadPath, "target path has no parent dir"))?;
    fs::create_dir_all(dir)?;

    let temporary_path = final_path.with_extension("json.tmp");
    {
        let mut file = File::create(&temporary_path)?;
        file.write_all(json.as_bytes())?;
        file.sync_all()?;
    }
    fs::rename(&temporary_path, final_path)?;

    Ok(())
}

/// No sidecar is ever deleted.
pub(crate) fn quarantine_corrupt(final_path: &Path) -> Result<(), TrunkError> {
    let mut corrupt = final_path.with_extension("json.corrupt");
    let mut attempt = 2;
    while corrupt.exists() {
        corrupt = final_path.with_extension(format!("json.corrupt-{attempt}"));
        attempt += 1;
    }

    Ok(fs::rename(final_path, corrupt)?)
}

pub(crate) fn remove_if_there(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
