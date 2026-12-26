use trunk_git::git_path::GitPath;
use trunk_git::status::{Change, ChangedFile};

use crate::file_status::FileStatus;

pub(super) fn sent(path: &[u8], old_path: Option<&[u8]>) -> serde_json::Value {
    let file = ChangedFile {
        path: path.into(),
        old_path: old_path.map(GitPath::from),
        change: Change::Renamed,
    };

    serde_json::to_value(FileStatus::from(file)).unwrap()
}
