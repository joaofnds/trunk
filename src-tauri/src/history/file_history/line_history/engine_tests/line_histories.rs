use std::ops::RangeInclusive;
use std::path::Path;

use git2::Repository;
use trunk_git::error::TrunkError;
use trunk_git::history_start::HistoryStart;
use trunk_git::test_repo::head_commit;

use crate::history::file_history::Change;
use crate::history::file_history::line_history::{
    FollowedLines, LineHistory, LineHistoryQuery, line_history,
};
use crate::history::file_history::page::Page;

pub(super) async fn history_at_head(
    dir: &Path,
    path: &str,
    lines: RangeInclusive<u32>,
) -> LineHistory {
    history_at_head_result(dir, path, lines).await.unwrap()
}

pub(super) async fn history_at_head_result(
    dir: &Path,
    path: &str,
    lines: RangeInclusive<u32>,
) -> Result<LineHistory, TrunkError> {
    let query = LineHistoryQuery {
        start: HistoryStart::new(head_commit(&Repository::open(dir).unwrap()), path),
        lines: lines.try_into().unwrap(),
        page: Page { skip: 0, limit: 50 },
    };

    line_history(dir, &query).await
}

pub(super) fn events(history: &LineHistory) -> Vec<(&str, &str, &Change)> {
    history
        .changes
        .iter()
        .map(|change| {
            (
                change.file.author_name.as_str(),
                change.file.summary.as_str(),
                &change.file.change,
            )
        })
        .collect()
}

pub(super) fn followed(number: u32, text: &str, written: u32) -> FollowedLines {
    FollowedLines {
        number,
        text: text.to_owned(),
        written,
    }
}

pub(super) fn paths(history: &LineHistory) -> Vec<&str> {
    history
        .changes
        .iter()
        .map(|change| change.file.path.text.as_str())
        .collect()
}
