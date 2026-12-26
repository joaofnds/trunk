use crate::error::TrunkError;
use crate::git_file;
use crate::operation::message_comments;

/// The message git prepared for the commit that ends the operation in progress, without
/// the list of conflicted files it ends with. `None` when it prepared none.
///
/// Bytes that are not UTF-8 are shown as replacement characters, because the user edits
/// this message before it is committed and could not end the operation without it.
///
/// # Errors
///
/// Returns `io_error` when the message will not read.
pub fn read(repo: &git2::Repository) -> Result<Option<String>, TrunkError> {
    let prepared = git_file::read(&repo.path().join("MERGE_MSG"))?;

    Ok(prepared.map(|message| {
        let message = String::from_utf8_lossy(&message);
        message_comments::without_conflict_list(&message).to_owned()
    }))
}

#[cfg(test)]
mod tests;
