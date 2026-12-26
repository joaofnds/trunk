use std::ops::RangeInclusive;
use std::path::Path;

use git2::Repository;
use trunk_git::error::TrunkError;
use trunk_git::history_start::HistoryStart;
use trunk_git::test_repo::head_commit;

use crate::history::blame::runs::Blame;
use crate::history::blame::test_blames::PLAIN;
use crate::history::blame::{BlameQuery, Detection, IgnoreLists, blame};

pub(super) async fn blame_at_head(dir: &Path, path: &str, lines: RangeInclusive<u32>) -> Blame {
    blame_detecting(dir, path, lines, PLAIN).await
}

pub(super) async fn blame_line_two(
    dir: &Path,
    ignore_lists: IgnoreLists,
) -> Result<Blame, TrunkError> {
    let query = BlameQuery {
        start: HistoryStart::new(head_commit(&Repository::open(dir).unwrap()), "retry.ts"),
        lines: std::iter::once(2..=2).collect(),
        ignore_lists,
        detection: PLAIN,
    };

    blame(dir, &query).await
}

pub(super) async fn blame_detecting(
    dir: &Path,
    path: &str,
    lines: RangeInclusive<u32>,
    detection: Detection,
) -> Blame {
    let query = BlameQuery {
        start: HistoryStart::new(head_commit(&Repository::open(dir).unwrap()), path),
        lines: vec![lines],
        ignore_lists: IgnoreLists::Applied,
        detection,
    };

    blame(dir, &query).await.unwrap()
}
