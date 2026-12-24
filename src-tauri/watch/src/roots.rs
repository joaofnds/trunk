//! The paths a watch of a worktree registers, and the forms its reports name the
//! worktree by.

use std::io;
use std::path::{Path, PathBuf};

use crate::git_dirs::GitDirs;

/// The paths to watch for the worktree at `root`: the worktree, and its git directories
/// where they lie outside it.
///
/// # Errors
///
/// Returns the system's error when the worktree's path no longer resolves.
pub(crate) fn watched_paths(root: &Path, git: &GitDirs) -> io::Result<Vec<PathBuf>> {
    let mut paths = vec![root.to_owned()];

    let canonical_root = root.canonicalize()?;
    if !git.common().starts_with(&canonical_root) {
        paths.push(git.common().to_owned());
    }
    if !git.private().starts_with(&canonical_root) && !git.private().starts_with(git.common()) {
        paths.push(git.private().to_owned());
    }

    Ok(paths)
}

/// The forms of `path` a reported event may carry: the path itself, and its canonical
/// form when resolving symlinks yields a different one, as notify reports through them.
#[must_use]
pub fn root_forms(path: &Path) -> Vec<PathBuf> {
    let mut forms = vec![path.to_owned()];

    if let Ok(canonical) = path.canonicalize()
        && canonical != path
    {
        forms.push(canonical);
    }

    forms
}

#[cfg(test)]
mod tests;
