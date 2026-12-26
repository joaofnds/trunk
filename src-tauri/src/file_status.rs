use serde::Serialize;
use trunk_git::git_path::{GitPath, display_git_path, display_old_git_path};
use trunk_git::status::{Change, ChangedFile};
use ts_rs::TS;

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
    pub status: Change,
}

impl From<ChangedFile> for FileStatus {
    fn from(file: ChangedFile) -> Self {
        let (path, path_bytes) = display_git_path(file.path.as_bytes());
        let (old_path, old_path_bytes) =
            display_old_git_path(file.old_path.as_ref().map(GitPath::as_bytes));

        Self {
            path,
            old_path,
            path_bytes,
            old_path_bytes,
            status: file.change,
        }
    }
}
