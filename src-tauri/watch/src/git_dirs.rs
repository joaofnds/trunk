//! What a path under a repository's git directories is to a view of the repository.

use std::io;
use std::path::{Path, PathBuf};

use git2::Repository;

/// What a changed path is to a view of the worktree it was watched for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    /// The refs every worktree shares: the branches, the tags and the remote branches.
    Refs,
    /// The worktree's index, which changes which files are staged and nothing else.
    Index,
    /// The worktree's git state: HEAD, the config, an operation in progress, and the
    /// stash. The stash counts here rather than among the refs because it must show
    /// while a remote operation that holds the refs back is blocked, such as a fetch
    /// waiting on authentication.
    GitState,
    /// The worktree's files, outside both git directories.
    Worktree,
}

/// The repository's private git directory, and the common one a linked worktree shares
/// with the repository it was added to. They are the same for a repository's main
/// worktree.
#[derive(Clone, Debug)]
pub struct GitDirs {
    private: PathBuf,
    common: PathBuf,
}

impl GitDirs {
    /// `repo`'s git directories, by the paths they resolve to.
    ///
    /// # Errors
    ///
    /// Returns the system's error when either directory no longer resolves.
    pub fn of(repo: &Repository) -> io::Result<Self> {
        Ok(Self {
            private: repo.path().canonicalize()?,
            common: repo.commondir().canonicalize()?,
        })
    }

    /// The directory holding this worktree's HEAD and index.
    #[must_use]
    pub(crate) fn private(&self) -> &Path {
        &self.private
    }

    /// The directory holding the objects and refs every worktree shares.
    #[must_use]
    pub fn common(&self) -> &Path {
        &self.common
    }

    /// What `path`, a path the file system reported, is to a view of this worktree, or
    /// `None` for git's own record keeping, which changes nothing a view shows.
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

/// Files under the common git directory that describe the main worktree alone, which a
/// linked worktree keeps its own copies of in its private directory.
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

/// The stash's ref and its log, whose entries are the stash.
fn is_the_stash(relative: &Path) -> bool {
    relative == Path::new("refs/stash") || relative == Path::new("logs/refs/stash")
}

/// Git's record keeping under a git directory, another worktree's private files among it.
fn is_bookkeeping(relative: &Path) -> bool {
    const BOOKKEEPING: [&str; 5] = ["FETCH_HEAD", "ORIG_HEAD", "objects", "logs", "worktrees"];

    BOOKKEEPING.iter().any(|kept| relative.starts_with(kept))
        || relative
            .extension()
            .is_some_and(|extension| extension == "lock")
}

#[cfg(test)]
mod tests;
