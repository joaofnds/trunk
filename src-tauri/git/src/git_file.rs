//! A file git keeps in its own directory while it has something to record there.

use std::io::ErrorKind;
use std::path::Path;

use crate::error::{Code, TrunkError};

/// What the file at `path` holds, or none when git keeps no such file now.
///
/// # Errors
///
/// Returns `io_error` when the file is there and will not read.
pub fn read(path: &Path) -> Result<Option<Vec<u8>>, TrunkError> {
    match std::fs::read(path) {
        Ok(contents) => Ok(Some(contents)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(TrunkError::new(
            Code::IoError,
            format!("Could not read {}: {error}", path.display()),
        )),
    }
}

/// [`read`], without the space around it.
pub(crate) fn read_trimmed(path: &Path) -> Result<Option<Vec<u8>>, TrunkError> {
    Ok(read(path)?.map(|contents| contents.trim_ascii().to_vec()))
}
