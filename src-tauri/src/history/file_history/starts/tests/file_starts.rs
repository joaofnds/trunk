use std::path::Path;

use git2::Oid;
use trunk_git::shown_file::ShownFile;

use crate::history::file_history::starts::{FileStart, below, file_starts};

pub(super) fn file_start(commit: Oid, path: &str) -> FileStart {
    FileStart {
        commit: commit.into(),
        path: path.into(),
        change: None,
    }
}

pub(super) fn start_listing(commit: Oid, path: &str, change: Oid) -> FileStart {
    FileStart {
        change: Some(change.into()),
        ..file_start(commit, path)
    }
}

pub(super) async fn history_starts(dir: &Path, shown: ShownFile, path: &[u8]) -> Vec<FileStart> {
    let below = below(dir, shown, &path.into()).unwrap();
    file_starts(dir, below).await.unwrap()
}
