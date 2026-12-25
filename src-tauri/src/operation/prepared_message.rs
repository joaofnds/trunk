use trunk_git::error::TrunkError;
use trunk_git::git_file;

/// The message git prepared for the commit that ends the operation in progress,
/// `# Conflicts:` lines included, which the commit strips. `None` when it prepared none.
///
/// Bytes that are not UTF-8 are shown as replacement characters, because the user edits
/// this message before it is committed and could not end the operation without it.
pub(crate) fn read(repo: &git2::Repository) -> Result<Option<String>, TrunkError> {
    let prepared = git_file::read(&repo.path().join("MERGE_MSG"))?;

    Ok(prepared.map(|message| String::from_utf8_lossy(&message).into_owned()))
}

#[cfg(test)]
mod tests;
