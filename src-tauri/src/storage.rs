use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use trunk_git::error::{Code, TrunkError};

/// Atomic write: tmp-in-same-dir + `sync_all` + `rename`.
/// `rename` is only atomic within a filesystem, so the tmp file lives next to
/// the target. `create_dir_all` covers the first-write case.
pub(crate) fn atomic_write_json(final_path: &Path, json: &str) -> Result<(), TrunkError> {
    let dir = final_path
        .parent()
        .ok_or_else(|| TrunkError::new(Code::BadPath, "target path has no parent dir"))?;
    fs::create_dir_all(dir)?;

    let tmp_path = final_path.with_extension("json.tmp");
    {
        let mut f = File::create(&tmp_path)?;
        f.write_all(json.as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp_path, final_path)?;
    Ok(())
}

/// Rename a file we cannot read to a `.corrupt` sidecar. Neither it nor an earlier
/// sidecar is ever deleted: an occupied name falls through to `.json.corrupt-2`,
/// `-3`, … instead of overwriting.
pub(crate) fn quarantine_corrupt(final_path: &Path) -> Result<(), TrunkError> {
    let mut corrupt = final_path.with_extension("json.corrupt");
    let mut n = 2;
    while corrupt.exists() {
        corrupt = final_path.with_extension(format!("json.corrupt-{n}"));
        n += 1;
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
