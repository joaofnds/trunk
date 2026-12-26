use std::io::ErrorKind;
use std::path::Path;

use crate::error::{Code, TrunkError};
use crate::reported_size::read_reported_size;

/// # Errors
///
/// Returns `io_error` when the file is there and will not read.
pub(crate) fn read(path: &Path) -> Result<Option<Vec<u8>>, TrunkError> {
    match read_reported_size(path) {
        Ok(contents) => Ok(Some(contents)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(TrunkError::new(
            Code::IoError,
            format!("Could not read {}: {error}", path.display()),
        )),
    }
}

pub(crate) fn read_trimmed(path: &Path) -> Result<Option<Vec<u8>>, TrunkError> {
    Ok(read(path)?.map(|contents| contents.trim_ascii().to_vec()))
}
