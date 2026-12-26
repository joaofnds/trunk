use git2::{BranchType, Repository, RepositoryState};
use serde::Serialize;
use ts_rs::TS;

use crate::commit::summary;
use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::operation::prepared_message;
use crate::rebase_files::RebaseFiles;
use crate::{head, operation_heads};

#[derive(Debug, PartialEq, Eq, Serialize, Clone, Copy, TS)]
pub enum OperationType {
    None,
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

impl OperationType {
    #[must_use]
    pub fn of(repo: &Repository) -> Self {
        match repo.state() {
            RepositoryState::Merge => Self::Merge,
            RepositoryState::Rebase
            | RepositoryState::RebaseInteractive
            | RepositoryState::RebaseMerge => Self::Rebase,
            RepositoryState::CherryPick | RepositoryState::CherryPickSequence => Self::CherryPick,
            RepositoryState::Revert | RepositoryState::RevertSequence => Self::Revert,
            _ => Self::None,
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
pub struct OperationInfo {
    pub op_type: OperationType,
    pub source_branch: Option<String>,
    pub target_branch: Option<String>,
    pub onto_oid: Option<CommitId>,
    pub progress: Option<String>,
    pub rebase_message: Option<String>,
    /// The commit a cherry-pick applies or a revert undoes. None for a merge or a rebase.
    pub commit: Option<OperationCommit>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Clone, TS)]
pub struct OperationCommit {
    pub oid: CommitId,
    pub summary: String,
}

impl OperationInfo {
    /// # Errors
    ///
    /// Returns `io_error` when a file git recorded the operation in will not read,
    /// `invalid_oid` when one names no commit, and the git error when HEAD, a branch or a
    /// commit will not read.
    pub fn read(repo: &Repository) -> Result<Self, TrunkError> {
        let info = match OperationType::of(repo) {
            OperationType::None => operation(OperationType::None),
            OperationType::Merge => merge_in_progress(repo)?,
            OperationType::Rebase => rebase_in_progress(repo)?,
            OperationType::CherryPick => Self {
                commit: operation_heads::cherry_pick_head(repo)?.map(named),
                ..operation(OperationType::CherryPick)
            },
            OperationType::Revert => Self {
                commit: operation_heads::revert_head(repo)?.map(named),
                ..operation(OperationType::Revert)
            },
        };

        Ok(info)
    }
}

const fn operation(op_type: OperationType) -> OperationInfo {
    OperationInfo {
        op_type,
        source_branch: None,
        target_branch: None,
        onto_oid: None,
        progress: None,
        rebase_message: None,
        commit: None,
    }
}

fn merge_in_progress(repo: &Repository) -> Result<OperationInfo, TrunkError> {
    let message = prepared_message::read(repo)?;
    let source_branch = match extract_merge_source(message.as_deref()) {
        Some(named) => Some(named),
        None => merge_head_branch(repo)?,
    };

    Ok(OperationInfo {
        source_branch,
        target_branch: head::reference(repo)?.map(|head| lossy(head.shorthand_bytes())),
        ..operation(OperationType::Merge)
    })
}

fn rebase_in_progress(repo: &Repository) -> Result<OperationInfo, TrunkError> {
    let Some(rebase) = RebaseFiles::of(repo.path()) else {
        return Ok(operation(OperationType::None));
    };

    let rebased = rebase.head_name()?;
    let onto_oid = rebase.onto()?;
    let target_branch = match onto_oid {
        Some(oid) => branch_at(repo, oid)?,
        None => None,
    };

    Ok(OperationInfo {
        source_branch: rebased
            .map(|name| lossy(name.strip_prefix(b"refs/heads/").unwrap_or(&name))),
        target_branch,
        onto_oid,
        progress: rebase.progress()?,
        rebase_message: rebase.message()?,
        ..operation(OperationType::Rebase)
    })
}

fn named(commit: git2::Commit<'_>) -> OperationCommit {
    OperationCommit {
        oid: commit.id().into(),
        summary: summary(&commit),
    }
}

fn merge_head_branch(repo: &Repository) -> Result<Option<String>, TrunkError> {
    match operation_heads::merge_heads(repo)?.as_slice() {
        [merged] => branch_at(repo, *merged),
        _ => Ok(None),
    }
}

/// The one local branch at `oid`. Two branches there leave which one the user merged
/// unknowable, so neither is named.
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

/// The name git's own merge message records for what it merges, in the forms
/// `git fmt-merge-msg` writes for a single branch, remote-tracking branch or tag.
#[must_use]
pub(crate) fn extract_merge_source(merge_msg: Option<&str>) -> Option<String> {
    let msg = merge_msg?.lines().next()?;
    [
        "Merge branch '",
        "Merge remote-tracking branch '",
        "Merge tag '",
    ]
    .iter()
    .find_map(|prefix| msg.strip_prefix(prefix))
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
