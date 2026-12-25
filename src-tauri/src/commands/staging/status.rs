use git2::Repository;
use serde::Serialize;
use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::status::{ChangedFile, working_tree};
use ts_rs::TS;

use super::on_repository;
use crate::file_status::FileStatus;
use crate::merge_editor::check_text_sides;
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
    path: String,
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
            conflicted: tree
                .conflicted
                .into_iter()
                .map(|file| conflicted_file(repo, file))
                .collect(),
        })
    }
}

fn conflicted_file(repo: &Repository, file: ChangedFile) -> FileStatus {
    let can_take_sides =
        std::str::from_utf8(&file.path).is_ok_and(|path| check_text_sides(repo, path).is_ok());

    FileStatus {
        can_take_sides,
        ..file.into()
    }
}
