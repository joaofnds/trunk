//! Shared durable-file primitives: atomic JSON writes and corrupt-file
//! quarantine, for the preferences and the record of a pending update.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use trunk_git::error::{Code, TrunkError};

/// Atomic write: tmp-in-same-dir + `sync_all` + `rename`.
/// `rename` is only atomic within a filesystem, so the tmp file lives next to
/// the target. `create_dir_all` covers the first-write case.
pub fn atomic_write_json(final_path: &Path, json: &str) -> Result<(), TrunkError> {
    let dir = final_path
        .parent()
        .ok_or_else(|| TrunkError::new(Code::BadPath, "target path has no parent dir"))?;
    fs::create_dir_all(dir).map_err(|e| TrunkError::new(Code::Io, e.to_string()))?;

    let tmp_path = final_path.with_extension("json.tmp");
    {
        let mut f =
            File::create(&tmp_path).map_err(|e| TrunkError::new(Code::Io, e.to_string()))?;
        f.write_all(json.as_bytes())
            .map_err(|e| TrunkError::new(Code::Io, e.to_string()))?;
        f.sync_all()
            .map_err(|e| TrunkError::new(Code::Io, e.to_string()))?;
    }
    fs::rename(&tmp_path, final_path).map_err(|e| TrunkError::new(Code::Io, e.to_string()))?;
    Ok(())
}

/// Rename a file we cannot read to a `.corrupt` sidecar — never delete it,
/// including earlier sidecars: an occupied name falls through to
/// `.json.corrupt-2`, `-3`, … instead of overwriting.
pub fn quarantine_corrupt(final_path: &Path) -> Result<(), TrunkError> {
    let mut corrupt = final_path.with_extension("json.corrupt");
    let mut n = 2;
    while corrupt.exists() {
        corrupt = final_path.with_extension(format!("json.corrupt-{n}"));
        n += 1;
    }
    fs::rename(final_path, corrupt).map_err(|e| TrunkError::new(Code::Io, e.to_string()))
}

#[cfg(test)]
mod tests;
