use serde::Serialize;
use trunk_git::git_path::{display_git_path, display_old_git_path};
use trunk_git::status::{Change, ChangedFile};
use ts_rs::TS;

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq, TS)]
pub enum FileStatusType {
    New,
    Modified,
    Deleted,
    Renamed,
    Typechange,
    Conflicted,
}

impl From<Change> for FileStatusType {
    fn from(change: Change) -> Self {
        match change {
            Change::New => Self::New,
            Change::Modified => Self::Modified,
            Change::Deleted => Self::Deleted,
            Change::Renamed => Self::Renamed,
            Change::Typechange => Self::Typechange,
            Change::Conflicted => Self::Conflicted,
        }
    }
}

/// One row of a list of changed files, its paths shown as text where they are UTF-8.
#[derive(Debug, Serialize, Clone, TS)]
pub struct FileStatus {
    pub path: String,
    /// Where a renamed file came from.
    pub old_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path_bytes: Option<Vec<u8>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub old_path_bytes: Option<Vec<u8>>,
    pub status: FileStatusType,
    /// Whether the file is a conflict that one side's text can settle.
    pub can_take_sides: bool,
}

impl From<ChangedFile> for FileStatus {
    fn from(file: ChangedFile) -> Self {
        let (path, path_bytes) = display_git_path(&file.path);
        let (old_path, old_path_bytes) = display_old_git_path(file.old_path.as_deref());

        Self {
            path,
            old_path,
            path_bytes,
            old_path_bytes,
            status: file.change.into(),
            can_take_sides: false,
        }
    }
}
