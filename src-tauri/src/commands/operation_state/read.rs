use std::path::PathBuf;

use tauri::State;
use trunk_git::commit::summary;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::state::{OpenRepos, RepoState};
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Serialize, Clone, TS)]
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
    /// The full oid a rebase replays onto, whether or not a branch names it.
    pub onto_oid: Option<String>,
    pub progress: Option<String>,
    pub rebase_message: Option<String>,
    /// The commit a cherry-pick applies or a revert undoes. None for a merge or a rebase.
    pub commit: Option<OperationCommit>,
}

/// A commit an operation in progress is applying, as its banner names it.
#[derive(Debug, Serialize, Clone, TS)]
pub struct OperationCommit {
    pub oid: String,
    pub summary: String,
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_operation_state(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<OperationInfo, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        get_operation_state_inner(&path, repos)
    })
    .await
}

/// Which operation the repository is in the middle of, if any.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the
/// repository state or its refs will not read.
pub fn get_operation_state_inner(
    path: &str,
    state_map: &OpenRepos,
) -> Result<OperationInfo, TrunkError> {
    let repo = state_map.open(path)?;

    Ok(match repo.state() {
        git2::RepositoryState::Merge => merge_in_progress(&repo),
        git2::RepositoryState::Rebase
        | git2::RepositoryState::RebaseInteractive
        | git2::RepositoryState::RebaseMerge => rebase_in_progress(&repo),
        git2::RepositoryState::CherryPick | git2::RepositoryState::CherryPickSequence => {
            OperationInfo {
                commit: operation_commit(&repo, "CHERRY_PICK_HEAD"),
                ..operation(OperationType::CherryPick)
            }
        }
        git2::RepositoryState::Revert | git2::RepositoryState::RevertSequence => OperationInfo {
            commit: operation_commit(&repo, "REVERT_HEAD"),
            ..operation(OperationType::Revert)
        },
        _ => operation(OperationType::None),
    })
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

fn merge_in_progress(repo: &git2::Repository) -> OperationInfo {
    let message = std::fs::read_to_string(repo.path().join("MERGE_MSG")).ok();

    OperationInfo {
        source_branch: extract_merge_source(message.as_deref()).or_else(|| merge_head_branch(repo)),
        target_branch: repo
            .head()
            .ok()
            .and_then(|head| head.shorthand().ok().map(String::from)),
        ..operation(OperationType::Merge)
    }
}

fn rebase_in_progress(repo: &git2::Repository) -> OperationInfo {
    let rebase_dir = rebase_dir(repo);
    let recorded = |file: &str| {
        std::fs::read_to_string(rebase_dir.join(file))
            .ok()
            .map(|text| text.trim().to_owned())
    };
    let onto_oid = recorded("onto");

    OperationInfo {
        source_branch: recorded("head-name").map(|name| name.replace("refs/heads/", "")),
        target_branch: onto_oid
            .as_deref()
            .and_then(|oid| resolve_oid_to_branch(repo, oid)),
        onto_oid,
        progress: recorded("msgnum")
            .zip(recorded("end"))
            .map(|(step, end)| format!("{step}/{end}")),
        rebase_message: recorded("message"),
        ..operation(OperationType::Rebase)
    }
}

/// Where git keeps the rebase in progress, which depends on the backend it runs.
pub(super) fn rebase_dir(repo: &git2::Repository) -> PathBuf {
    let merge_backend = repo.path().join("rebase-merge");
    if merge_backend.exists() {
        merge_backend
    } else {
        repo.path().join("rebase-apply")
    }
}

/// The commit `head_file` names, as a cherry-pick or a revert in progress records it.
fn operation_commit(repo: &git2::Repository, head_file: &str) -> Option<OperationCommit> {
    let commit = repo
        .revparse_single(head_file)
        .ok()?
        .peel_to_commit()
        .ok()?;
    Some(OperationCommit {
        oid: commit.id().to_string(),
        summary: summary(&commit),
    })
}

fn merge_head_branch(repo: &git2::Repository) -> Option<String> {
    let merge_head = std::fs::read_to_string(repo.path().join("MERGE_HEAD")).ok()?;
    let mut heads = merge_head.lines();
    let oid = heads.next()?.trim();
    if heads.next().is_some() {
        return None;
    }
    resolve_oid_to_branch(repo, oid)
}

/// The one local branch at `oid_str`. Two branches there leave which one the user merged
/// unknowable, so neither is named.
fn resolve_oid_to_branch(repo: &git2::Repository, oid_str: &str) -> Option<String> {
    let oid = git2::Oid::from_str(oid_str).ok()?;
    let mut at_tip = repo
        .branches(Some(git2::BranchType::Local))
        .ok()?
        .flatten()
        .filter(|(branch, _)| branch.get().target() == Some(oid));
    let (branch, _) = at_tip.next()?;
    if at_tip.next().is_some() {
        return None;
    }
    branch.name().ok().flatten().map(String::from)
}

/// The name git's own merge message records for what it merges, in the forms
/// `git fmt-merge-msg` writes for a single branch, remote-tracking branch or tag.
pub(in crate::commands) fn extract_merge_source(merge_msg: Option<&str>) -> Option<String> {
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
