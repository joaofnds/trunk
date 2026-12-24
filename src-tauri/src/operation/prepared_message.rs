use std::io::ErrorKind;

use trunk_git::error::{Code, TrunkError};

/// The message git prepared for the commit that ends the operation in progress,
/// `# Conflicts:` lines included, which the commit strips. `None` when it prepared none.
///
/// Bytes that are not UTF-8 are shown as replacement characters, because the user edits
/// this message before it is committed and could not end the operation without it.
///
/// # Errors
///
/// Returns `io_error` when the message is there and will not read.
pub(crate) fn read(repo: &git2::Repository) -> Result<Option<String>, TrunkError> {
    match std::fs::read(repo.path().join("MERGE_MSG")) {
        Ok(message) => Ok(Some(String::from_utf8_lossy(&message).into_owned())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(TrunkError::new(
            Code::IoError,
            format!("Could not read the message git prepared: {error}"),
        )),
    }
}

#[cfg(test)]
mod tests;
