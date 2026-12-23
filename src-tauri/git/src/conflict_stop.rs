//! Where git halts a merge or a rebase on a conflict and leaves the rest to the user.
//!
//! It is read from the files git leaves in the repository. git's own words change with
//! the user's language and `advice.*` settings, and a refusal can say "conflict" too,
//! as part of a file's name.

use crate::error::{Code, TrunkError};
use crate::mid_operation::has_unmerged_paths;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoppedOperation {
    Merge,
    Rebase,
}

/// The commit whose changes did not combine cleanly, and the operation waiting on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictStop {
    pub operation: StoppedOperation,
    commit: git2::Oid,
}

impl ConflictStop {
    /// The conflict stop `repo` is at, or `None` when nothing waits on a conflict.
    ///
    /// A command git refused leaves an earlier stop where it was, so whoever asks whether
    /// a command reached one reads before and after it and compares the two.
    ///
    /// # Errors
    ///
    /// Returns the git error when the index or the stopped commit's reference will not
    /// read, and `io_error` when the rebase's own files will not.
    pub fn read(repo: &git2::Repository) -> Result<Option<Self>, TrunkError> {
        if let Some(commit) = stopped_rebase_commit(repo)? {
            return Ok(Some(Self {
                operation: StoppedOperation::Rebase,
                commit,
            }));
        }

        if repo.state() != git2::RepositoryState::Merge || !has_unmerged_paths(repo)? {
            return Ok(None);
        }

        Ok(Some(Self {
            operation: StoppedOperation::Merge,
            commit: repo.refname_to_id("MERGE_HEAD")?,
        }))
    }
}

/// The commit a rebase stopped on. git's merge backend records it in `stopped-sha`, and
/// leaves that file out when it could not start on the commit, as when an untracked file
/// is in the way. The apply backend records nothing of the kind.
fn stopped_rebase_commit(repo: &git2::Repository) -> Result<Option<git2::Oid>, TrunkError> {
    let stopped = repo.path().join("rebase-merge").join("stopped-sha");
    match std::fs::read_to_string(stopped) {
        Ok(commit) => return Ok(Some(repo.revparse_single(commit.trim())?.id())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(TrunkError::new(Code::IoError, error.to_string())),
    }

    let applying = repo.path().join("rebase-apply").exists();
    if !applying || !has_unmerged_paths(repo)? {
        return Ok(None);
    }

    Ok(Some(repo.refname_to_id("REBASE_HEAD")?))
}
