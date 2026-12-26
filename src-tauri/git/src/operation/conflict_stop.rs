//! Where git halts an operation on a conflict and leaves the rest to the user.
//!
//! It is read from the files git leaves in the repository. git's own words change with
//! the user's language and `advice.*` settings, and a refusal can say "conflict" too,
//! as part of a file's name.

use serde::Serialize;
use ts_rs::TS;

use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::operation::mid_operation::has_unmerged_paths;
use crate::operation::rebase_files::RebaseFiles;

/// How an operation that git carried out ended. One that git refused is an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Outcome {
    Landed,
    Stopped(ConflictStop),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct ConflictStop {
    pub operation: StoppedOperation,
    /// The commit whose changes conflict, a stash entry being one. Where a rebase's own
    /// list says to stop, it is the commit git had reached.
    pub commit: CommitId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum StoppedOperation {
    Merge,
    Rebase,
    CherryPick,
    Revert,
    Stash,
}

impl ConflictStop {
    /// The conflict stop of a merge or a rebase that `repo` is at, or `None` when neither
    /// waits on a conflict.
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

        Self::of_merge(repo).map(Some)
    }

    pub(super) fn of_rebase_at_head(repo: &git2::Repository) -> Result<Self, TrunkError> {
        Ok(Self {
            operation: StoppedOperation::Rebase,
            commit: repo.refname_to_id("HEAD")?.into(),
        })
    }

    pub(super) fn of_merge(repo: &git2::Repository) -> Result<Self, TrunkError> {
        Ok(Self {
            operation: StoppedOperation::Merge,
            commit: repo.refname_to_id("MERGE_HEAD")?.into(),
        })
    }
}

fn stopped_rebase_commit(repo: &git2::Repository) -> Result<Option<CommitId>, TrunkError> {
    let Some(rebase) = RebaseFiles::of(repo.path()) else {
        return Ok(None);
    };

    if let Some(commit) = rebase.stopped_at()? {
        return Ok(Some(repo.revparse_single(&commit)?.id().into()));
    }

    if !rebase.applies_patches() || !has_unmerged_paths(repo)? {
        return Ok(None);
    }

    Ok(Some(repo.refname_to_id("REBASE_HEAD")?.into()))
}
