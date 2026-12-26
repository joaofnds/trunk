use std::io;
use std::path::{Path, PathBuf};

use crate::git_dirs::GitDirs;

/// The canonical root, and each git directory outside it. Linux and Windows report a file
/// under the path that was watched, so a root watched as given would have the git
/// directory's own files taken for the worktree's.
pub(crate) fn watched_paths(root: &Path, git: &GitDirs) -> io::Result<Vec<PathBuf>> {
    let root = root.canonicalize()?;
    let mut paths = vec![root.clone()];

    if !git.common().starts_with(&root) {
        paths.push(git.common().to_owned());
    }
    if !git.private().starts_with(&root) && !git.private().starts_with(git.common()) {
        paths.push(git.private().to_owned());
    }

    Ok(paths)
}

/// The forms of `path` a reported event may carry: the path itself, and its canonical
/// form when resolving symlinks yields a different one, as notify reports through them.
#[must_use]
pub(crate) fn root_forms(path: &Path) -> Vec<PathBuf> {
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
