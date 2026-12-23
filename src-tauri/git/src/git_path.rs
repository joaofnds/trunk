//! A path as git holds it, checked to name a file of the repository.

use std::collections::HashSet;
use std::path::Path;

use crate::error::{Code, TrunkError};

/// Git paths are bytes on Unix. Keep that identity at the filesystem and
/// index boundary and reject wire values that cannot name a repository file.
///
/// # Errors
///
/// Returns `invalid_path` for an empty, absolute or parent-relative path, or one holding
/// a NUL.
pub fn git_path(bytes: &[u8]) -> Result<&Path, TrunkError> {
    #[cfg(unix)]
    let path = {
        use std::os::unix::ffi::OsStrExt;
        Path::new(std::ffi::OsStr::from_bytes(bytes))
    };
    #[cfg(not(unix))]
    let path =
        Path::new(std::str::from_utf8(bytes).map_err(|_| {
            TrunkError::new(Code::InvalidPath, "Invalid filename on this platform")
        })?);

    if bytes.is_empty()
        || bytes.contains(&0)
        || !path
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
    {
        return Err(TrunkError::new(
            Code::InvalidPath,
            "Expected a relative file path",
        ));
    }

    Ok(path)
}

/// Each of `paths` as a path from the repository's root.
///
/// # Errors
///
/// Returns `invalid_path` for one that names no repository file.
pub fn selected_paths(paths: &[impl AsRef<[u8]>]) -> Result<HashSet<&Path>, TrunkError> {
    paths.iter().map(|p| git_path(p.as_ref())).collect()
}
