use git2::Repository;
use serde::Serialize;
use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::status::{ChangedFile, working_tree};
use ts_rs::TS;

use super::on_repository;
use crate::file_diff::{HiddenWhitespace, hidden_in_staged, hidden_in_unstaged};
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
    ignore_whitespace: bool,
    state: State<'_, RepoState>,
) -> Result<WorkingTreeStatus, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        if ignore_whitespace {
            WorkingTreeStatus::read_ignoring_whitespace(repo)
        } else {
            WorkingTreeStatus::read(repo)
        }
    })
    .await
}

impl WorkingTreeStatus {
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

    /// # Errors
    ///
    /// Returns the git error when the status walk or a diff of the files it lists fails.
    pub fn read_ignoring_whitespace(repo: &Repository) -> Result<Self, TrunkError> {
        let tree = working_tree(repo)?;
        let unstaged = hidden_in_unstaged(repo, &tree.unstaged)?;
        let staged = hidden_in_staged(repo, &tree.staged)?;

        Ok(Self {
            unstaged: listed(tree.unstaged, &unstaged),
            staged: listed(tree.staged, &staged),
            conflicted: tree.conflicted.into_iter().map(FileStatus::from).collect(),
        })
    }
}

fn listed(files: Vec<ChangedFile>, hidden: &HiddenWhitespace) -> Vec<FileStatus> {
    files
        .into_iter()
        .map(|file| FileStatus {
            hidden_whitespace_changes: hidden.get(&file.path).copied(),
            ..FileStatus::from(file)
        })
        .collect()
}
