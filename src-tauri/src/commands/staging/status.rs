use tauri::State;
use trunk_git::error::{Code, TrunkError};
use trunk_git::status::{Change, ChangedFile, working_tree};

use super::on_repository;
use crate::commands::merge_editor::check_text_sides;
use crate::state::{OpenRepos, RepoState};
use serde::Serialize;
use trunk_git::repository::display_git_path;
use ts_rs::TS;

#[derive(Debug, Serialize, Clone, TS)]
pub enum FileStatusType {
    New,
    Modified,
    Deleted,
    Renamed,
    Typechange,
    Conflicted,
}

/// One file in the working-tree status. `old_path` names where a renamed file
/// came from and is `None` for every other status, mirroring `FileDiff` — the
/// file lists render both from the same shape.
#[derive(Debug, Serialize, Clone, TS)]
pub struct FileStatus {
    pub path: String,
    pub old_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path_bytes: Option<Vec<u8>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub old_path_bytes: Option<Vec<u8>>,
    pub status: FileStatusType,
    pub is_binary: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub can_take_sides: Option<bool>,
}

#[derive(Debug, Serialize, Clone, TS)]
pub struct WorkingTreeStatus {
    pub unstaged: Vec<FileStatus>,
    pub staged: Vec<FileStatus>,
    pub conflicted: Vec<FileStatus>,
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_status(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<WorkingTreeStatus, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        get_status_inner(&path, repos)
    })
    .await
}

/// The working tree's staged, unstaged and untracked entries.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the status
/// walk fails.
pub fn get_status_inner(
    path: &str,
    state_map: &OpenRepos,
) -> Result<WorkingTreeStatus, TrunkError> {
    let repo = state_map.open(path)?;
    let tree = working_tree(&repo)?;

    let conflicted = tree
        .conflicted
        .iter()
        .map(|file| {
            let mut row = status_file(file);
            if let Ok(path) = std::str::from_utf8(&file.path) {
                let sides = check_text_sides(&repo, path);
                row.can_take_sides = Some(sides.is_ok());
                row.is_binary = sides.is_err_and(|e| e.code == Code::BinaryConflict);
            }
            row
        })
        .collect();

    Ok(WorkingTreeStatus {
        unstaged: tree.unstaged.iter().map(status_file).collect(),
        staged: tree.staged.iter().map(status_file).collect(),
        conflicted,
    })
}

/// The staging list's row for `file`, its path shown as text where it is UTF-8.
fn status_file(file: &ChangedFile) -> FileStatus {
    let (path, path_bytes) = display_git_path(&file.path);
    let (old_path, old_path_bytes) = file.old_path.as_deref().map_or((None, None), |old| {
        let (label, raw) = display_git_path(old);
        (Some(label), raw)
    });
    FileStatus {
        path,
        path_bytes,
        old_path,
        old_path_bytes,
        status: match file.change {
            Change::New => FileStatusType::New,
            Change::Modified => FileStatusType::Modified,
            Change::Deleted => FileStatusType::Deleted,
            Change::Renamed => FileStatusType::Renamed,
            Change::Typechange => FileStatusType::Typechange,
            Change::Conflicted => FileStatusType::Conflicted,
        },
        can_take_sides: None,
        is_binary: false,
    }
}
