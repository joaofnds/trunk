use std::path::Path;

use git2::{Error, ErrorCode, Tree, TreeEntry};

/// What `tree` holds at `path`, or `None` where it has nothing there.
///
/// # Errors
///
/// Returns the git error when a folder on the way will not read.
pub fn at(tree: &Tree<'_>, path: &Path) -> Result<Option<TreeEntry<'static>>, Error> {
    #[expect(clippy::disallowed_methods, reason = "every other lookup comes here")]
    let entry = tree.get_path(path);

    match entry {
        Ok(entry) => Ok(Some(entry)),
        Err(absent) if absent.code() == ErrorCode::NotFound => Ok(None),
        Err(unreadable) => Err(unreadable),
    }
}

#[cfg(test)]
mod tests;
