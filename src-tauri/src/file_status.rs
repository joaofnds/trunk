use serde::Serialize;
use trunk_git::git_path::{
    GitPath, ShownOldPath, ShownPath, display_git_path, display_old_git_path,
};
use trunk_git::status::{Change, ChangedFile};
use ts_rs::TS;

#[derive(Debug, Serialize, Clone, TS)]
pub struct FileStatus {
    #[serde(flatten)]
    pub path: ShownPath,
    #[serde(flatten)]
    pub old_path: ShownOldPath,
    pub status: Change,
}

impl From<ChangedFile> for FileStatus {
    fn from(file: ChangedFile) -> Self {
        Self {
            path: display_git_path(file.path.as_bytes()),
            old_path: display_old_git_path(file.old_path.as_ref().map(GitPath::as_bytes)),
            status: file.change,
        }
    }
}

#[cfg(test)]
mod tests;
