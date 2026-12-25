//! A path as git holds it: checked to name a file of the repository, and written for a reader.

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

/// The name the index holds `path` under. A status names a repository nested in this one
/// with a slash at the end, which the index refuses.
#[must_use]
pub fn index_name(path: &Path) -> &Path {
    path.components().as_path()
}

/// Each of `paths` as a path from the repository's root.
pub(crate) fn selected_paths(paths: &[impl AsRef<[u8]>]) -> Result<HashSet<&Path>, TrunkError> {
    paths.iter().map(|p| git_path(p.as_ref())).collect()
}

/// The readable label for a path git holds and, when the label needs escapes, the
/// original name.
#[must_use]
pub fn display_git_path(bytes: &[u8]) -> (String, Option<Vec<u8>>) {
    std::str::from_utf8(bytes).map_or_else(
        |_| (bytes.escape_ascii().to_string(), Some(bytes.to_vec())),
        |text| (text.to_owned(), None),
    )
}

/// [`display_git_path`] for the path a file had, which only a renamed one has.
#[must_use]
pub fn display_old_git_path(bytes: Option<&[u8]>) -> (Option<String>, Option<Vec<u8>>) {
    bytes
        .map(display_git_path)
        .map_or((None, None), |(label, raw)| (Some(label), raw))
}
