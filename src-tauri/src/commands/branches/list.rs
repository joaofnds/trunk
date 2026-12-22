use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::refs::{self, LocalBranch, RemoteTrackingBranch, Stash, Tag};
use trunk_git::types::{RefLabel, RefType};

use super::on_repository;
use crate::state::{OpenRepos, RepoState};
use crate::types::{BranchInfo, RefsResponse, StashEntry};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn list_refs(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<RefsResponse, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        list_refs_inner(&path, repos)
    })
    .await
}

/// Inner implementation of `list_refs` — separated for testability without Tauri state.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the
/// repository will not open or its refs will not enumerate.
pub fn list_refs_inner(path: &str, state_map: &OpenRepos) -> Result<RefsResponse, TrunkError> {
    let mut repo = state_map.open(path)?;
    let refs = refs::list(&mut repo)?;

    Ok(RefsResponse {
        local: refs.local.into_iter().map(local_branch_info).collect(),
        remote: refs.remote.into_iter().map(remote_branch_info).collect(),
        tags: refs.tags.into_iter().map(tag_label).collect(),
        stashes: refs.stashes.into_iter().map(stash_entry).collect(),
    })
}

fn local_branch_info(branch: LocalBranch) -> BranchInfo {
    BranchInfo {
        name: branch.name,
        is_head: branch.is_head,
        upstream: branch.upstream,
        ahead: branch.ahead,
        behind: branch.behind,
        last_commit_timestamp: branch.last_commit_timestamp,
        remote: None,
    }
}

fn remote_branch_info(branch: RemoteTrackingBranch) -> BranchInfo {
    BranchInfo {
        name: branch.name,
        is_head: false,
        upstream: None,
        ahead: 0,
        behind: 0,
        last_commit_timestamp: 0,
        remote: branch.remote,
    }
}

fn tag_label(tag: Tag) -> RefLabel {
    RefLabel {
        name: tag.name,
        short_name: tag.short_name,
        ref_type: RefType::Tag,
        is_head: false,
        color_index: 0,
    }
}

fn stash_entry(stash: Stash) -> StashEntry {
    StashEntry {
        short_name: format!("stash@{{{}}}", stash.index),
        index: stash.index,
        name: stash.message,
        oid: stash.oid,
        parent_oid: stash.parent_oid,
    }
}
