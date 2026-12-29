use git2::{BranchType, Repository, RepositoryState};
use serde::Serialize;
use ts_rs::TS;

use crate::commit::summary;
use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::head;
use crate::operation::heads;
use crate::operation::prepared_message;
use crate::operation::rebase_files::RebaseFiles;
pub use crate::operation::rebase_files::RebaseProgress;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum OperationKind {
    Merge,
    Rebase,
    CherryPick,
    Revert,
    Bisect,
    ApplyMailbox,
}

impl OperationKind {
    #[must_use]
    pub fn under_way(repo: &Repository) -> Option<Self> {
        match repo.state() {
            RepositoryState::Clean => None,
            RepositoryState::Merge => Some(Self::Merge),
            // `git status` calls it a rebase too where git left no word on who applies
            // the patch.
            RepositoryState::Rebase
            | RepositoryState::RebaseInteractive
            | RepositoryState::RebaseMerge
            | RepositoryState::ApplyMailboxOrRebase => Some(Self::Rebase),
            RepositoryState::CherryPick | RepositoryState::CherryPickSequence => {
                Some(Self::CherryPick)
            }
            RepositoryState::Revert | RepositoryState::RevertSequence => Some(Self::Revert),
            RepositoryState::Bisect => Some(Self::Bisect),
            RepositoryState::ApplyMailbox => Some(Self::ApplyMailbox),
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Rebase => "rebase",
            Self::CherryPick => "cherry-pick",
            Self::Revert => "revert",
            Self::Bisect => "bisect",
            Self::ApplyMailbox => "git am",
        }
    }
}

#[must_use]
pub fn applies_several_commits(repo: &Repository) -> bool {
    matches!(
        repo.state(),
        RepositoryState::CherryPickSequence | RepositoryState::RevertSequence
    )
}

#[derive(Debug, PartialEq, Eq, Serialize, Clone, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Operation {
    Merge {
        source: Option<String>,
        target: Option<String>,
    },
    Rebase {
        branch: Option<String>,
        onto: Option<RebaseOnto>,
        /// The one a skip leaves out.
        commit: Option<OperationCommit>,
        progress: Option<RebaseProgress>,
        message: Option<String>,
    },
    CherryPick {
        commit: Option<OperationCommit>,
    },
    Revert {
        commit: Option<OperationCommit>,
    },
    Bisect,
    ApplyMailbox,
}

#[derive(Debug, PartialEq, Eq, Serialize, Clone, TS)]
pub struct RebaseOnto {
    pub commit: CommitId,
    pub branch: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Clone, TS)]
pub struct OperationCommit {
    pub oid: CommitId,
    pub summary: String,
}

impl Operation {
    /// # Errors
    ///
    /// Returns `io_error` when a file git recorded the operation in will not read,
    /// `invalid_oid` when one names no commit, and the git error when HEAD, a branch or a
    /// commit will not read.
    pub fn under_way(repo: &Repository) -> Result<Option<Self>, TrunkError> {
        let Some(kind) = OperationKind::under_way(repo) else {
            return Ok(None);
        };

        match kind {
            OperationKind::Merge => merge_in_progress(repo).map(Some),
            OperationKind::Rebase => rebase_in_progress(repo),
            OperationKind::CherryPick => Ok(Some(Self::CherryPick {
                commit: heads::cherry_pick_head(repo)?.map(named),
            })),
            OperationKind::Revert => Ok(Some(Self::Revert {
                commit: heads::revert_head(repo)?.map(named),
            })),
            OperationKind::Bisect => Ok(Some(Self::Bisect)),
            OperationKind::ApplyMailbox => Ok(Some(Self::ApplyMailbox)),
        }
    }
}

fn merge_in_progress(repo: &Repository) -> Result<Operation, TrunkError> {
    let message = prepared_message::read(repo)?;
    let source = match extract_merge_source(message.as_deref()) {
        Some(named) => Some(named),
        None => merge_head_branch(repo)?,
    };

    Ok(Operation::Merge {
        source,
        target: head::reference(repo)?.map(|head| lossy(head.shorthand_bytes())),
    })
}

fn rebase_in_progress(repo: &Repository) -> Result<Option<Operation>, TrunkError> {
    let Some(rebase) = RebaseFiles::of(repo.path()) else {
        return Ok(None);
    };

    let rebased = rebase.head_name()?;
    let onto = match rebase.onto()? {
        Some(commit) => Some(RebaseOnto {
            commit,
            branch: branch_at(repo, commit)?,
        }),
        None => None,
    };

    Ok(Some(Operation::Rebase {
        branch: rebased.map(|name| lossy(name.strip_prefix(b"refs/heads/").unwrap_or(&name))),
        onto,
        commit: left_to_apply(repo, &rebase)?.map(named),
        progress: rebase.progress()?,
        message: rebase.message()?,
    }))
}

fn left_to_apply<'r>(
    repo: &'r Repository,
    rebase: &RebaseFiles,
) -> Result<Option<git2::Commit<'r>>, TrunkError> {
    if rebase.has_a_step_left_to_apply()? {
        return heads::rebase_head(repo);
    }

    Ok(None)
}

fn named(commit: git2::Commit<'_>) -> OperationCommit {
    OperationCommit {
        oid: commit.id().into(),
        summary: summary(&commit),
    }
}

fn merge_head_branch(repo: &Repository) -> Result<Option<String>, TrunkError> {
    match heads::merge_heads(repo)?.as_slice() {
        [merged] => branch_at(repo, *merged),
        _ => Ok(None),
    }
}

/// Two branches there leave which one the user merged unknowable, so neither is named.
fn branch_at(repo: &Repository, oid: CommitId) -> Result<Option<String>, TrunkError> {
    let mut at_tip = Vec::new();
    for branch in repo.branches(Some(BranchType::Local))? {
        let (branch, _) = branch?;
        if branch.get().target() == Some(oid.oid()) {
            at_tip.push(lossy(branch.name_bytes()?));
        }
    }

    Ok(if at_tip.len() == 1 {
        at_tip.pop()
    } else {
        None
    })
}

fn lossy(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}

/// In the forms `git fmt-merge-msg` writes for a single branch, remote-tracking branch or
/// tag.
#[must_use]
pub(crate) fn extract_merge_source(merge_message: Option<&str>) -> Option<String> {
    let message = merge_message?.lines().next()?;
    [
        "Merge branch '",
        "Merge remote-tracking branch '",
        "Merge tag '",
    ]
    .iter()
    .find_map(|prefix| message.strip_prefix(prefix))
    .and_then(|rest| {
        rest.split_once("' of ")
            .or_else(|| rest.split_once("' into "))
            .map(|(name, _)| name)
            .or_else(|| rest.strip_suffix('\''))
    })
    .map(String::from)
}

#[cfg(test)]
mod tests;
