use git2::Repository;
use serde::Serialize;
use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::status::working_tree;
use ts_rs::TS;

use super::on_repository;
use crate::file_status::FileStatus;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[derive(Debug, Serialize, Clone, TS)]
pub struct WorkingTreeStatus {
    pub unstaged: Vec<FileStatus>,
    pub staged: Vec<FileStatus>,
    pub conflicted: Vec<FileStatus>,
}

#[tauri::command]
pub(crate) async fn get_status(
    activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<WorkingTreeStatus, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| {
        WorkingTreeStatus::read(repo)
    })
    .await
}

impl WorkingTreeStatus {
    /// The working tree's staged, unstaged and untracked entries.
    ///
    /// # Errors
    ///
    /// Returns the git error when the status walk fails.
    pub fn read(repo: &Repository) -> Result<Self, TrunkError> {
        let tree = working_tree(repo)?;

        Ok(Self {
            unstaged: tree.unstaged.into_iter().map(FileStatus::from).collect(),
            staged: tree.staged.into_iter().map(FileStatus::from).collect(),
            conflicted: tree.conflicted.into_iter().map(FileStatus::from).collect(),
        })
    }
}
