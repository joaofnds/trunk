use serde::Serialize;
use tauri::State;
use trunk_git::branch_name::BranchName;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::graph_layout::{RefLabel, RefType};
use trunk_git::refs::{Head, LocalBranch, Refs, RemoteTrackingBranch, Tag};
use ts_rs::TS;

use super::on_repository;
use crate::commands::stash::StashEntry;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[derive(Debug, Serialize, Clone, TS)]
pub struct BranchInfo {
    pub name: BranchName,
    pub is_head: bool,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub last_commit_timestamp: i64,
}

#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub struct RemoteBranchInfo {
    pub name: String,
    pub remote: Option<String>,
    pub name_in_remote: String,
}

#[derive(Debug, Serialize, Clone, TS)]
pub struct RefsResponse {
    /// Set before the branch has a commit too, while `local` does not hold it.
    pub head_branch: Option<BranchName>,
    pub detached_head: Option<CommitId>,
    pub local: Vec<BranchInfo>,
    pub remote: Vec<RemoteBranchInfo>,
    pub tags: Vec<RefLabel>,
    pub stashes: Vec<StashEntry>,
}

impl From<Refs> for RefsResponse {
    fn from(refs: Refs) -> Self {
        let (head_branch, detached_head) = match refs.head {
            Head::Branch(name) => (Some(name), None),
            Head::Detached(commit) => (None, Some(commit)),
            Head::OutsideBranches => (None, None),
        };

        Self {
            head_branch,
            detached_head,
            local: refs.local.into_iter().map(local_branch_info).collect(),
            remote: refs.remote.iter().map(remote_branch_info).collect(),
            tags: refs.tags.into_iter().map(tag_label).collect(),
            stashes: refs.stashes.into_iter().map(StashEntry::from).collect(),
        }
    }
}

#[tauri::command]
pub(crate) async fn list_refs(
    activity: crate::activity::Activity,
    path: RepoPath,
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
        name: branch.short_name.clone(),
        remote: remote.map(str::to_owned),
        name_in_remote: name_in_remote.to_owned(),
    }
}

fn tag_label(tag: Tag) -> RefLabel {
    RefLabel {
        name: tag.ref_name,
        short_name: tag.short_name,
        ref_type: RefType::Tag,
        is_head: false,
        color_index: 0,
    }
}

#[cfg(test)]
mod tests;
