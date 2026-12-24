use serde::Serialize;
use tauri::State;
use trunk_git::branch_name::BranchName;
use trunk_git::error::TrunkError;
use trunk_git::refs::{LocalBranch, Refs, RemoteTrackingBranch, Tag};
use trunk_git::types::{RefLabel, RefType};
use ts_rs::TS;

use super::on_repository;
use crate::commands::stash::StashEntry;
use crate::state::RepoState;

#[derive(Debug, Serialize, Clone, TS)]
pub struct BranchInfo {
    #[ts(as = "BranchName")]
    pub name: String,
    pub is_head: bool,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub last_commit_timestamp: i64,
}

#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub struct RemoteBranchInfo {
    pub name: String,
    /// The remote it is listed under, or "" when its name holds none.
    pub remote: String,
    pub name_in_remote: String,
}

#[derive(Debug, Serialize, Clone, TS)]
pub struct RefsResponse {
    pub local: Vec<BranchInfo>,
    pub remote: Vec<RemoteBranchInfo>,
    pub tags: Vec<RefLabel>,
    pub stashes: Vec<StashEntry>,
}

impl From<Refs> for RefsResponse {
    fn from(refs: Refs) -> Self {
        Self {
            local: refs.local.into_iter().map(local_branch_info).collect(),
            remote: refs.remote.iter().map(remote_branch_info).collect(),
            tags: refs.tags.into_iter().map(tag_label).collect(),
            stashes: refs.stashes.into_iter().map(StashEntry::from).collect(),
        }
    }
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn list_refs(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<RefsResponse, TrunkError> {
    on_repository::read(&activity, &state, move |open_repos| {
        open_repos.list_refs(&path).map(RefsResponse::from)
    })
    .await
}

fn local_branch_info(branch: LocalBranch) -> BranchInfo {
    BranchInfo {
        name: branch.name,
        is_head: branch.is_head,
        upstream: branch.upstream,
        ahead: branch.ahead,
        behind: branch.behind,
        last_commit_timestamp: branch.last_commit_timestamp,
    }
}

fn remote_branch_info(branch: &RemoteTrackingBranch) -> RemoteBranchInfo {
    let (remote, name_in_remote) = branch.remote_and_name();

    RemoteBranchInfo {
        name: branch.name.clone(),
        remote: remote.to_owned(),
        name_in_remote: name_in_remote.to_owned(),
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
