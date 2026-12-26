use std::path::Path;

use git2::Repository;
use trunk_git::error::TrunkError;
use trunk_git::history_start::HistoryStart;
use trunk_git::test_repo::head_commit;

use crate::history::file_history::page::Page;
use crate::history::file_history::{Change, FileHistory, FileHistoryQuery, file_history};

pub(super) async fn history_at_head(dir: &Path, path: &str) -> FileHistory {
    history_result(dir, path).await.unwrap()
}

pub(super) async fn history_result(dir: &Path, path: &str) -> Result<FileHistory, TrunkError> {
    let query = FileHistoryQuery {
        start: HistoryStart::new(head_commit(&Repository::open(dir).unwrap()), path),
        page: Page { skip: 0, limit: 50 },
    };

    file_history(dir, &query).await
}

pub(super) fn events(history: &FileHistory) -> Vec<(&str, &str, &Change)> {
    history
        .changes
        .iter()
        .map(|change| {
            (
                change.author_name.as_str(),
                change.summary.as_str(),
                &change.change,
            )
        })
        .collect()
}
