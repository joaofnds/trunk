use serde::Serialize;
use trunk_git::commit::summary;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::head;
use trunk_git::operation_heads;
use trunk_git::rebase_files::RebaseFiles;
use ts_rs::TS;

#[derive(Debug, PartialEq, Eq, Serialize, Clone, TS)]
pub enum OperationType {
    None,
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

#[derive(Debug, Serialize, Clone, TS)]
pub struct OperationInfo {
    pub op_type: OperationType,
    pub source_branch: Option<String>,
    pub target_branch: Option<String>,
    /// The commit a rebase replays onto, whether or not a branch names it.
    pub onto_oid: Option<CommitId>,
    pub progress: Option<String>,
    pub rebase_message: Option<String>,
    /// The commit a cherry-pick applies or a revert undoes. None for a merge or a rebase.
    pub commit: Option<OperationCommit>,
}

/// A commit an operation in progress is applying, as its banner names it.
#[derive(Debug, Serialize, Clone, TS)]
pub struct OperationCommit {
    pub oid: CommitId,
    pub summary: String,
}

impl OperationInfo {
    /// Which operation the repository is in the middle of, if any.
    ///
    /// # Errors
    ///
    /// Returns `io_error` when a file git recorded the operation in will not read,
    /// `invalid_oid` when one names no commit, and the git error when HEAD, a branch or a
    /// commit will not read.
    pub fn read(repo: &git2::Repository) -> Result<Self, TrunkError> {
        let info = match repo.state() {
            git2::RepositoryState::Merge => merge_in_progress(repo)?,
            git2::RepositoryState::Rebase
            | git2::RepositoryState::RebaseInteractive
            | git2::RepositoryState::RebaseMerge => rebase_in_progress(repo)?,
            git2::RepositoryState::CherryPick | git2::RepositoryState::CherryPickSequence => Self {
                commit: operation_commit(repo, "CHERRY_PICK_HEAD")?,
                ..operation(OperationType::CherryPick)
            },
            git2::RepositoryState::Revert | git2::RepositoryState::RevertSequence => Self {
                commit: operation_commit(repo, "REVERT_HEAD")?,
                ..operation(OperationType::Revert)
            },
            _ => operation(OperationType::None),
        };

        Ok(info)
    }
}

/// `op_type` with nothing yet known about it.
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

fn merge_in_progress(repo: &git2::Repository) -> Result<OperationInfo, TrunkError> {
    let message = super::prepared_message::read(repo)?;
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

fn rebase_in_progress(repo: &git2::Repository) -> Result<OperationInfo, TrunkError> {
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

/// The commit `name` records, as a cherry-pick or a revert in progress leaves it.
fn operation_commit(
    repo: &git2::Repository,
    name: &str,
) -> Result<Option<OperationCommit>, TrunkError> {
    let recorded = operation_heads::recorded(repo, name)?;

    Ok(recorded.map(|commit| OperationCommit {
        oid: commit.id().into(),
        summary: summary(&commit),
    }))
}

fn merge_head_branch(repo: &git2::Repository) -> Result<Option<String>, TrunkError> {
    match operation_heads::merge_heads(repo)?.as_slice() {
        [merged] => branch_at(repo, *merged),
        _ => Ok(None),
    }
}

/// The one local branch at `oid`. Two branches there leave which one the user merged
/// unknowable, so neither is named.
fn branch_at(repo: &git2::Repository, oid: CommitId) -> Result<Option<String>, TrunkError> {
    let mut at_tip = Vec::new();
    for branch in repo.branches(Some(git2::BranchType::Local))? {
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
