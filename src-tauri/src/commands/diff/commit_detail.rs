use serde::Serialize;
use tauri::State;
use trunk_git::commit::Commit;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::stash;
use ts_rs::TS;

use super::on_repository;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_commit_detail(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    state: State<'_, RepoState>,
) -> Result<CommitDetail, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        CommitDetail::read(repo, oid)
    })
    .await
}

#[derive(Debug, Serialize, Clone, TS)]
pub struct CommitDetail {
    pub oid: String,
    pub short_oid: String,
    pub summary: String,
    pub body: Option<String>,
    /// The whole message as written, which `summary` and `body` reshape for display.
    pub message: String,
    pub author_name: String,
    pub author_email: String,
    pub author_timestamp: i64,
    pub committer_name: String,
    pub committer_email: String,
    pub committer_timestamp: i64,
    pub parent_oids: Vec<String>,
    /// The commit is a stash entry, whose own commits record who stashed the changes
    /// and when rather than who wrote them.
    pub is_stash: bool,
}

impl CommitDetail {
    /// # Errors
    ///
    /// Returns the git error when the commit is missing or the stashes cannot be read.
    pub fn read(repo: &mut git2::Repository, oid: CommitId) -> Result<Self, TrunkError> {
        let commit = Commit::of(&repo.find_commit(oid.oid())?);
        let is_stash = stash::position(repo, oid)?.is_some();

        Ok(Self {
            short_oid: oid.short(),
            oid: oid.to_string(),
            summary: commit.summary,
            body: commit.body,
            message: commit.message,
            author_name: commit.author.name,
            author_email: commit.author.email,
            author_timestamp: commit.author.time,
            committer_name: commit.committer.name,
            committer_email: commit.committer.email,
            committer_timestamp: commit.committer.time,
            parent_oids: commit.parents.iter().map(ToString::to_string).collect(),
            is_stash,
        })
    }
}
