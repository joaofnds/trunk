use std::path::Path;

use git2::{Error, ErrorCode, ObjectType, Tree, TreeEntry};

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

/// Whether the tree has something at the path, or a file where the path needs a folder.
pub(crate) fn is_taken(tree: &Tree<'_>, path: &Path) -> Result<bool, Error> {
    for place in path.ancestors() {
        if place.as_os_str().is_empty() {
            break;
        }

        if let Some(entry) = at(tree, place)? {
            return Ok(place == path || entry.kind() != Some(ObjectType::Tree));
        }
    }

    Ok(false)
}

#[cfg(test)]
mod tests;
