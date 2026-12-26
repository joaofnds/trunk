use std::io;
use std::path::{Path, PathBuf};

use git2::Repository;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    Refs,
    Index,
    /// The worktree's git state: HEAD, the config, an operation in progress, and the
    /// stash. The stash counts here rather than among the refs because it must show
    /// while a remote operation that holds the refs back is blocked, such as a fetch
    /// waiting on authentication.
    GitState,
    Worktree,
}

#[derive(Clone, Debug)]
pub struct GitDirs {
    private: PathBuf,
    common: PathBuf,
}

impl GitDirs {
    /// # Errors
    ///
    /// Returns the system's error when either directory no longer resolves.
    pub(crate) fn of(repo: &Repository) -> io::Result<Self> {
        Ok(Self {
            private: repo.path().canonicalize()?,
            common: repo.commondir().canonicalize()?,
        })
    }

    #[must_use]
    pub(crate) fn private(&self) -> &Path {
        &self.private
    }

    #[must_use]
    pub fn common(&self) -> &Path {
        &self.common
    }

    #[must_use]
    pub(crate) fn classify(&self, path: &Path) -> Option<PathKind> {
        if self.private != self.common
            && !path.starts_with(&self.private)
            && let Ok(relative) = path.strip_prefix(&self.common)
            && is_the_main_worktrees_own(relative)
        {
            return None;
        }

        let Ok(relative) = path
            .strip_prefix(&self.private)
            .or_else(|_| path.strip_prefix(&self.common))
        else {
            return Some(PathKind::Worktree);
        };

        if is_the_stash(relative) {
            Some(PathKind::GitState)
        } else if is_bookkeeping(relative) {
            None
        } else if relative.starts_with("refs") || relative == Path::new("packed-refs") {
            Some(PathKind::Refs)
        } else if relative == Path::new("index") {
            Some(PathKind::Index)
        } else {
            Some(PathKind::GitState)
        }
    }
}

fn is_the_main_worktrees_own(relative: &Path) -> bool {
    const FILES: [&str; 13] = [
        "HEAD",
        "index",
        "MERGE_HEAD",
        "MERGE_MSG",
        "MERGE_MODE",
        "AUTO_MERGE",
        "COMMIT_EDITMSG",
        "REBASE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "BISECT_LOG",
        "BISECT_START",
        "SQUASH_MSG",
    ];
    const DIRECTORIES: [&str; 6] = [
        "rebase-merge",
        "rebase-apply",
        "sequencer",
        "refs/bisect",
        "refs/worktree",
        "refs/rewritten",
    ];

    FILES.iter().any(|file| relative == Path::new(file))
        || DIRECTORIES
            .iter()
            .any(|directory| relative.starts_with(directory))
}

fn is_the_stash(relative: &Path) -> bool {
    relative == Path::new("refs/stash") || relative == Path::new("logs/refs/stash")
}

fn is_bookkeeping(relative: &Path) -> bool {
    const BOOKKEEPING: [&str; 5] = ["FETCH_HEAD", "ORIG_HEAD", "objects", "logs", "worktrees"];

    BOOKKEEPING.iter().any(|kept| relative.starts_with(kept))
        || relative
            .extension()
            .is_some_and(|extension| extension == "lock")
}

#[cfg(test)]
mod tests;
